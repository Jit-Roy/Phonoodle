pub mod dsp;
pub mod graph;
pub mod player;
pub mod recorder;
pub mod types;
#[cfg(target_os = "windows")]
pub mod wasapi;

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use crate::core::{DeviceInfo, ProcessInfo, ProjectModel};
use web_time::Instant;

use crate::engine::graph::{CompiledGraphSnapshot, NodeResource, compile_project_snapshot};
use crate::engine::player::{PlayerManager, PlayerNodeStatus, PlayerSink};
use crate::engine::types::NodeRuntimeParams;

pub use crate::engine::player::PlayerNodeStatus as AudioPlayerStatus;
pub use crate::engine::types::{EngineStats, LogEntry, LogLevel, LogQueue, NodeMeter};

struct SharedEngineState {
    sample_rate: u32,
    block_frames: usize,
    running: AtomicBool,
    rt_in_flight: AtomicBool,
    processed_blocks: AtomicU64,
    cpu_load_bits: AtomicU32,
    active_nodes: AtomicU32,
    active_connections: AtomicU32,
    resources: Mutex<HashMap<u64, NodeResource>>,
    pending_snapshot: Mutex<Option<CompiledGraphSnapshot>>,
    retired_snapshots: Mutex<Vec<CompiledGraphSnapshot>>,
    snapshot_seq: AtomicU64,
    logs: Arc<LogQueue>,
    #[cfg(target_os = "windows")]
    device_mgr: wasapi::DeviceManager,
    #[cfg(target_os = "windows")]
    master_tick_event: isize,
    #[cfg(target_os = "windows")]
    stop_event: isize,
}

impl PlayerSink for SharedEngineState {
    fn clear_source(&self, node_id: u64) {
        for _ in 0..200 {
            if !self.rt_in_flight.load(Ordering::Acquire) {
                break;
            }
            std::hint::spin_loop();
        }
        if let Ok(guard) = self.resources.lock()
            && let Some(res) = guard.get(&node_id)
            && let Some(ring) = &res.test_in_ring
        {
            ring.reset();
        }
    }

    fn push_source(&self, node_id: u64, stereo: &[f32]) -> usize {
        if let Ok(guard) = self.resources.lock()
            && let Some(res) = guard.get(&node_id)
            && let Some(ring) = &res.test_in_ring
        {
            return ring.write(stereo);
        }
        0
    }

    fn clock_snapshot(&self) -> (bool, u64, u32) {
        (
            self.running.load(Ordering::Acquire),
            self.processed_blocks.load(Ordering::Relaxed),
            self.block_frames as u32,
        )
    }
}

pub struct PhonoodleEngine {
    shared: Arc<SharedEngineState>,
    player_mgr: Arc<PlayerManager>,
    rt_thread: Mutex<Option<JoinHandle<()>>>,
}

impl PhonoodleEngine {
    #[must_use]
    pub fn new(sample_rate: u32, block_frames: usize) -> Self {
        let sr = if sample_rate == 0 { 48_000 } else { sample_rate.max(8_000) };
        let bf = if block_frames == 0 { 480 } else { block_frames.max(64) };
        let logs = Arc::new(LogQueue::new());
        #[cfg(target_os = "windows")]
        let (master_ev, stop_ev) = create_win32_events();
        let shared = Arc::new(SharedEngineState {
            sample_rate: sr,
            block_frames: bf,
            running: AtomicBool::new(false),
            rt_in_flight: AtomicBool::new(false),
            processed_blocks: AtomicU64::new(0),
            cpu_load_bits: AtomicU32::new(0),
            active_nodes: AtomicU32::new(0),
            active_connections: AtomicU32::new(0),
            resources: Mutex::new(HashMap::new()),
            pending_snapshot: Mutex::new(None),
            retired_snapshots: Mutex::new(Vec::new()),
            snapshot_seq: AtomicU64::new(0),
            logs: Arc::clone(&logs),
            #[cfg(target_os = "windows")]
            device_mgr: wasapi::DeviceManager::new(Arc::clone(&logs)),
            #[cfg(target_os = "windows")]
            master_tick_event: master_ev,
            #[cfg(target_os = "windows")]
            stop_event: stop_ev,
        });
        Self {
            player_mgr: Arc::new(PlayerManager::new(sr, logs)),
            shared,
            rt_thread: Mutex::new(None),
        }
    }

