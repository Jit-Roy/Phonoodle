#![allow(unsafe_code)]
#![allow(clippy::cognitive_complexity)]

use std::collections::HashMap;
use std::ffi::c_void;
use std::mem::size_of;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};

use crate::engine::dsp::{DriftController, StereoConverterResampler, StereoRingBuffer};
use crate::core::{DataFlow, DeviceInfo, DeviceRoleHint, ProcessInfo};
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Foundation::{
    BOOL, CloseHandle, HANDLE, HWND, LPARAM, MAX_PATH, S_OK, WAIT_OBJECT_0,
};
use windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation;
use windows::Win32::Media::Audio::{
    AUDCLNT_E_DEVICE_INVALIDATED, AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_EVENTCALLBACK,
    AUDCLNT_STREAMFLAGS_LOOPBACK, AUDIOCLIENT_ACTIVATION_PARAMS,
    AUDIOCLIENT_ACTIVATION_PARAMS_0, AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
    AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS, ActivateAudioInterfaceAsync, DEVICE_STATE,
    DEVICE_STATE_ACTIVE, EDataFlow, ERole, IActivateAudioInterfaceAsyncOperation,
    IActivateAudioInterfaceCompletionHandler, IActivateAudioInterfaceCompletionHandler_Impl,
    IAudioCaptureClient, IAudioClient, IAudioRenderClient, IAudioSessionControl2,
    IAudioSessionManager2, IMMDevice, IMMDeviceEnumerator, IMMNotificationClient,
    IMMNotificationClient_Impl, MMDeviceEnumerator, PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE,
    VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK, WAVEFORMATEX, WAVEFORMATEXTENSIBLE,
    eCapture, eConsole, eRender,
};
use windows::Win32::Media::Multimedia::KSDATAFORMAT_SUBTYPE_IEEE_FLOAT;
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
    CoUninitialize, STGM_READ,
};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Threading::{
    AvRevertMmThreadCharacteristics, AvSetMmThreadCharacteristicsW, CreateEventW, INFINITE,
    OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW, ResetEvent,
    SetEvent, WaitForMultipleObjects, WaitForSingleObject,
};
use windows::Win32::UI::Shell::PropertiesSystem::PROPERTYKEY;
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible,
};
use windows::core::{HSTRING, Interface, PCWSTR, PROPVARIANT, PWSTR, implement, w};

use crate::engine::types::{LogLevel, LogQueue};

const WAVE_FORMAT_IEEE_FLOAT_TAG: u16 = 3;
const WAVE_FORMAT_EXTENSIBLE_TAG: u16 = 0xFFFE;
const SPEAKER_FRONT_LEFT: u32 = 0x1;
const SPEAKER_FRONT_RIGHT: u32 = 0x2;
const VT_BLOB_TAG: u16 = 65;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EndpointMode {
    InputCapture,
    SystemLoopback,
    ProcessLoopback,
    OutputRender,
}

#[implement(IMMNotificationClient)]
struct DeviceNotificationClient {
    seq: Arc<AtomicU64>,
}

impl IMMNotificationClient_Impl for DeviceNotificationClient_Impl {
    fn OnDeviceStateChanged(&self, _id: &PCWSTR, _state: DEVICE_STATE) -> windows::core::Result<()> {
        self.seq.fetch_add(1, Ordering::Relaxed);
        Ok(())
    }

    fn OnDeviceAdded(&self, _id: &PCWSTR) -> windows::core::Result<()> {
        self.seq.fetch_add(1, Ordering::Relaxed);
        Ok(())
    }

    fn OnDeviceRemoved(&self, _id: &PCWSTR) -> windows::core::Result<()> {
        self.seq.fetch_add(1, Ordering::Relaxed);
        Ok(())
    }

    fn OnDefaultDeviceChanged(
        &self,
        _flow: EDataFlow,
        _role: ERole,
        _default_id: &PCWSTR,
    ) -> windows::core::Result<()> {
        self.seq.fetch_add(1, Ordering::Relaxed);
        Ok(())
    }

    fn OnPropertyValueChanged(&self, _id: &PCWSTR, _key: &PROPERTYKEY) -> windows::core::Result<()> {
        self.seq.fetch_add(1, Ordering::Relaxed);
        Ok(())
    }
}

#[implement(IActivateAudioInterfaceCompletionHandler)]
struct ProcessLoopbackHandler {
    event: isize,
}

impl IActivateAudioInterfaceCompletionHandler_Impl for ProcessLoopbackHandler_Impl {
    fn ActivateCompleted(
        &self,
        _operation: Option<&IActivateAudioInterfaceAsyncOperation>,
    ) -> windows::core::Result<()> {
        unsafe {
            let _ = SetEvent(HANDLE(self.event as *mut c_void));
        }
        Ok(())
    }
}

pub struct DeviceManager {
    change_seq: Arc<AtomicU64>,
    virtual_count: AtomicU32,
    logs: Arc<LogQueue>,
    watcher_stop: Arc<AtomicBool>,
    watcher_thread: Mutex<Option<JoinHandle<()>>>,
}

impl DeviceManager {
    #[must_use]
    pub fn new(logs: Arc<LogQueue>) -> Self {
        let mgr = Self {
            change_seq: Arc::new(AtomicU64::new(1)),
            virtual_count: AtomicU32::new(0),
            logs,
            watcher_stop: Arc::new(AtomicBool::new(false)),
            watcher_thread: Mutex::new(None),
        };
        mgr.start_watcher();
        mgr
    }

