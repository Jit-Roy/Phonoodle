use std::collections::VecDeque;
use std::sync::Mutex;
use std::sync::atomic::{AtomicI32, AtomicU32, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Debug, PartialEq)]
pub struct NodeMeter {
    pub node_id: u64,
    pub peak_left: f32,
    pub peak_right: f32,
    pub rms_left: f32,
    pub rms_right: f32,
    pub active: bool,
    pub xruns: u32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct EngineStats {
    pub running: bool,
    pub sample_rate: u32,
    pub block_frames: u32,
    pub active_nodes: u32,
    pub active_connections: u32,
    pub virtual_endpoints: u32,
    pub total_xruns: u32,
    pub cpu_load_percent: f32,
    pub processed_blocks: u64,
    pub device_change_seq: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogLevel {
    Info = 0,
    Warn = 1,
    Error = 2,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogEntry {
    pub timestamp_ms: u64,
    pub level: LogLevel,
    pub node_id: u64,
    pub message: String,
}

pub struct LogQueue {
    inner: Mutex<VecDeque<LogEntry>>,
}

impl Default for LogQueue {
    fn default() -> Self {
        Self::new()
    }
}

impl LogQueue {
    #[must_use]
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(VecDeque::with_capacity(256)),
        }
    }

    pub fn push(&self, level: LogLevel, node_id: u64, message: impl Into<String>) {
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as u64);
        if let Ok(mut guard) = self.inner.lock() {
            if guard.len() >= 512 {
                guard.pop_front();
            }
            guard.push_back(LogEntry {
                timestamp_ms: now_ms,
                level,
                node_id,
                message: message.into(),
            });
        }
    }

    pub fn drain_all(&self) -> Vec<LogEntry> {
        if let Ok(mut guard) = self.inner.lock() {
            guard.drain(..).collect()
        } else {
            Vec::new()
        }
    }
}

pub struct NodeRuntimeParams {
    pub volume: AtomicU32,
    pub gain_db: AtomicU32,
    pub muted: AtomicI32,
    pub chan_map_l: AtomicI32,
    pub chan_map_r: AtomicI32,
    pub eq_gains_db: [AtomicU32; 5],
    pub peak_l: AtomicU32,
    pub peak_r: AtomicU32,
    pub rms_l: AtomicU32,
    pub rms_r: AtomicU32,
    pub active: AtomicU32,
}

impl Default for NodeRuntimeParams {
    fn default() -> Self {
        Self {
            volume: AtomicU32::new(1.0f32.to_bits()),
            gain_db: AtomicU32::new(0.0f32.to_bits()),
            muted: AtomicI32::new(0),
            chan_map_l: AtomicI32::new(0),
            chan_map_r: AtomicI32::new(1),
            eq_gains_db: [
                AtomicU32::new(0.0f32.to_bits()),
                AtomicU32::new(0.0f32.to_bits()),
                AtomicU32::new(0.0f32.to_bits()),
                AtomicU32::new(0.0f32.to_bits()),
                AtomicU32::new(0.0f32.to_bits()),
            ],
            peak_l: AtomicU32::new(0),
            peak_r: AtomicU32::new(0),
            rms_l: AtomicU32::new(0),
            rms_r: AtomicU32::new(0),
            active: AtomicU32::new(0),
        }
    }
}

impl NodeRuntimeParams {
    pub fn store_f32(slot: &AtomicU32, val: f32) {
        slot.store(val.to_bits(), Ordering::Relaxed);
    }

    #[must_use]
    pub fn load_f32(slot: &AtomicU32) -> f32 {
        f32::from_bits(slot.load(Ordering::Relaxed))
    }
}