    pub fn start(&self) -> bool {
        if self.shared.running.swap(true, Ordering::AcqRel) {
            return true;
        }
        #[cfg(target_os = "windows")]
        reset_win32_event(self.shared.stop_event);

        let shared = Arc::clone(&self.shared);
        let handle = thread::spawn(move || rt_loop(shared));
        if let Ok(mut guard) = self.rt_thread.lock() {
            *guard = Some(handle);
        }
        self.shared
            .logs
            .push(LogLevel::Info, 0, "Phonoodle Rust real-time engine started");
        true
    }

    pub fn stop(&self) {
        if !self.shared.running.swap(false, Ordering::AcqRel) {
            return;
        }
        #[cfg(target_os = "windows")]
        set_win32_event(self.shared.stop_event);

        if let Ok(mut guard) = self.rt_thread.lock()
            && let Some(h) = guard.take()
        {
            let _ = h.join();
        }
        if let Ok(mut retired) = self.shared.retired_snapshots.lock() {
            retired.clear();
        }
        self.shared
            .logs
            .push(LogLevel::Info, 0, "Phonoodle Rust real-time engine stopped");
    }

    #[must_use]
    pub fn is_running(&self) -> bool {
        self.shared.running.load(Ordering::Acquire)
    }

    #[must_use]
    pub fn enumerate_devices(&self) -> Vec<DeviceInfo> {
        #[cfg(target_os = "windows")]
        {
            self.shared.device_mgr.enumerate_devices()
        }
        #[cfg(not(target_os = "windows"))]
        {
            Vec::new()
        }
    }

    #[must_use]
    pub fn enumerate_processes(&self) -> Vec<ProcessInfo> {
        #[cfg(target_os = "windows")]
        {
            self.shared.device_mgr.enumerate_processes()
        }
        #[cfg(not(target_os = "windows"))]
        {
            Vec::new()
        }
    }

    #[must_use]
    pub fn device_change_seq(&self) -> u64 {
        #[cfg(target_os = "windows")]
        {
            self.shared.device_mgr.change_sequence()
        }
        #[cfg(not(target_os = "windows"))]
        {
            1
        }
    }

    pub fn apply_project(&self, project: &ProjectModel) -> Result<(), String> {
        if let Ok(mut retired) = self.shared.retired_snapshots.lock() {
            retired.clear();
        }
        let mut res_guard = self
            .shared
            .resources
            .lock()
            .map_err(|_| "Engine resources lock poisoned".to_owned())?;
        #[cfg(target_os = "windows")]
        let master_ev = self.shared.master_tick_event;
        #[cfg(not(target_os = "windows"))]
        let master_ev = 0;

        let snap = compile_project_snapshot(
            project,
            self.shared.sample_rate,
            self.shared.block_frames,
            &mut res_guard,
            &self.shared.logs,
            master_ev,
        )?;
        self.shared
            .active_nodes
            .store(snap.topo_nodes.len() as u32, Ordering::Relaxed);
        self.shared
            .active_connections
            .store(snap.connection_count, Ordering::Relaxed);
        if let Ok(mut pend) = self.shared.pending_snapshot.lock() {
            *pend = Some(snap);
            self.shared.snapshot_seq.fetch_add(1, Ordering::Release);
        }
        Ok(())
    }

    pub fn set_float_param(&self, node_id: u64, param: &str, value: f32) -> bool {
        let Ok(guard) = self.shared.resources.lock() else { return false };
        let Some(res) = guard.get(&node_id) else { return false };
        if param == "volume" {
            NodeRuntimeParams::store_f32(&res.params.volume, value.clamp(0.0, 2.0));
            return true;
        }
        if param == "gain_db" {
            NodeRuntimeParams::store_f32(&res.params.gain_db, value.clamp(-60.0, 24.0));
            return true;
        }
        if let Some(rest) = param.strip_prefix("eq_band_")
            && let Ok(idx) = rest.parse::<usize>()
            && idx < 5
        {
            NodeRuntimeParams::store_f32(&res.params.eq_gains_db[idx], value.clamp(-18.0, 18.0));
            return true;
        }
        false
    }