    fn start_watcher(&self) {
        let seq = Arc::clone(&self.change_seq);
        let stop = Arc::clone(&self.watcher_stop);
        let handle = thread::spawn(move || unsafe {
            let co_hr = CoInitializeEx(None, COINIT_MULTITHREADED);
            let enumerator: Result<IMMDeviceEnumerator, _> =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL);
            if let Ok(en) = enumerator {
                let client: IMMNotificationClient = DeviceNotificationClient { seq }.into();
                let reg = en.RegisterEndpointNotificationCallback(&client);
                while !stop.load(Ordering::Acquire) {
                    thread::sleep(std::time::Duration::from_millis(200));
                }
                if reg.is_ok() {
                    let _ = en.UnregisterEndpointNotificationCallback(&client);
                }
            }
            if co_hr.is_ok() {
                CoUninitialize();
            }
        });
        if let Ok(mut guard) = self.watcher_thread.lock() {
            *guard = Some(handle);
        }
    }

    #[must_use]
    pub fn change_sequence(&self) -> u64 {
        self.change_seq.load(Ordering::Relaxed)
    }

    #[must_use]
    pub fn virtual_endpoint_count(&self) -> u32 {
        self.virtual_count.load(Ordering::Relaxed)
    }

    pub fn enumerate_devices(&self) -> Vec<DeviceInfo> {
        let mut out = Vec::new();
        let mut virt_cnt = 0u32;
        unsafe {
            let co_hr = CoInitializeEx(None, COINIT_MULTITHREADED);
            if let Ok(enumerator) =
                CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL)
            {
                let def_render = default_id_for_flow(&enumerator, eRender);
                let def_capture = default_id_for_flow(&enumerator, eCapture);
                collect_flow_devices(
                    &enumerator,
                    eRender,
                    DataFlow::Render,
                    def_render.as_deref(),
                    &mut out,
                    &mut virt_cnt,
                );
                collect_flow_devices(
                    &enumerator,
                    eCapture,
                    DataFlow::Capture,
                    def_capture.as_deref(),
                    &mut out,
                    &mut virt_cnt,
                );
            } else {
                self.logs.push(LogLevel::Warn, 0, "MMDeviceEnumerator unavailable");
            }
            if co_hr.is_ok() {
                CoUninitialize();
            }
        }
        self.virtual_count.store(virt_cnt, Ordering::Relaxed);
        out
    }

    pub fn enumerate_processes(&self) -> Vec<ProcessInfo> {
        let mut session_peaks: HashMap<u32, f32> = HashMap::new();
        unsafe {
            let co_hr = CoInitializeEx(None, COINIT_MULTITHREADED);
            if let Ok(enumerator) =
                CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL)
                && let Ok(col) = enumerator.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)
                && let Ok(count) = col.GetCount()
            {
                for idx in 0..count {
                    let Ok(dev) = col.Item(idx) else { continue };
                    let Ok(mgr) = dev.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else {
                        continue;
                    };
                    let Ok(sess_enum) = mgr.GetSessionEnumerator() else { continue };
                    let Ok(scount) = sess_enum.GetCount() else { continue };
                    for si in 0..scount {
                        let Ok(ctrl) = sess_enum.GetSession(si) else { continue };
                        let Ok(ctrl2) = ctrl.cast::<IAudioSessionControl2>() else { continue };
                        let Ok(pid) = ctrl2.GetProcessId() else { continue };
                        if pid == 0 {
                            continue;
                        }
                        let peak = ctrl
                            .cast::<IAudioMeterInformation>()
                            .ok()
                            .and_then(|m| m.GetPeakValue().ok())
                            .unwrap_or(0.0);
                        let entry = session_peaks.entry(pid).or_insert(0.0);
                        if peak > *entry {
                            *entry = peak;
                        }
                    }
                }
            }
            if co_hr.is_ok() {
                CoUninitialize();
            }
        }

        let window_titles = collect_visible_window_titles();
        let mut procs = Vec::new();
        unsafe {
            let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
                return procs;
            };
            let mut pe = PROCESSENTRY32W {
                dwSize: size_of::<PROCESSENTRY32W>() as u32,
                ..Default::default()
            };
            if Process32FirstW(snap, &mut pe).is_ok() {
                loop {
                    if pe.th32ProcessID > 0 {
                        let exe_name = utf16_z_to_string(&pe.szExeFile);
                        let exe_path = query_process_path(pe.th32ProcessID).unwrap_or_default();
                        let peak = session_peaks.get(&pe.th32ProcessID).copied();
                        let window_title = window_titles
                            .get(&pe.th32ProcessID)
                            .cloned()
                            .unwrap_or_default();
                        procs.push(ProcessInfo {
                            pid: pe.th32ProcessID,
                            parent_pid: pe.th32ParentProcessID,
                            exe_name,
                            exe_path,
                            window_title,
                            has_audio_session: peak.is_some(),
                            session_peak: peak.unwrap_or(0.0),
                        });
                    }
                    if Process32NextW(snap, &mut pe).is_err() {
                        break;
                    }
                }
            }
            let _ = CloseHandle(snap);
        }
        procs.sort_by(|a, b| {
            (!a.has_audio_session)
                .cmp(&!b.has_audio_session)
                .then_with(|| b.session_peak.total_cmp(&a.session_peak))
                .then_with(|| a.exe_name.to_ascii_lowercase().cmp(&b.exe_name.to_ascii_lowercase()))
                .then_with(|| a.pid.cmp(&b.pid))
        });
        procs
    }
}

unsafe extern "system" fn enum_window_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
    unsafe {
        if !IsWindowVisible(hwnd).as_bool() {
            return BOOL(1);
        }
        let len = GetWindowTextLengthW(hwnd);
        if len <= 0 {
            return BOOL(1);
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 {
            return BOOL(1);
        }
        let mut buf = vec![0u16; len as usize + 1];
        let copied = GetWindowTextW(hwnd, &mut buf);
        if copied > 0 {
            let title = String::from_utf16_lossy(&buf[..copied as usize]);
            let map = &mut *(lparam.0 as *mut HashMap<u32, String>);
            map.entry(pid).or_insert(title);
        }
        BOOL(1)
    }
}

fn collect_visible_window_titles() -> HashMap<u32, String> {
    let mut map: HashMap<u32, String> = HashMap::new();
    let ptr = (&mut map as *mut HashMap<u32, String>) as isize;
    unsafe {
        let _ = EnumWindows(Some(enum_window_cb), LPARAM(ptr));
    }
    map
}

impl Drop for DeviceManager {
    fn drop(&mut self) {
        self.watcher_stop.store(true, Ordering::Release);
        if let Ok(mut guard) = self.watcher_thread.lock()
            && let Some(h) = guard.take()
        {
            let _ = h.join();
        }
    }
}

unsafe fn default_id_for_flow(enumerator: &IMMDeviceEnumerator, flow: EDataFlow) -> Option<String> {
    let dev = unsafe { enumerator.GetDefaultAudioEndpoint(flow, eConsole).ok()? };
    let id = unsafe { dev.GetId().ok()? };
    let s = unsafe { id.to_string().ok() };
    unsafe { CoTaskMemFree(Some(id.as_ptr() as *const c_void)) };
    s
}

