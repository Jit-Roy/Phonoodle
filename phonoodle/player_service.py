from __future__ import annotations

import logging
import math
import os
import time
from typing import Any, Dict, Optional, Tuple

import numpy as np
try:
    from PySide6.QtCore import QObject, QThread, Signal
except ImportError:
    from PyQt6.QtCore import QObject, QThread, Signal

logger = logging.getLogger("phonoodle.player_service")


def _resample_channel_cubic(x: np.ndarray, pos: np.ndarray) -> np.ndarray:
    """Vectorized Catmull-Rom cubic interpolation for 1D float32 audio."""
    n = len(x)
    if n == 0:
        return np.zeros(len(pos), dtype=np.float32)
    if n == 1:
        return np.full(len(pos), float(x[0]), dtype=np.float32)
    idx = np.floor(pos).astype(np.int64)
    t = (pos - idx).astype(np.float32)
    i0 = np.clip(idx - 1, 0, n - 1)
    i1 = np.clip(idx, 0, n - 1)
    i2 = np.clip(idx + 1, 0, n - 1)
    i3 = np.clip(idx + 2, 0, n - 1)
    y0 = x[i0]
    y1 = x[i1]
    y2 = x[i2]
    y3 = x[i3]
    t2 = t * t
    t3 = t2 * t
    out = 0.5 * (
        (2.0 * y1)
        + (-y0 + y2) * t
        + (2.0 * y0 - 5.0 * y1 + 4.0 * y2 - y3) * t2
        + (-y0 + 3.0 * y1 - 3.0 * y2 + y3) * t3
    )
    return out.astype(np.float32)


def resample_audio(audio: np.ndarray, orig_sr: int, target_sr: int = 48000) -> np.ndarray:
    """Resample (N, channels) audio array from orig_sr to target_sr using polyphase filtering or cubic interpolation."""
    if orig_sr == target_sr or len(audio) == 0:
        return audio

    try:
        from scipy.signal import resample_poly
        g = math.gcd(int(orig_sr), int(target_sr))
        up = target_sr // g
        down = orig_sr // g
        if audio.ndim == 1:
            return resample_poly(audio, up, down).astype(np.float32)
        elif audio.ndim == 2:
            channels = [resample_poly(audio[:, c], up, down).astype(np.float32) for c in range(audio.shape[1])]
            return np.column_stack(channels)
    except Exception:
        pass

    num_target_samples = max(1, int(round(len(audio) * float(target_sr) / float(orig_sr))))
    pos = np.arange(num_target_samples, dtype=np.float64) * (float(orig_sr) / float(target_sr))
    pos = np.clip(pos, 0.0, float(max(0, len(audio) - 1)))

    # Apply anti-aliasing Blackman-windowed sinc lowpass when downsampling
    fir: Optional[np.ndarray] = None
    if orig_sr > target_sr * 1.05 and len(audio) >= 31:
        cutoff = 0.45 * float(target_sr) / float(orig_sr)
        taps = 31
        k = np.arange(taps, dtype=np.float64) - (taps - 1) / 2.0
        h = np.sinc(2.0 * cutoff * k) * np.blackman(taps)
        fir = (h / np.sum(h)).astype(np.float32)

    def _proc_ch(ch: np.ndarray) -> np.ndarray:
        src = ch.astype(np.float32, copy=False)
        if fir is not None:
            src = np.convolve(src, fir, mode="same").astype(np.float32)
        return _resample_channel_cubic(src, pos)

    if audio.ndim == 1:
        return _proc_ch(audio)

    channels = [_proc_ch(audio[:, c]) for c in range(audio.shape[1])]
    return np.column_stack(channels)