    pub fn set_int_param(&self, node_id: u64, param: &str, value: i32) -> bool {
        let Ok(guard) = self.shared.resources.lock() else { return false };
        let Some(res) = guard.get(&node_id) else { return false };
        match param {
            "muted" => {
                res.params
                    .muted
                    .store(if value != 0 { 1 } else { 0 }, Ordering::Relaxed);
                true
            }
            "chan_map_l" | "channel_map_l" => {
                let clamped = if (-1..=2).contains(&value) { value } else { 0 };
                res.params.chan_map_l.store(clamped, Ordering::Relaxed);
                true
            }
            "chan_map_r" | "channel_map_r" => {
                let clamped = if (-1..=2).contains(&value) { value } else { 1 };
                res.params.chan_map_r.store(clamped, Ordering::Relaxed);
                true
            }
            _ => false,
        }
    }

    #[must_use]
    pub fn get_node_meters(&self) -> HashMap<u64, NodeMeter> {
        let mut out = HashMap::new();
        let Ok(guard) = self.shared.resources.lock() else { return out };
        for (&id, res) in &*guard {
            let mut xr = 0u32;
            #[cfg(target_os = "windows")]
            if let Some(ep) = &res.endpoint {
                xr += ep.xruns();
            }
            if let Some(rec) = &res.recorder {
                xr += rec.xruns();
            }
            out.insert(
                id,
                NodeMeter {
                    node_id: id,
                    peak_left: NodeRuntimeParams::load_f32(&res.params.peak_l),
                    peak_right: NodeRuntimeParams::load_f32(&res.params.peak_r),
                    rms_left: NodeRuntimeParams::load_f32(&res.params.rms_l),
                    rms_right: NodeRuntimeParams::load_f32(&res.params.rms_r),
                    active: res.params.active.load(Ordering::Relaxed) != 0,
                    xruns: xr,
                },
            );
        }
        out
    }

    #[must_use]
    pub fn get_stats(&self) -> EngineStats {
        let total_xruns = self
            .get_node_meters()
            .values()
            .map(|m| m.xruns)
            .sum();
        #[cfg(target_os = "windows")]
        let virtual_endpoints = self.shared.device_mgr.virtual_endpoint_count();
        #[cfg(not(target_os = "windows"))]
        let virtual_endpoints = 0;

        EngineStats {
            running: self.shared.running.load(Ordering::Acquire),
            sample_rate: self.shared.sample_rate,
            block_frames: self.shared.block_frames as u32,
            active_nodes: self.shared.active_nodes.load(Ordering::Relaxed),
            active_connections: self.shared.active_connections.load(Ordering::Relaxed),
            virtual_endpoints,
            total_xruns,
            cpu_load_percent: f32::from_bits(self.shared.cpu_load_bits.load(Ordering::Relaxed)),
            processed_blocks: self.shared.processed_blocks.load(Ordering::Relaxed),
            device_change_seq: self.device_change_seq(),
        }
    }

    #[must_use]
    pub fn poll_logs(&self) -> Vec<LogEntry> {
        self.shared.logs.drain_all()
    }

    pub fn push_source_audio(&self, node_id: u64, stereo: &[f32]) -> usize {
        self.shared.push_source(node_id, stereo)
    }

    pub fn clear_source_audio(&self, node_id: u64) {
        self.shared.clear_source(node_id);
    }

    pub fn pop_sink_audio(&self, node_id: u64, out_stereo: &mut [f32]) -> usize {
        if let Ok(guard) = self.shared.resources.lock()
            && let Some(res) = guard.get(&node_id)
            && let Some(ring) = &res.test_out_ring
        {
            let avail = ring.available_read().min(out_stereo.len() / 2);
            if avail > 0 {
                return ring.read(&mut out_stereo[..avail * 2]);
            }
        }
        0
    }

    pub fn player_play(
        &self,
        node_id: u64,
        file_path: &str,
        loop_playback: bool,
    ) -> Result<(), String> {
        self.player_mgr.play(
            Arc::clone(&self.shared) as Arc<dyn PlayerSink>,
            node_id,
            file_path,
            loop_playback,
        )
    }