unsafe fn collect_flow_devices(
    enumerator: &IMMDeviceEnumerator,
    eflow: EDataFlow,
    flow: DataFlow,
    default_id: Option<&str>,
    out: &mut Vec<DeviceInfo>,
    virt_cnt: &mut u32,
) {
    let Ok(col) = (unsafe { enumerator.EnumAudioEndpoints(eflow, DEVICE_STATE_ACTIVE) }) else {
        return;
    };
    let Ok(count) = (unsafe { col.GetCount() }) else { return };
    for i in 0..count {
        let Ok(dev) = (unsafe { col.Item(i) }) else { continue };
        let Ok(raw_id) = (unsafe { dev.GetId() }) else { continue };
        let id = unsafe { raw_id.to_string().unwrap_or_default() };
        unsafe { CoTaskMemFree(Some(raw_id.as_ptr() as *const c_void)) };

        let name = unsafe { read_device_friendly_name(&dev) }
            .unwrap_or_else(|| "Unknown Audio Device".to_owned());
        let (sample_rate, channels) = unsafe { read_device_mix_format(&dev) };
        let is_virtual = is_virtual_name(&name);
        if is_virtual {
            *virt_cnt += 1;
        }
        let role_hint = classify_role_hint(&name, flow, is_virtual);
        let is_default = default_id.is_some_and(|d| d == id);
        out.push(DeviceInfo {
            id,
            name,
            flow,
            role_hint,
            state: DEVICE_STATE_ACTIVE.0,
            sample_rate,
            channels,
            is_default,
            is_virtual,
        });
    }
}

unsafe fn read_device_friendly_name(dev: &IMMDevice) -> Option<String> {
    let store = unsafe { dev.OpenPropertyStore(STGM_READ).ok()? };
    let prop = unsafe { store.GetValue(&PKEY_Device_FriendlyName).ok()? };
    let text = prop.to_string();
    if text.is_empty() { None } else { Some(text) }
}

unsafe fn read_device_mix_format(dev: &IMMDevice) -> (u32, u16) {
    let Ok(client) = (unsafe { dev.Activate::<IAudioClient>(CLSCTX_ALL, None) }) else {
        return (48_000, 2);
    };
    let Ok(wfx_ptr) = (unsafe { client.GetMixFormat() }) else {
        return (48_000, 2);
    };
    if wfx_ptr.is_null() {
        return (48_000, 2);
    }
    let wfx = unsafe { &*wfx_ptr };
    let sr = wfx.nSamplesPerSec;
    let ch = wfx.nChannels;
    unsafe { CoTaskMemFree(Some(wfx_ptr as *const c_void)) };
    (sr, ch)
}

fn is_virtual_name(name: &str) -> bool {
    let low = name.to_ascii_lowercase();
    low.contains("virtual")
        || low.contains("cable")
        || low.contains("voicemeeter")
        || low.contains("wave link")
        || low.contains("steam streaming")
        || low.contains("phonoodle")
}

fn classify_role_hint(name: &str, flow: DataFlow, is_virtual: bool) -> DeviceRoleHint {
    if is_virtual {
        return DeviceRoleHint::Virtual;
    }
    let low = name.to_ascii_lowercase();
    match flow {
        DataFlow::Render => {
            if low.contains("headphone") || low.contains("headset") || low.contains("ear") {
                DeviceRoleHint::Headphones
            } else {
                DeviceRoleHint::Speakers
            }
        }
        DataFlow::Capture => {
            if low.contains("line") {
                DeviceRoleHint::LineIn
            } else {
                DeviceRoleHint::Microphone
            }
        }
    }
}

fn utf16_z_to_string(slice: &[u16]) -> String {
    let end = slice.iter().position(|&c| c == 0).unwrap_or(slice.len());
    String::from_utf16_lossy(&slice[..end])
}

unsafe fn query_process_path(pid: u32) -> Option<String> {
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()? };
    let mut buf = [0u16; MAX_PATH as usize];
    let mut len = buf.len() as u32;
    let ok = unsafe {
        QueryFullProcessImageNameW(
            handle,
            windows::Win32::System::Threading::PROCESS_NAME_FORMAT(0),
            PWSTR(buf.as_mut_ptr()),
            &mut len,
        )
        .is_ok()
    };
    unsafe {
        let _ = CloseHandle(handle);
    }
    if ok {
        Some(String::from_utf16_lossy(&buf[..len as usize]))
    } else {
        None
    }
}

pub struct WasapiEndpointWorker {
    node_id: u64,
    mode: EndpointMode,
    device_id: String,
    target_pid: u32,
    engine_sample_rate: u32,
    logs: Arc<LogQueue>,
    ring: Arc<StereoRingBuffer>,
    running: Arc<AtomicBool>,
    connected: Arc<AtomicBool>,
    device_period_us: Arc<AtomicU32>,
    render_target_frames: Arc<AtomicU32>,
    master_tick_event: Arc<AtomicIsize>,
    stop_event: isize,
    rt_capture_primed: AtomicBool,
    rt_capture_fade_in: AtomicBool,
    thread: Mutex<Option<JoinHandle<()>>>,
}

impl WasapiEndpointWorker {
    #[must_use]
    pub fn new(
        node_id: u64,
        mode: EndpointMode,
        device_id: String,
        target_pid: u32,
        engine_sample_rate: u32,
        logs: Arc<LogQueue>,
    ) -> Self {
        let stop_ev = unsafe { CreateEventW(None, true, false, None) }
            .map(|h| h.0 as isize)
            .unwrap_or(0);
        Self {
            node_id,
            mode,
            device_id,
            target_pid,
            engine_sample_rate: engine_sample_rate.max(8_000),
            logs,
            ring: Arc::new(StereoRingBuffer::new(32_768)),
            running: Arc::new(AtomicBool::new(false)),
            connected: Arc::new(AtomicBool::new(false)),
            device_period_us: Arc::new(AtomicU32::new(10_000)),
            render_target_frames: Arc::new(AtomicU32::new((engine_sample_rate / 25).max(960))),
            master_tick_event: Arc::new(AtomicIsize::new(0)),
            stop_event: stop_ev,
            rt_capture_primed: AtomicBool::new(false),
            rt_capture_fade_in: AtomicBool::new(false),
            thread: Mutex::new(None),
        }
    }

