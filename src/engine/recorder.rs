use std::fs::File;
use std::io::{BufWriter, Seek, SeekFrom, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use crate::engine::dsp::StereoRingBuffer;

use crate::engine::types::{LogLevel, LogQueue};

pub struct WavFileRecorder {
    path: PathBuf,
    sample_rate: u32,
    logs: Arc<LogQueue>,
    ring: Arc<StereoRingBuffer>,
    running: Arc<AtomicBool>,
    worker: Mutex<Option<JoinHandle<()>>>,
}

impl WavFileRecorder {
    #[must_use]
    pub fn new(path: impl Into<PathBuf>, sample_rate: u32, logs: Arc<LogQueue>) -> Self {
        Self {
            path: path.into(),
            sample_rate: sample_rate.max(8_000),
            logs,
            ring: Arc::new(StereoRingBuffer::new(65_536)),
            running: Arc::new(AtomicBool::new(false)),
            worker: Mutex::new(None),
        }
    }

    pub fn start(&self) -> bool {
        if self.running.swap(true, Ordering::AcqRel) {
            return true;
        }
        if self.path.as_os_str().is_empty() {
            self.running.store(false, Ordering::Release);
            return false;
        }
        self.ring.reset();
        let path = self.path.clone();
        let sample_rate = self.sample_rate;
        let logs = Arc::clone(&self.logs);
        let ring = Arc::clone(&self.ring);
        let running = Arc::clone(&self.running);
        let handle = thread::spawn(move || {
            writer_loop(&path, sample_rate, &logs, &ring, &running);
        });
        if let Ok(mut guard) = self.worker.lock() {
            *guard = Some(handle);
        }
        true
    }

    pub fn stop(&self) {
        if !self.running.swap(false, Ordering::AcqRel) {
            return;
        }
        if let Ok(mut guard) = self.worker.lock()
            && let Some(handle) = guard.take()
        {
            let _ = handle.join();
        }
    }

    pub fn push_stereo(&self, stereo: &[f32]) {
        if self.running.load(Ordering::Relaxed) {
            self.ring.write(stereo);
        }
    }

    #[must_use]
    pub fn xruns(&self) -> u32 {
        self.ring.overruns()
    }
}

impl Drop for WavFileRecorder {
    fn drop(&mut self) {
        self.stop();
    }
}

fn build_ieee_float_wav_header(sample_rate: u32, channels: u16, data_bytes: u32) -> [u8; 44] {
    let mut hdr = [0u8; 44];
    let block_align = channels * 4;
    let byte_rate = sample_rate * u32::from(block_align);
    hdr[0..4].copy_from_slice(b"RIFF");
    hdr[4..8].copy_from_slice(&(36u32.saturating_add(data_bytes)).to_le_bytes());
    hdr[8..12].copy_from_slice(b"WAVE");
    hdr[12..16].copy_from_slice(b"fmt ");
    hdr[16..20].copy_from_slice(&16u32.to_le_bytes());
    hdr[20..22].copy_from_slice(&3u16.to_le_bytes()); // WAVE_FORMAT_IEEE_FLOAT
    hdr[22..24].copy_from_slice(&channels.to_le_bytes());
    hdr[24..28].copy_from_slice(&sample_rate.to_le_bytes());
    hdr[28..32].copy_from_slice(&byte_rate.to_le_bytes());
    hdr[32..34].copy_from_slice(&block_align.to_le_bytes());
    hdr[34..36].copy_from_slice(&32u16.to_le_bytes());
    hdr[36..40].copy_from_slice(b"data");
    hdr[40..44].copy_from_slice(&data_bytes.to_le_bytes());
    hdr
}

fn writer_loop(
    path: &PathBuf,
    sample_rate: u32,
    logs: &LogQueue,
    ring: &StereoRingBuffer,
    running: &AtomicBool,
) {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let Ok(file) = File::create(path) else {
        logs.push(
            LogLevel::Error,
            0,
            format!("Failed to open recording file: {}", path.display()),
        );
        running.store(false, Ordering::Release);
        return;
    };
    let mut writer = BufWriter::new(file);
    let init_hdr = build_ieee_float_wav_header(sample_rate, 2, 0);
    if writer.write_all(&init_hdr).is_err() {
        running.store(false, Ordering::Release);
        return;
    }

    let mut buf = vec![0.0f32; 2048 * 2];
    let mut total_bytes: u64 = 0;

    while running.load(Ordering::Acquire) || ring.available_read() > 0 {
        let avail = ring.available_read();
        if avail == 0 {
            if !running.load(Ordering::Acquire) {
                break;
            }
            thread::sleep(Duration::from_millis(5));
            continue;
        }
        let chunk_frames = avail.min(2048);
        let got = ring.read(&mut buf[..chunk_frames * 2]);
        if got > 0 {
            for &sample in &buf[..got * 2] {
                if writer.write_all(&sample.to_le_bytes()).is_err() {
                    break;
                }
            }
            total_bytes = total_bytes.saturating_add((got * 8) as u64);
        }
    }

    let _ = writer.flush();
    if let Ok(mut file) = writer.into_inner() {
        let clamped = total_bytes.min(u32::MAX as u64 - 36) as u32;
        let final_hdr = build_ieee_float_wav_header(sample_rate, 2, clamped);
        if file.seek(SeekFrom::Start(0)).is_ok() {
            let _ = file.write_all(&final_hdr);
        }
    }
}