    pub fn player_toggle_play_pause(
        &self,
        node_id: u64,
        file_path: &str,
        loop_playback: bool,
    ) -> Result<(), String> {
        self.player_mgr.toggle_play_pause(
            Arc::clone(&self.shared) as Arc<dyn PlayerSink>,
            node_id,
            file_path,
            loop_playback,
        )
    }

    pub fn player_pause(&self, node_id: u64) {
        self.player_mgr
            .pause(self.shared.as_ref() as &dyn PlayerSink, node_id);
    }

    pub fn player_stop(&self, node_id: u64) {
        self.player_mgr
            .stop(self.shared.as_ref() as &dyn PlayerSink, node_id);
    }

    pub fn player_set_loop(&self, node_id: u64, loop_playback: bool) {
        self.player_mgr.set_loop(node_id, loop_playback);
    }

    pub fn player_stop_all(&self) {
        self.player_mgr
            .stop_all(self.shared.as_ref() as &dyn PlayerSink);
    }

    #[must_use]
    pub fn player_status(&self, node_id: u64) -> PlayerNodeStatus {
        self.player_mgr.status(node_id)
    }

    #[must_use]
    pub fn is_player_playing(&self, node_id: u64) -> bool {
        self.player_mgr.is_playing(node_id)
    }

    #[must_use]
    pub fn all_player_statuses(&self) -> HashMap<u64, PlayerNodeStatus> {
        self.player_mgr.all_statuses()
    }
}

impl Drop for PhonoodleEngine {
    fn drop(&mut self) {
        self.player_stop_all();
        self.stop();
        if let Ok(mut guard) = self.shared.resources.lock() {
            for res in guard.values_mut() {
                #[cfg(target_os = "windows")]
                if let Some(ep) = res.endpoint.take() {
                    ep.stop();
                }
                if let Some(rec) = res.recorder.take() {
                    rec.stop();
                }
            }
            guard.clear();
        }
        if let Ok(mut retired) = self.shared.retired_snapshots.lock() {
            retired.clear();
        }
        #[cfg(target_os = "windows")]
        close_win32_events(self.shared.master_tick_event, self.shared.stop_event);
    }
}