    pub fn start(&self) {
        if self.running.swap(true, Ordering::AcqRel) {
            return;
        }
        if self.stop_event != 0 {
            unsafe {
                let _ = ResetEvent(HANDLE(self.stop_event as *mut c_void));
            }
        }
        self.ring.reset();
        self.rt_capture_primed.store(false, Ordering::Release);
        self.rt_capture_fade_in.store(false, Ordering::Release);

        let node_id = self.node_id;
        let mode = self.mode;
        let device_id = self.device_id.clone();
        let target_pid = self.target_pid;
        let sr = self.engine_sample_rate;
        let logs = Arc::clone(&self.logs);
        let ring = Arc::clone(&self.ring);
        let running = Arc::clone(&self.running);
        let connected = Arc::clone(&self.connected);
        let period = Arc::clone(&self.device_period_us);
        let target_frames = Arc::clone(&self.render_target_frames);
        let master_ev = Arc::clone(&self.master_tick_event);
        let stop_ev = self.stop_event;

        let handle = thread::spawn(move || unsafe {
            let co_hr = CoInitializeEx(None, COINIT_MULTITHREADED);
            let mut task_idx = 0u32;
            let avrt = AvSetMmThreadCharacteristicsW(w!("Pro Audio"), &mut task_idx).ok();

            while running.load(Ordering::Acquire) {
                let retryable = if mode == EndpointMode::OutputRender {
                    run_render_session(
                        node_id,
                        &device_id,
                        sr,
                        &logs,
                        &ring,
                        &running,
                        &connected,
                        &period,
                        &target_frames,
                        &master_ev,
                        stop_ev,
                    )
                } else {
                    run_capture_session(
                        node_id,
                        mode,
                        &device_id,
                        target_pid,
                        sr,
                        &logs,
                        &ring,
                        &running,
                        &connected,
                        &period,
                        stop_ev,
                    )
                };
                connected.store(false, Ordering::Release);
                if !running.load(Ordering::Acquire) || !retryable {
                    break;
                }
                if stop_ev != 0 {
                    WaitForSingleObject(HANDLE(stop_ev as *mut c_void), 1000);
                } else {
                    thread::sleep(std::time::Duration::from_millis(1000));
                }
            }

            if let Some(h) = avrt {
                let _ = AvRevertMmThreadCharacteristics(h);
            }
            if co_hr.is_ok() {
                CoUninitialize();
            }
        });
        if let Ok(mut guard) = self.thread.lock() {
            *guard = Some(handle);
        }
    }

    pub fn stop(&self) {
        if !self.running.swap(false, Ordering::AcqRel) {
            return;
        }
        if self.stop_event != 0 {
            unsafe {
                let _ = SetEvent(HANDLE(self.stop_event as *mut c_void));
            }
        }
        if let Ok(mut guard) = self.thread.lock()
            && let Some(handle) = guard.take()
        {
            let _ = handle.join();
        }
        self.connected.store(false, Ordering::Release);
    }

    #[must_use]
    pub fn ring(&self) -> &StereoRingBuffer {
        &self.ring
    }

    #[must_use]
    pub fn is_connected(&self) -> bool {
        self.connected.load(Ordering::Acquire)
    }

    #[must_use]
    pub fn device_period_us(&self) -> u32 {
        self.device_period_us.load(Ordering::Acquire)
    }

    #[must_use]
    pub fn render_target_frames(&self) -> usize {
        self.render_target_frames.load(Ordering::Relaxed) as usize
    }

    #[must_use]
    pub fn xruns(&self) -> u32 {
        self.ring.xruns()
    }

    pub fn set_master_clock(&self, event_handle: isize) {
        self.master_tick_event.store(event_handle, Ordering::Release);
    }

    pub fn read_capture_block(&self, out_stereo: &mut [f32]) -> usize {
        let frames = out_stereo.len() / 2;
        if frames == 0 {
            return 0;
        }
        let prebuffer = (frames * 2).max(((self.engine_sample_rate as usize) * 25) / 1000);
        let max_backlog = (prebuffer * 6).max(((self.engine_sample_rate as usize) * 160) / 1000);

        let mut avail = self.ring.available_read();
        if !self.rt_capture_primed.load(Ordering::Relaxed) {
            if avail < prebuffer {
                out_stereo.fill(0.0);
                return 0;
            }
            if avail > max_backlog {
                self.ring.skip(avail - prebuffer);
            }
            self.rt_capture_primed.store(true, Ordering::Relaxed);
            self.rt_capture_fade_in.store(true, Ordering::Relaxed);
            avail = self.ring.available_read();
        }
        if avail > max_backlog {
            self.ring.skip(avail - prebuffer);
            self.rt_capture_fade_in.store(true, Ordering::Relaxed);
            avail = self.ring.available_read();
        }
        if avail < frames {
            self.ring.record_underrun();
            self.rt_capture_primed.store(false, Ordering::Relaxed);
            self.rt_capture_fade_in.store(true, Ordering::Relaxed);
            if avail > 0 {
                self.ring.read(&mut out_stereo[..avail * 2]);
                let fade = avail.min(32);
                for i in 0..fade {
                    let g = (fade - 1 - i) as f32 / fade as f32;
                    let idx = (avail - fade + i) * 2;
                    out_stereo[idx] *= g;
                    out_stereo[idx + 1] *= g;
                }
                out_stereo[avail * 2..frames * 2].fill(0.0);
                return avail;
            }
            out_stereo.fill(0.0);
            return 0;
        }

        self.ring.read(&mut out_stereo[..frames * 2]);
        if self.rt_capture_fade_in.swap(false, Ordering::Relaxed) {
            let fade = frames.min(64);
            for i in 0..fade {
                let g = (i + 1) as f32 / fade as f32;
                out_stereo[i * 2] *= g;
                out_stereo[i * 2 + 1] *= g;
            }
        }
        frames
    }
}

impl Drop for WasapiEndpointWorker {
    fn drop(&mut self) {
        self.stop();
        if self.stop_event != 0 {
            unsafe {
                let _ = CloseHandle(HANDLE(self.stop_event as *mut c_void));
            }
        }
    }
}

