use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use crate::engine::dsp::resample_stereo;
use web_time::Instant;

use crate::engine::types::{LogLevel, LogQueue};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlayerNodeStatus {
    pub playing: bool,
    pub paused: bool,
    pub finished: bool,
    pub progress: f32,
    pub file_path: String,
    pub last_error: Option<String>,
}

struct ActiveWorker {
    file_path: String,
    cancelled: Arc<AtomicBool>,
    loop_flag: Arc<AtomicBool>,
    current_frame: Arc<AtomicUsize>,
    total_frames: usize,
    handle: Option<JoinHandle<()>>,
}

pub trait PlayerSink: Send + Sync {
    fn clear_source(&self, node_id: u64);
    fn push_source(&self, node_id: u64, stereo: &[f32]) -> usize;
    fn clock_snapshot(&self) -> (bool, u64, u32);
}

pub struct PlayerManager {
    statuses: Arc<Mutex<HashMap<u64, PlayerNodeStatus>>>,
    workers: Mutex<HashMap<u64, ActiveWorker>>,
    paused_positions: Mutex<HashMap<u64, (String, usize, usize)>>,
    cache: Mutex<HashMap<String, Arc<Vec<f32>>>>,
    sample_rate: u32,
    logs: Arc<LogQueue>,
}

impl PlayerManager {
    #[must_use]
    pub fn new(sample_rate: u32, logs: Arc<LogQueue>) -> Self {
        Self {
            statuses: Arc::new(Mutex::new(HashMap::new())),
            workers: Mutex::new(HashMap::new()),
            paused_positions: Mutex::new(HashMap::new()),
            cache: Mutex::new(HashMap::new()),
            sample_rate: sample_rate.max(8_000),
            logs,
        }
    }

    pub fn load_audio_file(&self, file_path: &str) -> Result<Arc<Vec<f32>>, String> {
        if file_path.is_empty() || !Path::new(file_path).is_file() {
            return Err(format!("Audio file not found: {file_path}"));
        }
        if let Ok(cache) = self.cache.lock()
            && let Some(cached) = cache.get(file_path)
        {
            return Ok(Arc::clone(cached));
        }

        let bytes = std::fs::read(file_path)
            .map_err(|e| format!("Failed to read {file_path}: {e}"))?;
        let ext = Path::new(file_path)
            .extension()
            .and_then(|s| s.to_str())
            .map(str::to_ascii_lowercase);
        let (_info, decoded) = craft_audio::decode(&bytes, ext.as_deref())
            .map_err(|e| format!("Failed to decode {file_path}: {e}"))?;

        let frames = decoded.frames();
        let mut stereo = Vec::with_capacity(frames * 2);
        match decoded.channels.len() {
            0 => return Err(format!("Audio file contains zero channels: {file_path}")),
            1 => {
                for &s in &decoded.channels[0][..frames] {
                    let v = s.clamp(-1.0, 1.0);
                    stereo.push(v);
                    stereo.push(v);
                }
            }
            _ => {
                let left = &decoded.channels[0];
                let right = &decoded.channels[1];
                for i in 0..frames {
                    stereo.push(left[i].clamp(-1.0, 1.0));
                    stereo.push(right[i].clamp(-1.0, 1.0));
                }
            }
        }

        let resampled = if decoded.sample_rate > 0 && decoded.sample_rate != self.sample_rate {
            resample_stereo(&stereo, decoded.sample_rate, self.sample_rate)
        } else {
            stereo
        };
        let arc = Arc::new(resampled);
        if let Ok(mut cache) = self.cache.lock() {
            if cache.len() >= 16 {
                cache.clear();
            }
            cache.insert(file_path.to_owned(), Arc::clone(&arc));
        }
        Ok(arc)
    }

    pub fn play(
        &self,
        sink: Arc<dyn PlayerSink>,
        node_id: u64,
        file_path: &str,
        loop_playback: bool,
    ) -> Result<(), String> {
        self.play_from_frame(sink, node_id, file_path, loop_playback, 0)
    }

    pub fn toggle_play_pause(
        &self,
        sink: Arc<dyn PlayerSink>,
        node_id: u64,
        file_path: &str,
        loop_playback: bool,
    ) -> Result<(), String> {
        if self.is_playing(node_id) {
            self.pause(sink.as_ref(), node_id);
            return Ok(());
        }
        let resume_frame = self
            .paused_positions
            .lock()
            .ok()
            .and_then(|mut map| {
                let entry = map.remove(&node_id)?;
                if entry.0 == file_path {
                    Some(entry.1)
                } else {
                    None
                }
            })
            .unwrap_or(0);
        self.play_from_frame(sink, node_id, file_path, loop_playback, resume_frame)
    }