def load_audio_file(file_path: str, target_sr: int = 48000) -> Tuple[np.ndarray, int]:
    """Load an audio file (.wav, .mp3, .flac, .ogg, .aiff, etc.) and convert to interleaved stereo float32 at target_sr.

    Returns:
        (stereo_audio, sample_rate) where stereo_audio is shape (frames, 2) in range [-1.0, 1.0].
    """
    if not file_path or not os.path.isfile(file_path):
        raise FileNotFoundError(f"Audio file not found: {file_path}")

    # 1. Primary loader: soundfile
    try:
        import soundfile as sf
        data, sr = sf.read(file_path, dtype="float32", always_2d=True)
    except Exception as sf_err:
        # 2. Fallback loader: scipy.io.wavfile (for WAV files)
        try:
            import scipy.io.wavfile as wav
            sr, raw_data = wav.read(file_path)
            if raw_data.dtype == np.int16:
                data = (raw_data / 32768.0).astype(np.float32)
            elif raw_data.dtype == np.int32:
                data = (raw_data / 2147483648.0).astype(np.float32)
            elif raw_data.dtype == np.uint8:
                data = ((raw_data - 128) / 128.0).astype(np.float32)
            else:
                data = raw_data.astype(np.float32)
            if data.ndim == 1:
                data = np.column_stack((data, data))
        except Exception:
            raise RuntimeError(f"Unable to decode audio file {file_path}: {sf_err}") from sf_err

    # Standardize to 2 channels
    if data.ndim == 1:
        data = np.column_stack((data, data))
    elif data.shape[1] == 1:
        data = np.column_stack((data[:, 0], data[:, 0]))
    elif data.shape[1] > 2:
        data = data[:, :2]

    # Resample to engine rate (48000 Hz)
    if sr != target_sr:
        data = resample_audio(data, sr, target_sr)

    # Soft clamp safely to [-1.0, 1.0]
    data = np.clip(data, -1.0, 1.0).astype(np.float32)
    return data, target_sr


class AudioPlayerWorker(QThread):
    """Background streaming worker that pushes audio chunks into the engine ring buffer."""

    playback_started = Signal(int)             # node_id
    playback_paused = Signal(int, float)     # node_id, progress (0.0 to 1.0)
    playback_progress = Signal(int, float)     # node_id, progress (0.0 to 1.0)
    playback_finished = Signal(int)            # node_id
    playback_stopped = Signal(int)             # node_id
    playback_error = Signal(int, str)          # node_id, error message

    def __init__(
        self,
        engine: Any,
        node_id: int,
        audio_data: np.ndarray,
        sample_rate: int = 48000,
        loop: bool = False,
        start_frame: int = 0,
        file_path: str = "",
        parent: Optional[QObject] = None,
    ) -> None:
        super().__init__(parent)
        self.engine = engine
        self.node_id = node_id
        self.audio_data = audio_data
        self.sample_rate = sample_rate
        self.loop = loop
        self.start_frame = max(0, int(start_frame))
        self.current_frame = self.start_frame
        self.file_path = file_path
        self._cancelled = False
        self._pausing = False

    def cancel(self) -> None:
        self._cancelled = True

    def pause(self) -> None:
        self._pausing = True
        self._cancelled = True

    def set_loop(self, loop: bool) -> None:
        self.loop = bool(loop)

    def _read_engine_clock(self) -> Tuple[bool, Optional[int], int]:
        try:
            stats = self.engine.get_engine_stats()
            if stats is not None and hasattr(stats, "processed_blocks"):
                bf = int(getattr(stats, "block_frames", 480) or 480)
                return bool(getattr(stats, "running", True)), int(stats.processed_blocks), max(1, bf)
        except Exception:
            pass
        return True, None, 480

    def run(self) -> None:
        try:
            total_frames = len(self.audio_data)
            if total_frames == 0 or self.engine is None:
                self.playback_finished.emit(self.node_id)
                return

            self.playback_started.emit(self.node_id)

            # Clear any previously queued audio in the engine
            self.engine.clear_source_audio(self.node_id)

            chunk_size = 2400  # 50 ms chunks @ 48 kHz
            target_buffer_frames = max(4800, int(round(0.30 * self.sample_rate)))
            idx = min(self.start_frame, total_frames)
            self.current_frame = idx
            queued_est = 0

            _, last_blocks, block_frames = self._read_engine_clock()
            last_clock_advance_t = time.monotonic()
            last_wall_t = last_clock_advance_t
            prefilled_while_stopped = False

            while not self._cancelled:
                running, cur_blocks, block_frames = self._read_engine_clock()

                if cur_blocks is not None and last_blocks is not None:
                    delta_blocks = max(0, cur_blocks - last_blocks)
                    last_blocks = cur_blocks
                    if delta_blocks > 0:
                        last_clock_advance_t = time.monotonic()
                        queued_est = max(0, queued_est - delta_blocks * block_frames)
                else:
                    now = time.monotonic()
                    dt = max(0.0, now - last_wall_t)
                    last_wall_t = now
                    queued_est = max(0, queued_est - int(dt * self.sample_rate))

                can_push = running or (not prefilled_while_stopped)
                if can_push:
                    while not self._cancelled and queued_est < target_buffer_frames:
                        if idx >= total_frames:
                            if self.loop:
                                idx = 0
                            else:
                                break
                        space = target_buffer_frames - queued_est
                        want = min(chunk_size, total_frames - idx, max(480, space))
                        chunk = self.audio_data[idx : idx + want]
                        if len(chunk) == 0:
                            break
                        written = int(self.engine.push_source_audio(self.node_id, chunk))
                        if written <= 0:
                            # Ring buffer full or source node not ready; retry next tick without dropping frames
                            break
                        idx += written
                        queued_est += written
                    if not running and queued_est > 0:
                        prefilled_while_stopped = True

                if self.loop:
                    heard_idx = (idx - queued_est) % total_frames
                    self.current_frame = heard_idx
                    progress = float(heard_idx) / float(total_frames)
                    self.playback_progress.emit(self.node_id, progress)
                else:
                    heard_idx = min(total_frames, max(0, idx - queued_est))
                    self.current_frame = heard_idx
                    progress = float(heard_idx) / float(total_frames)
                    self.playback_progress.emit(self.node_id, progress)

                    if idx >= total_frames:
                        if not running or queued_est <= 0:
                            self.playback_progress.emit(self.node_id, 1.0)
                            break
                        if cur_blocks is not None and (time.monotonic() - last_clock_advance_t) > 2.0:
                            self.playback_progress.emit(self.node_id, 1.0)
                            break

                self.msleep(20)

            if self._pausing:
                pass
            elif self._cancelled:
                self.playback_stopped.emit(self.node_id)
            else:
                self.playback_finished.emit(self.node_id)

        except Exception as exc:
            logger.exception("Audio player error on node %d: %s", self.node_id, exc)
            self.playback_error.emit(self.node_id, str(exc))