fn make_float32_stereo_format(sample_rate: u32) -> WAVEFORMATEXTENSIBLE {
    WAVEFORMATEXTENSIBLE {
        Format: WAVEFORMATEX {
            wFormatTag: WAVE_FORMAT_EXTENSIBLE_TAG,
            nChannels: 2,
            nSamplesPerSec: sample_rate,
            nAvgBytesPerSec: sample_rate * 8,
            nBlockAlign: 8,
            wBitsPerSample: 32,
            cbSize: (size_of::<WAVEFORMATEXTENSIBLE>() - size_of::<WAVEFORMATEX>()) as u16,
        },
        Samples: windows::Win32::Media::Audio::WAVEFORMATEXTENSIBLE_0 {
            wValidBitsPerSample: 32,
        },
        dwChannelMask: SPEAKER_FRONT_LEFT | SPEAKER_FRONT_RIGHT,
        SubFormat: KSDATAFORMAT_SUBTYPE_IEEE_FLOAT,
    }
}

unsafe fn inspect_wave_format(wfx: &WAVEFORMATEX) -> (u16, bool) {
    let bits = wfx.wBitsPerSample;
    let mut is_float = wfx.wFormatTag == WAVE_FORMAT_IEEE_FLOAT_TAG;
    if wfx.wFormatTag == WAVE_FORMAT_EXTENSIBLE_TAG && wfx.cbSize >= 22 {
        let ext_ptr = wfx as *const WAVEFORMATEX as *const WAVEFORMATEXTENSIBLE;
        let sub_format = unsafe { std::ptr::addr_of!((*ext_ptr).SubFormat).read_unaligned() };
        is_float = sub_format == KSDATAFORMAT_SUBTYPE_IEEE_FLOAT;
    }
    (bits, is_float)
}

unsafe fn convert_packet_to_stereo_f32(
    data: *const u8,
    frames: usize,
    channels: usize,
    bits: u16,
    is_float: bool,
    out: &mut Vec<f32>,
) {
    out.clear();
    if data.is_null() || frames == 0 || channels == 0 {
        return;
    }
    out.reserve(frames * 2);
    if is_float && bits == 32 {
        let samples = unsafe { std::slice::from_raw_parts(data as *const f32, frames * channels) };
        for i in 0..frames {
            let l = samples[i * channels];
            let r = if channels > 1 { samples[i * channels + 1] } else { l };
            out.push(l);
            out.push(r);
        }
    } else if bits == 16 {
        let samples = unsafe { std::slice::from_raw_parts(data as *const i16, frames * channels) };
        for i in 0..frames {
            let l = f32::from(samples[i * channels]) / 32768.0;
            let r = if channels > 1 {
                f32::from(samples[i * channels + 1]) / 32768.0
            } else {
                l
            };
            out.push(l);
            out.push(r);
        }
    } else if bits == 32 && !is_float {
        let samples = unsafe { std::slice::from_raw_parts(data as *const i32, frames * channels) };
        for i in 0..frames {
            let l = samples[i * channels] as f32 / 2_147_483_648.0;
            let r = if channels > 1 {
                samples[i * channels + 1] as f32 / 2_147_483_648.0
            } else {
                l
            };
            out.push(l);
            out.push(r);
        }
    } else if bits == 24 && !is_float {
        let raw = unsafe { std::slice::from_raw_parts(data, frames * channels * 3) };
        let read24 = |p: &[u8]| -> f32 {
            let v = ((i32::from(p[0])) << 8)
                | ((i32::from(p[1])) << 16)
                | ((i32::from(p[2])) << 24);
            (v >> 8) as f32 / 8_388_608.0
        };
        for i in 0..frames {
            let base = i * channels * 3;
            let l = read24(&raw[base..base + 3]);
            let r = if channels > 1 {
                read24(&raw[base + 3..base + 6])
            } else {
                l
            };
            out.push(l);
            out.push(r);
        }
    } else {
        out.resize(frames * 2, 0.0);
    }
}

unsafe fn write_stereo_f32_to_render_buf(
    data: *mut u8,
    src_stereo: &[f32],
    frames: usize,
    channels: usize,
    bits: u16,
    is_float: bool,
) {
    if data.is_null() || frames == 0 || channels == 0 {
        return;
    }
    if is_float && bits == 32 {
        let dst = unsafe { std::slice::from_raw_parts_mut(data as *mut f32, frames * channels) };
        for i in 0..frames {
            let l = src_stereo[i * 2].clamp(-1.0, 1.0);
            let r = src_stereo[i * 2 + 1].clamp(-1.0, 1.0);
            dst[i * channels] = if channels == 1 { 0.5 * (l + r) } else { l };
            if channels > 1 {
                dst[i * channels + 1] = r;
            }
            for c in 2..channels {
                dst[i * channels + c] = 0.0;
            }
        }
    } else if bits == 16 && !is_float {
        let dst = unsafe { std::slice::from_raw_parts_mut(data as *mut i16, frames * channels) };
        let f2i16 = |x: f32| -> i16 {
            (x.clamp(-1.0, 1.0) * 32767.0).round().clamp(-32768.0, 32767.0) as i16
        };
        for i in 0..frames {
            let l = src_stereo[i * 2];
            let r = src_stereo[i * 2 + 1];
            dst[i * channels] = if channels == 1 { f2i16(0.5 * (l + r)) } else { f2i16(l) };
            if channels > 1 {
                dst[i * channels + 1] = f2i16(r);
            }
            for c in 2..channels {
                dst[i * channels + c] = 0;
            }
        }
    } else if bits == 32 && !is_float {
        let dst = unsafe { std::slice::from_raw_parts_mut(data as *mut i32, frames * channels) };
        let f2i32 = |x: f32| -> i32 {
            (f64::from(x.clamp(-1.0, 1.0)) * 2_147_483_647.0)
                .round()
                .clamp(-2_147_483_648.0, 2_147_483_647.0) as i32
        };
        for i in 0..frames {
            let l = src_stereo[i * 2];
            let r = src_stereo[i * 2 + 1];
            dst[i * channels] = if channels == 1 { f2i32(0.5 * (l + r)) } else { f2i32(l) };
            if channels > 1 {
                dst[i * channels + 1] = f2i32(r);
            }
            for c in 2..channels {
                dst[i * channels + c] = 0;
            }
        }
    } else if bits == 24 && !is_float {
        let dst = unsafe { std::slice::from_raw_parts_mut(data, frames * channels * 3) };
        dst.fill(0);
        let write24 = |p: &mut [u8], x: f32| {
            let v = (x.clamp(-1.0, 1.0) * 8_388_607.0)
                .round()
                .clamp(-8_388_608.0, 8_388_607.0) as i32;
            p[0] = (v & 0xFF) as u8;
            p[1] = ((v >> 8) & 0xFF) as u8;
            p[2] = ((v >> 16) & 0xFF) as u8;
        };
        for i in 0..frames {
            let l = src_stereo[i * 2];
            let r = src_stereo[i * 2 + 1];
            let base = i * channels * 3;
            let first = if channels == 1 { 0.5 * (l + r) } else { l };
            write24(&mut dst[base..base + 3], first);
            if channels > 1 {
                write24(&mut dst[base + 3..base + 6], r);
            }
        }
    }
}