    pub fn pause(&self, sink: &dyn PlayerSink, node_id: u64) {
        let removed = self.workers.lock().ok().and_then(|mut w| w.remove(&node_id));
        if let Some(mut worker) = removed {
            worker.cancelled.store(true, Ordering::Release);
            if let Some(h) = worker.handle.take() {
                let _ = h.join();
            }
            sink.clear_source(node_id);
            let frame = worker.current_frame.load(Ordering::Acquire).min(worker.total_frames);
            let prog = if worker.total_frames > 0 {
                (frame as f32 / worker.total_frames as f32).clamp(0.0, 1.0)
            } else {
                0.0
            };
            if let Ok(mut map) = self.paused_positions.lock() {
                map.insert(node_id, (worker.file_path.clone(), frame, worker.total_frames));
            }
            self.set_status(
                node_id,
                PlayerNodeStatus {
                    playing: false,
                    paused: true,
                    finished: false,
                    progress: prog,
                    file_path: worker.file_path.clone(),
                    last_error: None,
                },
            );
        }
    }

    fn play_from_frame(
        &self,
        sink: Arc<dyn PlayerSink>,
        node_id: u64,
        file_path: &str,
        loop_playback: bool,
        start_frame: usize,
    ) -> Result<(), String> {
        self.stop(sink.as_ref(), node_id);
        let audio = match self.load_audio_file(file_path) {
            Ok(a) => a,
            Err(err) => {
                self.set_status(
                    node_id,
                    PlayerNodeStatus {
                        playing: false,
                        paused: false,
                        finished: false,
                        progress: 0.0,
                        file_path: file_path.to_owned(),
                        last_error: Some(err.clone()),
                    },
                );
                self.logs.push(LogLevel::Error, node_id, err.clone());
                return Err(err);
            }
        };

        let total_frames = audio.len() / 2;
        let clamped_start = if total_frames > 0 {
            start_frame.min(total_frames.saturating_sub(1))
        } else {
            0
        };
        let cancelled = Arc::new(AtomicBool::new(false));
        let loop_flag = Arc::new(AtomicBool::new(loop_playback));
        let current_frame = Arc::new(AtomicUsize::new(clamped_start));
        let init_prog = if total_frames > 0 {
            (clamped_start as f32 / total_frames as f32).clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.set_status(
            node_id,
            PlayerNodeStatus {
                playing: true,
                paused: false,
                finished: false,
                progress: init_prog,
                file_path: file_path.to_owned(),
                last_error: None,
            },
        );

        let statuses = Arc::clone(&self.statuses);
        let cancel_cl = Arc::clone(&cancelled);
        let loop_cl = Arc::clone(&loop_flag);
        let frame_cl = Arc::clone(&current_frame);
        let sr = self.sample_rate;
        let path_owned = file_path.to_owned();
        let logs = Arc::clone(&self.logs);

        let handle = thread::spawn(move || {
            run_player_worker(
                sink,
                node_id,
                audio,
                sr,
                clamped_start,
                path_owned,
                statuses,
                cancel_cl,
                loop_cl,
                frame_cl,
                logs,
            );
        });

        if let Ok(mut workers) = self.workers.lock() {
            workers.insert(
                node_id,
                ActiveWorker {
                    file_path: file_path.to_owned(),
                    cancelled,
                    loop_flag,
                    current_frame,
                    total_frames,
                    handle: Some(handle),
                },
            );
        }
        Ok(())
    }

    pub fn stop(&self, sink: &dyn PlayerSink, node_id: u64) {
        if let Ok(mut map) = self.paused_positions.lock() {
            map.remove(&node_id);
        }
        let removed = self.workers.lock().ok().and_then(|mut w| w.remove(&node_id));
        if let Some(mut worker) = removed {
            worker.cancelled.store(true, Ordering::Release);
            if let Some(h) = worker.handle.take() {
                let _ = h.join();
            }
        }
        sink.clear_source(node_id);
        if let Ok(mut st) = self.statuses.lock()
            && let Some(entry) = st.get_mut(&node_id)
        {
            entry.playing = false;
            entry.paused = false;
            entry.finished = false;
            entry.progress = 0.0;
            entry.last_error = None;
        }
    }

    pub fn set_loop(&self, node_id: u64, loop_playback: bool) {
        if let Ok(workers) = self.workers.lock()
            && let Some(w) = workers.get(&node_id)
        {
            w.loop_flag.store(loop_playback, Ordering::Release);
        }
    }

    #[must_use]
    pub fn is_playing(&self, node_id: u64) -> bool {
        self.statuses
            .lock()
            .ok()
            .and_then(|st| st.get(&node_id).map(|s| s.playing))
            .unwrap_or(false)
    }

    pub fn stop_all(&self, sink: &dyn PlayerSink) {
        let ids: Vec<u64> = self
            .workers
            .lock()
            .map(|w| w.keys().copied().collect())
            .unwrap_or_default();
        for id in ids {
            self.stop(sink, id);
        }
    }

    #[must_use]
    pub fn status(&self, node_id: u64) -> PlayerNodeStatus {
        self.statuses
            .lock()
            .ok()
            .and_then(|st| st.get(&node_id).cloned())
            .unwrap_or_default()
    }

    #[must_use]
    pub fn all_statuses(&self) -> HashMap<u64, PlayerNodeStatus> {
        self.statuses
            .lock()
            .map(|st| st.clone())
            .unwrap_or_default()
    }

    fn set_status(&self, node_id: u64, status: PlayerNodeStatus) {
        if let Ok(mut st) = self.statuses.lock() {
            st.insert(node_id, status);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn run_player_worker(
    sink: Arc<dyn PlayerSink>,
    node_id: u64,
    audio: Arc<Vec<f32>>,
    sample_rate: u32,
    start_frame: usize,
    file_path: String,
    statuses: Arc<Mutex<HashMap<u64, PlayerNodeStatus>>>,
    cancelled: Arc<AtomicBool>,
    loop_flag: Arc<AtomicBool>,
    current_frame: Arc<AtomicUsize>,
    logs: Arc<LogQueue>,
) {
    let total_frames = audio.len() / 2;
    if total_frames == 0 {
        let msg = "Audio file contains no audio frames".to_owned();
        logs.push(LogLevel::Error, node_id, msg.clone());
        if let Ok(mut st) = statuses.lock() {
            st.insert(
                node_id,
                PlayerNodeStatus {
                    playing: false,
                    paused: false,
                    finished: false,
                    progress: 0.0,
                    file_path,
                    last_error: Some(msg),
                },
            );
        }
        return;
    }

    sink.clear_source(node_id);

    let chunk_size = 2400usize;
    let target_buffer_frames = ((0.30 * f64::from(sample_rate)).round() as usize).max(4800);
    let mut idx = start_frame.min(total_frames.saturating_sub(1));
    let mut queued_est = 0usize;
    let (_, mut last_blocks, _) = sink.clock_snapshot();
    let mut prefilled_while_stopped = false;
    let mut last_wall = Instant::now();

    while !cancelled.load(Ordering::Acquire) {
        let (running, cur_blocks, block_frames) = sink.clock_snapshot();
        let bf = block_frames.max(1) as usize;
        if running {
            let delta = cur_blocks.saturating_sub(last_blocks) as usize;
            if delta > 0 {
                queued_est = queued_est.saturating_sub(delta * bf);
                last_blocks = cur_blocks;
                last_wall = Instant::now();
            } else if last_wall.elapsed() >= Duration::from_secs(2) {
                queued_est = 0;
            }
        } else {
            last_wall = Instant::now();
            last_blocks = cur_blocks;
        }

        let can_push = running || !prefilled_while_stopped;
        if can_push {
            while !cancelled.load(Ordering::Acquire) && queued_est < target_buffer_frames {
                if idx >= total_frames {
                    if loop_flag.load(Ordering::Acquire) {
                        idx = 0;
                    } else {
                        break;
                    }
                }
                let space = target_buffer_frames.saturating_sub(queued_est);
                let want = chunk_size.min(total_frames - idx).min(space.max(480));
                if want == 0 {
                    break;
                }
                let written = sink.push_source(node_id, &audio[idx * 2..(idx + want) * 2]);
                if written == 0 {
                    break;
                }
                idx += written;
                queued_est += written;
            }
            if !running && queued_est > 0 {
                prefilled_while_stopped = true;
            }
        }

        let looping = loop_flag.load(Ordering::Acquire);
        let heard = if looping {
            (idx as isize - queued_est as isize).rem_euclid(total_frames as isize) as usize
        } else {
            idx.saturating_sub(queued_est).min(total_frames)
        };
        current_frame.store(heard, Ordering::Release);
        let progress = heard as f32 / total_frames as f32;

        if let Ok(mut st) = statuses.lock()
            && let Some(entry) = st.get_mut(&node_id)
        {
            entry.progress = progress.clamp(0.0, 1.0);
        }

        if !looping && idx >= total_frames && queued_est == 0 {
            break;
        }
        thread::sleep(Duration::from_millis(12));
    }

    let was_cancelled = cancelled.load(Ordering::Acquire);
    if !was_cancelled {
        logs.push(LogLevel::Info, node_id, "Audio Player finished playback");
        if let Ok(mut st) = statuses.lock()
            && let Some(entry) = st.get_mut(&node_id)
        {
            entry.playing = false;
            entry.paused = false;
            entry.finished = true;
            entry.progress = 1.0;
        }
    }
}