fn rt_loop(shared: Arc<SharedEngineState>) {
    #[cfg(target_os = "windows")]
    let _rt_guards = RtThreadGuards::enter();
    #[cfg(target_os = "windows")]
    let waitable_timer = HighResWaitableTimer::create();

    let sr = u64::from(shared.sample_rate);
    let bf = shared.block_frames as u64;
    let base_ns = (bf * 1_000_000_000u64) / sr;
    let rem_ns = (bf * 1_000_000_000u64) % sr;
    let block_us = (bf as f64 * 1e6) / shared.sample_rate as f64;
    let max_catchup = Duration::from_nanos(base_ns * 4);
    let mut err_ns = 0u64;
    let mut local_snap: Option<CompiledGraphSnapshot> = None;
    let mut last_seq = 0u64;
    let mut next_tick = Instant::now();

    while shared.running.load(Ordering::Acquire) {
        let seq = shared.snapshot_seq.load(Ordering::Acquire);
        if seq != last_seq
            && let Ok(mut pend) = shared.pending_snapshot.try_lock()
            && let Some(new_snap) = pend.take()
        {
            if let Some(old_snap) = local_snap.replace(new_snap)
                && let Ok(mut retired) = shared.retired_snapshots.try_lock()
            {
                retired.push(old_snap);
            }
            last_seq = seq;
        }

        #[cfg(target_os = "windows")]
        let slaved = local_snap
            .as_ref()
            .is_some_and(|s| s.master_endpoint.is_some())
            && shared.master_tick_event != 0;
        #[cfg(not(target_os = "windows"))]
        let slaved = false;

        if slaved {
            #[cfg(target_os = "windows")]
            {
                let period_us = local_snap.as_ref().map_or(10_000, |s| {
                    s.master_endpoint
                        .as_ref()
                        .map_or(s.master_period_us, |ep| ep.device_period_us())
                });
                let timeout_ms = (((period_us as f64) * 3.5) / 1000.0).clamp(100.0, 250.0) as u32;
                let timed_out = wait_master_or_stop(shared.stop_event, shared.master_tick_event, timeout_ms);
                if !shared.running.load(Ordering::Acquire) {
                    break;
                }
                if let Some(snap) = local_snap.as_mut() {
                    let target_fill = snap
                        .master_endpoint
                        .as_ref()
                        .map_or(snap.block_frames * 2, |ep| ep.render_target_frames());
                    if timed_out {
                        let ring_full = snap.master_endpoint.as_ref().is_some_and(|ep| {
                            ep.is_connected()
                                && ep.ring().available_read() >= target_fill + snap.block_frames
                        });
                        if !ring_full {
                            run_timed_block(snap, block_us, &shared);
                        }
                    } else {
                        const MAX_BLOCKS_PER_TICK: usize = 8;
                        let mut blocks = 0usize;
                        while blocks < MAX_BLOCKS_PER_TICK && shared.running.load(Ordering::Acquire) {
                            let need_more = snap.master_endpoint.as_ref().is_some_and(|ep| {
                                !ep.is_connected() && blocks == 0
                                    || (ep.is_connected() && ep.ring().available_read() < target_fill)
                            });
                            if !need_more {
                                break;
                            }
                            run_timed_block(snap, block_us, &shared);
                            blocks += 1;
                        }
                    }
                }
            }
            next_tick = Instant::now();
            err_ns = 0;
        } else {
            let mut step_ns = base_ns;
            err_ns += rem_ns;
            if err_ns >= sr {
                step_ns += 1;
                err_ns -= sr;
            }
            next_tick += Duration::from_nanos(step_ns);
            let now = Instant::now();
            if now < next_tick {
                let wait = next_tick - now;
                #[cfg(target_os = "windows")]
                {
                    if let Some(t) = waitable_timer.as_ref() {
                        if t.wait_or_stop(shared.stop_event, wait) {
                            break;
                        }
                    } else {
                        thread::sleep(wait);
                    }
                }
                #[cfg(not(target_os = "windows"))]
                thread::sleep(wait);
            } else if now.saturating_duration_since(next_tick) > max_catchup {
                next_tick = now;
                err_ns = 0;
            }
            if !shared.running.load(Ordering::Acquire) {
                break;
            }
            if let Some(snap) = local_snap.as_mut() {
                run_timed_block(snap, block_us, &shared);
            } else {
                shared.processed_blocks.fetch_add(1, Ordering::Relaxed);
            }
        }
    }
}

fn run_timed_block(
    snap: &mut CompiledGraphSnapshot,
    block_us: f64,
    shared: &SharedEngineState,
) {
    let t0 = Instant::now();
    shared.rt_in_flight.store(true, Ordering::Release);
    snap.process_single_block();
    shared.rt_in_flight.store(false, Ordering::Release);
    let elapsed_us = t0.elapsed().as_secs_f64() * 1e6;
    let load = ((elapsed_us / block_us) * 100.0).clamp(0.0, 100.0) as f32;
    shared.cpu_load_bits.store(load.to_bits(), Ordering::Relaxed);
    shared.processed_blocks.fetch_add(1, Ordering::Relaxed);
}

#[cfg(target_os = "windows")]
#[allow(unsafe_code)]
struct RtThreadGuards(Option<windows::Win32::Foundation::HANDLE>);

#[cfg(target_os = "windows")]
#[allow(unsafe_code)]
impl RtThreadGuards {
    fn enter() -> Self {
        use windows::Win32::Media::timeBeginPeriod;
        use windows::Win32::System::Threading::AvSetMmThreadCharacteristicsW;
        use windows::core::w;
        unsafe {
            timeBeginPeriod(1);
        }
        let mut task_idx = 0u32;
        let handle = unsafe { AvSetMmThreadCharacteristicsW(w!("Pro Audio"), &mut task_idx).ok() };
        Self(handle)
    }
}

#[cfg(target_os = "windows")]
#[allow(unsafe_code)]
impl Drop for RtThreadGuards {
    fn drop(&mut self) {
        use windows::Win32::Media::timeEndPeriod;
        use windows::Win32::System::Threading::AvRevertMmThreadCharacteristics;
        if let Some(h) = self.0 {
            unsafe {
                let _ = AvRevertMmThreadCharacteristics(h);
            }
        }
        unsafe {
            timeEndPeriod(1);
        }
    }
}