#[repr(C)]
struct RawPropVariantBlob {
    vt: u16,
    reserved1: u16,
    reserved2: u16,
    reserved3: u16,
    cb_size: u32,
    p_blob_data: *mut u8,
}

unsafe fn activate_process_loopback(
    target_pid: u32,
    stop_ev: isize,
    node_id: u64,
    logs: &LogQueue,
) -> Option<IAudioClient> {
    if target_pid == 0 {
        logs.push(LogLevel::Error, node_id, "Process capture requires a valid target PID");
        return None;
    }
    let done_ev = unsafe { CreateEventW(None, true, false, None).ok()? };
    let mut act_params = AUDIOCLIENT_ACTIVATION_PARAMS {
        ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
        Anonymous: AUDIOCLIENT_ACTIVATION_PARAMS_0 {
            ProcessLoopbackParams: AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS {
                TargetProcessId: target_pid,
                ProcessLoopbackMode: PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE,
            },
        },
    };
    let raw_pv = RawPropVariantBlob {
        vt: VT_BLOB_TAG,
        reserved1: 0,
        reserved2: 0,
        reserved3: 0,
        cb_size: size_of::<AUDIOCLIENT_ACTIVATION_PARAMS>() as u32,
        p_blob_data: (&mut act_params as *mut AUDIOCLIENT_ACTIVATION_PARAMS).cast(),
    };
    let pv_ptr = (&raw_pv as *const RawPropVariantBlob).cast::<PROPVARIANT>();
    let handler_impl = ProcessLoopbackHandler {
        event: done_ev.0 as isize,
    };
    let handler: IActivateAudioInterfaceCompletionHandler = handler_impl.into();
    let op = unsafe {
        ActivateAudioInterfaceAsync(
            VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK,
            &IAudioClient::IID,
            Some(pv_ptr),
            &handler,
        )
    };

    let Ok(op) = op else {
        let _ = unsafe { CloseHandle(done_ev) };
        logs.push(LogLevel::Error, node_id, "ActivateAudioInterfaceAsync failed");
        return None;
    };
    let waits = [HANDLE(stop_ev as *mut c_void), done_ev];
    let w = unsafe { WaitForMultipleObjects(&waits, false, 5000) };
    let _ = unsafe { CloseHandle(done_ev) };
    if w.0 != WAIT_OBJECT_0.0 + 1 {
        return None;
    }
    let mut act_hr = S_OK;
    let mut punk = None;
    if unsafe { op.GetActivateResult(&mut act_hr, &mut punk) }.is_ok()
        && act_hr.is_ok()
        && let Some(unk) = punk
    {
        return unk.cast::<IAudioClient>().ok();
    }
    None
}