class AudioPlayerManager(QObject):
    """Singleton manager orchestrating active audio file playback workers."""

    playback_started = Signal(int)
    playback_paused = Signal(int, float)
    playback_progress = Signal(int, float)
    playback_finished = Signal(int)
    playback_stopped = Signal(int)
    playback_error = Signal(int, str)

    def __init__(self, parent: Optional[QObject] = None) -> None:
        super().__init__(parent)
        self._active_workers: Dict[int, AudioPlayerWorker] = {}
        self._paused_state: Dict[int, Tuple[str, int, int]] = {}
        self._cached_audio: Dict[str, Tuple[np.ndarray, int]] = {}

    def is_playing(self, node_id: int) -> bool:
        w = self._active_workers.get(node_id)
        return w is not None and w.isRunning()

    def is_paused(self, node_id: int) -> bool:
        return node_id in self._paused_state

    def get_audio_data(self, file_path: str) -> Tuple[np.ndarray, int]:
        """Get preloaded/cached audio data or load it from disk."""
        norm_path = os.path.abspath(file_path)
        if norm_path not in self._cached_audio:
            data, sr = load_audio_file(norm_path)
            self._cached_audio[norm_path] = (data, sr)
        return self._cached_audio[norm_path]

    def play(
        self,
        engine: Any,
        node_id: int,
        file_path: str,
        loop: bool = False,
        start_frame: int = 0,
    ) -> bool:
        """Trigger audio playback starting from start_frame (0 by default)."""
        # Stop existing worker on this node if any
        self.stop(engine, node_id)

        if not file_path or not os.path.isfile(file_path):
            self.playback_error.emit(node_id, f"File not found: {file_path}")
            return False

        norm_path = os.path.abspath(file_path)
        try:
            audio_data, sample_rate = self.get_audio_data(norm_path)
        except Exception as exc:
            self.playback_error.emit(node_id, str(exc))
            return False

        worker = AudioPlayerWorker(
            engine=engine,
            node_id=node_id,
            audio_data=audio_data,
            sample_rate=sample_rate,
            loop=loop,
            start_frame=start_frame,
            file_path=norm_path,
            parent=self,
        )
        worker.playback_started.connect(self._on_started)
        worker.playback_progress.connect(self._on_progress)
        worker.playback_finished.connect(self._on_finished)
        worker.playback_stopped.connect(self._on_stopped)
        worker.playback_error.connect(self._on_error)
        worker.finished.connect(lambda w=worker, nid=node_id: self._cleanup_worker(nid, w))

        self._active_workers[node_id] = worker
        worker.start()
        return True

    def pause(self, engine: Any, node_id: int) -> None:
        """Pause playback, preserving the current frame so Play resumes from here."""
        worker = self._active_workers.pop(node_id, None)
        if worker is None:
            return
        total_frames = max(1, len(worker.audio_data))
        paused_frame = min(total_frames, max(0, int(worker.current_frame)))
        norm_path = worker.file_path
        if worker.isRunning():
            worker.pause()
            worker.wait(300)
            paused_frame = min(total_frames, max(0, int(worker.current_frame)))
        if engine:
            try:
                engine.clear_source_audio(node_id)
            except Exception:
                pass
        if norm_path:
            self._paused_state[node_id] = (norm_path, paused_frame, len(worker.audio_data))
        progress = float(paused_frame) / float(total_frames)
        self.playback_paused.emit(node_id, progress)

    def toggle_play_pause(
        self,
        engine: Any,
        node_id: int,
        file_path: str,
        loop: bool = False,
    ) -> bool:
        """Toggle between Play/Resume and Pause on a single Play/Pause control."""
        if self.is_playing(node_id):
            self.pause(engine, node_id)
            return True
        norm_path = os.path.abspath(file_path) if file_path else ""
        paused = self._paused_state.pop(node_id, None)
        start_frame = 0
        if paused is not None and paused[0] == norm_path and paused[1] < paused[2]:
            start_frame = paused[1]
        return self.play(engine, node_id, file_path, loop=loop, start_frame=start_frame)

    def set_loop(self, node_id: int, loop: bool) -> None:
        """Dynamically toggle looping on a running worker."""
        worker = self._active_workers.get(node_id)
        if worker is not None:
            worker.set_loop(loop)

    def stop(self, engine: Any, node_id: int) -> None:
        """Stop playback and clear the engine buffer and paused position for this node."""
        self._paused_state.pop(node_id, None)
        worker = self._active_workers.pop(node_id, None)
        if worker and worker.isRunning():
            worker.cancel()
            worker.wait(300)
        if engine:
            try:
                engine.clear_source_audio(node_id)
            except Exception:
                pass
        self.playback_stopped.emit(node_id)

    def _cleanup_worker(self, node_id: int, worker: AudioPlayerWorker) -> None:
        if self._active_workers.get(node_id) is worker:
            self._active_workers.pop(node_id, None)

    def _on_started(self, node_id: int) -> None:
        self.playback_started.emit(node_id)

    def _on_progress(self, node_id: int, progress: float) -> None:
        self.playback_progress.emit(node_id, progress)

    def _on_finished(self, node_id: int) -> None:
        self._paused_state.pop(node_id, None)
        self.playback_finished.emit(node_id)

    def _on_stopped(self, node_id: int) -> None:
        self.playback_stopped.emit(node_id)

    def _on_error(self, node_id: int, err: str) -> None:
        self.playback_error.emit(node_id, err)

    def _cleanup(self, node_id: int) -> None:
        self._active_workers.pop(node_id, None)


_GLOBAL_PLAYER_MANAGER: Optional[AudioPlayerManager] = None


def get_player_manager() -> AudioPlayerManager:
    global _GLOBAL_PLAYER_MANAGER
    if _GLOBAL_PLAYER_MANAGER is None:
        _GLOBAL_PLAYER_MANAGER = AudioPlayerManager()
    return _GLOBAL_PLAYER_MANAGER