#[cfg(target_os = "windows")]
#[allow(unsafe_code)]
struct HighResWaitableTimer(windows::Win32::Foundation::HANDLE);

#[cfg(target_os = "windows")]
#[allow(unsafe_code)]
impl HighResWaitableTimer {
    fn create() -> Option<Self> {
        use windows::Win32::System::Threading::{
            CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, CreateWaitableTimerExW, CreateWaitableTimerW,
            TIMER_ALL_ACCESS,
        };
        let h = unsafe {
            CreateWaitableTimerExW(
                None,
                None,
                CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
                TIMER_ALL_ACCESS.0,
            )
        }
        .or_else(|_| unsafe { CreateWaitableTimerW(None, false, None) })
        .ok()?;
        Some(Self(h))
    }

    fn wait_or_stop(&self, stop_ev: isize, wait: Duration) -> bool {
        use windows::Win32::Foundation::{HANDLE, WAIT_OBJECT_0};
        use windows::Win32::System::Threading::{SetWaitableTimer, WaitForMultipleObjects};
        let wait_100ns = -((wait.as_nanos() / 100).max(1) as i64);
        if unsafe { SetWaitableTimer(self.0, &wait_100ns, 0, None, None, false) }.is_err() {
            thread::sleep(wait);
            return false;
        }
        let timeout_ms = wait.as_millis() as u32 + 100;
        let waits = [HANDLE(stop_ev as *mut std::ffi::c_void), self.0];
        let w = unsafe { WaitForMultipleObjects(&waits, false, timeout_ms) };
        w == WAIT_OBJECT_0
    }
}

#[cfg(target_os = "windows")]
#[allow(unsafe_code)]
impl Drop for HighResWaitableTimer {
    fn drop(&mut self) {
        use windows::Win32::Foundation::CloseHandle;
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

#[cfg(target_os = "windows")]
#[allow(unsafe_code)]
fn create_win32_events() -> (isize, isize) {
    use windows::Win32::System::Threading::CreateEventW;
    let m = unsafe { CreateEventW(None, false, false, None) }
        .map(|h| h.0 as isize)
        .unwrap_or(0);
    let s = unsafe { CreateEventW(None, true, false, None) }
        .map(|h| h.0 as isize)
        .unwrap_or(0);
    (m, s)
}

#[cfg(target_os = "windows")]
#[allow(unsafe_code)]
fn reset_win32_event(h: isize) {
    if h != 0 {
        use windows::Win32::Foundation::HANDLE;
        use windows::Win32::System::Threading::ResetEvent;
        unsafe {
            let _ = ResetEvent(HANDLE(h as *mut std::ffi::c_void));
        }
    }
}

#[cfg(target_os = "windows")]
#[allow(unsafe_code)]
fn set_win32_event(h: isize) {
    if h != 0 {
        use windows::Win32::Foundation::HANDLE;
        use windows::Win32::System::Threading::SetEvent;
        unsafe {
            let _ = SetEvent(HANDLE(h as *mut std::ffi::c_void));
        }
    }
}

#[cfg(target_os = "windows")]
#[allow(unsafe_code)]
fn close_win32_events(a: isize, b: isize) {
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    for h in [a, b] {
        if h != 0 {
            unsafe {
                let _ = CloseHandle(HANDLE(h as *mut std::ffi::c_void));
            }
        }
    }
}

#[cfg(target_os = "windows")]
#[allow(unsafe_code)]
fn wait_master_or_stop(stop_ev: isize, master_ev: isize, timeout_ms: u32) -> bool {
    use windows::Win32::Foundation::{HANDLE, WAIT_TIMEOUT};
    use windows::Win32::System::Threading::WaitForMultipleObjects;
    let waits = [
        HANDLE(stop_ev as *mut std::ffi::c_void),
        HANDLE(master_ev as *mut std::ffi::c_void),
    ];
    let w = unsafe { WaitForMultipleObjects(&waits, false, timeout_ms) };
    w == WAIT_TIMEOUT
}