#[allow(clippy::too_many_arguments)]
unsafe fn run_capture_session(
    node_id: u64,
    mode: EndpointMode,
    device_id: &str,
    target_pid: u32,
    engine_sr: u32,
    logs: &LogQueue,
    ring: &StereoRingBuffer,
    running: &AtomicBool,
    connected: &AtomicBool,
    period_us_out: &AtomicU32,
    stop_ev: isize,
) -> bool {
    let mut free_wfx = false;
    let proc_wfx = make_float32_stereo_format(engine_sr);
    let (client, wfx_ptr): (IAudioClient, *const WAVEFORMATEX) =
        if mode == EndpointMode::ProcessLoopback {
            if target_pid == 0 {
                logs.push(LogLevel::Error, node_id, "Process capture requires a valid target PID");
                return false;
            }
            let Some(cl) = (unsafe { activate_process_loopback(target_pid, stop_ev, node_id, logs) }) else {
                return true;
            };
            (cl, (&proc_wfx.Format as *const WAVEFORMATEX))
        } else {
            let Ok(en) = (unsafe {
                CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL)
            }) else {
                return true;
            };
            let dev_res = if !device_id.is_empty() {
                let wid = HSTRING::from(device_id);
                unsafe { en.GetDevice(&wid) }
            } else {
                let flow = if mode == EndpointMode::SystemLoopback { eRender } else { eCapture };
                unsafe { en.GetDefaultAudioEndpoint(flow, eConsole) }
            };
            let Ok(dev) = dev_res else {
                logs.push(LogLevel::Warn, node_id, "Capture device not found; retrying");
                return true;
            };
            let Ok(cl) = (unsafe { dev.Activate::<IAudioClient>(CLSCTX_ALL, None) }) else {
                return true;
            };
            let Ok(ptr) = (unsafe { cl.GetMixFormat() }) else { return true };
            free_wfx = true;
            (cl, ptr)
        };

    let stream_flags = if mode == EndpointMode::InputCapture {
        AUDCLNT_STREAMFLAGS_EVENTCALLBACK
    } else {
        AUDCLNT_STREAMFLAGS_LOOPBACK | AUDCLNT_STREAMFLAGS_EVENTCALLBACK
    };
    let init_res = unsafe {
        client.Initialize(AUDCLNT_SHAREMODE_SHARED, stream_flags, 5_000_000, 0, wfx_ptr, None)
    };
    let wfx = unsafe { &*wfx_ptr };
    let src_rate = wfx.nSamplesPerSec.max(8_000);
    let src_channels = wfx.nChannels as usize;
    let (bits, is_float) = unsafe { inspect_wave_format(wfx) };
    if free_wfx {
        unsafe { CoTaskMemFree(Some(wfx_ptr as *const c_void)) };
    }
    if init_res.is_err() {
        logs.push(LogLevel::Error, node_id, "Capture Initialize failed");
        return true;
    }

    let Ok(sample_ev) = (unsafe { CreateEventW(None, false, false, None) }) else {
        return true;
    };
    if unsafe { client.SetEventHandle(sample_ev) }.is_err() {
        let _ = unsafe { CloseHandle(sample_ev) };
        return true;
    }
    let Ok(capture) = (unsafe { client.GetService::<IAudioCaptureClient>() }) else {
        let _ = unsafe { CloseHandle(sample_ev) };
        return true;
    };
    let mut def_p = 0i64;
    let mut min_p = 0i64;
    let _ = unsafe { client.GetDevicePeriod(Some(&mut def_p), Some(&mut min_p)) };
    let period_us = if def_p > 0 { (def_p / 10) as u32 } else { 10_000 };
    period_us_out.store(period_us.max(5_000), Ordering::Release);

    if unsafe { client.Start() }.is_err() {
        let _ = unsafe { CloseHandle(sample_ev) };
        return true;
    }
    connected.store(true, Ordering::Release);

    // Tuned low-latency capture target: 10 ms target, 4 ms deadband (matches C++ wasapi_endpoint.cpp)
    let target_cap = ((engine_sr as usize) * 10) / 1000;
    let deadband_cap = ((engine_sr as usize) * 4) / 1000;
    let mut drift = DriftController::with_deadband(target_cap.max(240), deadband_cap.max(96), 2e-7, 0.0005);
    let mut resampler = StereoConverterResampler::new(src_rate, engine_sr);
    let mut stereo_in = Vec::with_capacity(4096);
    let mut stereo_out = Vec::with_capacity(4096);
    let mut retry = false;
    let waits = [HANDLE(stop_ev as *mut c_void), sample_ev];
    let wait_ms = if mode == EndpointMode::InputCapture { INFINITE } else { 10 };

    while running.load(Ordering::Acquire) {
        let w = unsafe { WaitForMultipleObjects(&waits, false, wait_ms) };
        if w == WAIT_OBJECT_0 {
            break;
        }
        loop {
            let Ok(pkt_len) = (unsafe { capture.GetNextPacketSize() }) else {
                retry = true;
                break;
            };
            if pkt_len == 0 {
                break;
            }
            let mut p_data = std::ptr::null_mut();
            let mut num_frames = 0u32;
            let mut flags = 0u32;
            let hr = unsafe { capture.GetBuffer(&mut p_data, &mut num_frames, &mut flags, None, None) };
            if hr == Err(AUDCLNT_E_DEVICE_INVALIDATED.into()) {
                logs.push(LogLevel::Warn, node_id, "Capture device invalidated; reconnecting");
                retry = true;
                break;
            }
            if hr.is_err() {
                break;
            }
            let n = num_frames as usize;
            if n > 0 {
                if (flags & 0x2) != 0 {
                    stereo_in.clear();
                    stereo_in.resize(n * 2, 0.0);
                } else {
                    unsafe {
                        convert_packet_to_stereo_f32(
                            p_data,
                            n,
                            src_channels,
                            bits,
                            is_float,
                            &mut stereo_in,
                        );
                    }
                }
                let fill = ring.available_read();
                let drift_corr = drift.update(fill);
                resampler.resample_stereo(&stereo_in, drift_corr, &mut stereo_out);
                if !stereo_out.is_empty() {
                    ring.write(&stereo_out);
                }
            }
            let _ = unsafe { capture.ReleaseBuffer(num_frames) };
        }
        if retry {
            break;
        }
    }

    let _ = unsafe { client.Stop() };
    let _ = unsafe { CloseHandle(sample_ev) };
    retry
}

#[allow(clippy::too_many_arguments)]
unsafe fn run_render_session(
    node_id: u64,
    device_id: &str,
    engine_sr: u32,
    logs: &LogQueue,
    ring: &StereoRingBuffer,
    running: &AtomicBool,
    connected: &AtomicBool,
    period_us_out: &AtomicU32,
    target_frames_out: &AtomicU32,
    master_tick_event: &AtomicIsize,
    stop_ev: isize,
) -> bool {
    let Ok(en) = (unsafe {
        CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL)
    }) else {
        return true;
    };
    let dev_res = if !device_id.is_empty() {
        let wid = HSTRING::from(device_id);
        unsafe { en.GetDevice(&wid) }
    } else {
        unsafe { en.GetDefaultAudioEndpoint(eRender, eConsole) }
    };
    let Ok(dev) = dev_res else {
        logs.push(LogLevel::Warn, node_id, "Render device unavailable; waiting");
        return true;
    };
    let Ok(client) = (unsafe { dev.Activate::<IAudioClient>(CLSCTX_ALL, None) }) else {
        return true;
    };
    let Ok(wfx_ptr) = (unsafe { client.GetMixFormat() }) else { return true };
    let wfx = unsafe { &*wfx_ptr };
    let dst_rate = wfx.nSamplesPerSec.max(8_000);
    let dst_channels = wfx.nChannels as usize;
    let (bits, is_float) = unsafe { inspect_wave_format(wfx) };

    let mut def_p = 0i64;
    let mut min_p = 0i64;
    let _ = unsafe { client.GetDevicePeriod(Some(&mut def_p), Some(&mut min_p)) };
    let init_res = unsafe {
        client.Initialize(
            AUDCLNT_SHAREMODE_SHARED,
            AUDCLNT_STREAMFLAGS_EVENTCALLBACK,
            300_000,
            0,
            wfx_ptr,
            None,
        )
    };
    unsafe { CoTaskMemFree(Some(wfx_ptr as *const c_void)) };
    if init_res.is_err() {
        logs.push(LogLevel::Error, node_id, "Render Initialize failed");
        return true;
    }

    let Ok(sample_ev) = (unsafe { CreateEventW(None, false, false, None) }) else {
        return true;
    };
    if unsafe { client.SetEventHandle(sample_ev) }.is_err() {
        let _ = unsafe { CloseHandle(sample_ev) };
        return true;
    }
    let Ok(render) = (unsafe { client.GetService::<IAudioRenderClient>() }) else {
        let _ = unsafe { CloseHandle(sample_ev) };
        return true;
    };
    let buf_frames = unsafe { client.GetBufferSize().unwrap_or(1920) } as usize;
    let period_us = if def_p > 0 { (def_p / 10) as u32 } else { 10_000 };
    period_us_out.store(period_us.max(5_000), Ordering::Release);
    let period_frames_engine = ((engine_sr as f64 * period_us as f64) / 1_000_000.0).round() as usize;
    let target_pre = (period_frames_engine * 2).max(((engine_sr as usize) * 30) / 1000);
    target_frames_out.store(target_pre as u32, Ordering::Relaxed);

    if let Ok(p_init) = unsafe { render.GetBuffer(buf_frames as u32) } {
        let bytes = buf_frames * dst_channels * (bits as usize / 8);
        unsafe { std::ptr::write_bytes(p_init, 0, bytes) };
        let _ = unsafe { render.ReleaseBuffer(buf_frames as u32, 0x2) };
    }
    if unsafe { client.Start() }.is_err() {
        let _ = unsafe { CloseHandle(sample_ev) };
        return true;
    }
    let m_start = master_tick_event.load(Ordering::Acquire);
    if m_start != 0 {
        unsafe {
            let _ = SetEvent(HANDLE(m_start as *mut c_void));
        }
    }
    connected.store(true, Ordering::Release);

    let mut tmp_in = Vec::with_capacity(4096);
    let mut tmp_out = Vec::with_capacity(4096);
    let deadband_ren = ((engine_sr as usize) * 5) / 1000;
    let mut drift = DriftController::with_deadband(target_pre, deadband_ren, 2e-7, 0.0005);
    let mut resampler = StereoConverterResampler::new(engine_sr, dst_rate);
    let mut primed = false;
    let mut fade_in = false;
    let mut retry = false;
    let waits = [HANDLE(stop_ev as *mut c_void), sample_ev];

    let signal_master_tick = || {
        let m_ev = master_tick_event.load(Ordering::Acquire);
        if m_ev != 0 {
            unsafe {
                let _ = SetEvent(HANDLE(m_ev as *mut c_void));
            }
        }
    };

    while running.load(Ordering::Acquire) {
        let w = unsafe { WaitForMultipleObjects(&waits, false, 100) };
        if w == WAIT_OBJECT_0 {
            break;
        }
        let Ok(padding) = (unsafe { client.GetCurrentPadding() }) else {
            retry = true;
            break;
        };
        let space = buf_frames.saturating_sub(padding as usize);
        if space == 0 {
            signal_master_tick();
            continue;
        }
        let max_backlog = target_pre * 4;
        let mut avail = ring.available_read();
        if !primed {
            resampler.reset();
            let min_needed = resampler.frames_needed_for_exact_out(space, 1.0);
            let start_threshold = target_pre.max(min_needed + 64);
            if avail < start_threshold {
                if let Ok(p_buf) = unsafe { render.GetBuffer(space as u32) } {
                    let bytes = space * dst_channels * (bits as usize / 8);
                    unsafe { std::ptr::write_bytes(p_buf, 0, bytes) };
                    let _ = unsafe { render.ReleaseBuffer(space as u32, 0x2) };
                }
                signal_master_tick();
                continue;
            }
            if avail > max_backlog {
                ring.skip(avail - target_pre);
            }
            primed = true;
            fade_in = true;
            avail = ring.available_read();
        }
        if avail > max_backlog {
            ring.skip(avail - target_pre);
            resampler.reset();
            fade_in = true;
            avail = ring.available_read();
        }
        let is_master = master_tick_event.load(Ordering::Acquire) != 0;
        let drift_corr = if !is_master
            && (dst_rate != engine_sr
                || avail < target_pre.saturating_sub(deadband_ren)
                || avail > target_pre + deadband_ren)
        {
            drift.update(avail)
        } else {
            1.0
        };
        let need_engine = resampler.frames_needed_for_exact_out(space, drift_corr).max(1);
        let cur_avail = ring.available_read();
        if cur_avail < need_engine {
            ring.record_underrun();
            primed = false;
            fade_in = true;
            if let Ok(p_buf) = unsafe { render.GetBuffer(space as u32) } {
                let mut released = false;
                if cur_avail > 0 {
                    tmp_in.resize(cur_avail * 2, 0.0);
                    ring.read(&mut tmp_in);
                    resampler.resample_stereo(&tmp_in, drift_corr, &mut tmp_out);
                    let produced = (tmp_out.len() / 2).min(space);
                    if produced > 0 {
                        let fade = produced.min(32);
                        for i in 0..fade {
                            let g = (fade - 1 - i) as f32 / fade as f32;
                            let idx = (produced - fade + i) * 2;
                            tmp_out[idx] *= g;
                            tmp_out[idx + 1] *= g;
                        }
                    }
                    tmp_out.resize(space * 2, 0.0);
                    unsafe {
                        write_stereo_f32_to_render_buf(p_buf, &tmp_out, space, dst_channels, bits, is_float);
                        let _ = render.ReleaseBuffer(space as u32, 0);
                    }
                    released = true;
                }
                resampler.reset();
                if !released {
                    let bytes = space * dst_channels * (bits as usize / 8);
                    unsafe { std::ptr::write_bytes(p_buf, 0, bytes) };
                    let _ = unsafe { render.ReleaseBuffer(space as u32, 0x2) };
                }
            } else {
                resampler.reset();
            }
            signal_master_tick();
            continue;
        }

        tmp_in.resize(need_engine * 2, 0.0);
        ring.peek(&mut tmp_in);
        let consumed = resampler.resample_exact_out(&tmp_in, space, drift_corr, &mut tmp_out);
        if consumed > 0 {
            ring.skip(consumed);
        }
        if fade_in {
            fade_in = false;
            let fade = (tmp_out.len() / 2).min(64);
            for i in 0..fade {
                let g = (i + 1) as f32 / fade as f32;
                tmp_out[i * 2] *= g;
                tmp_out[i * 2 + 1] *= g;
            }
        }
        match unsafe { render.GetBuffer(space as u32) } {
            Ok(p_buf) => unsafe {
                write_stereo_f32_to_render_buf(p_buf, &tmp_out, space, dst_channels, bits, is_float);
                let _ = render.ReleaseBuffer(space as u32, 0);
            },
            Err(e) if e == AUDCLNT_E_DEVICE_INVALIDATED.into() => {
                logs.push(LogLevel::Warn, node_id, "Render device invalidated; reconnecting");
                retry = true;
                break;
            }
            Err(_) => {}
        }
        signal_master_tick();
    }

    let _ = unsafe { client.Stop() };
    let _ = unsafe { CloseHandle(sample_ev) };
    retry
}
