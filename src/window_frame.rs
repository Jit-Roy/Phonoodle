#[cfg(target_os = "windows")]
mod win32 {
    use std::sync::atomic::{AtomicBool, Ordering};

    use windows::Win32::Foundation::{HWND as WinHwnd, LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateIconFromResourceEx, GCLP_HICON, GCLP_HICONSM, GetSystemMetrics, HICON, ICON_BIG,
        ICON_SMALL, LR_DEFAULTCOLOR, SM_CXICON, SM_CXSMICON, SendMessageW, SetClassLongPtrW,
        WM_SETICON,
    };
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use winsafe::{HWND, HwndPlace, POINT, SIZE, co};

    const APP_ICO_BYTES: &[u8] = include_bytes!("../assets/icons/app_icon.ico");
    static ICON_APPLIED: AtomicBool = AtomicBool::new(false);

    fn pick_ico_entry(ico: &[u8], target_size: i32) -> Option<(i32, &[u8])> {
        if ico.len() < 6 {
            return None;
        }
        let count = u16::from_le_bytes([ico[4], ico[5]]) as usize;
        let mut best: Option<(i32, i32, &[u8])> = None;
        for idx in 0..count {
            let off = 6 + idx * 16;
            if off + 16 > ico.len() {
                break;
            }
            let dim = if ico[off] == 0 { 256 } else { i32::from(ico[off]) };
            let sz = u32::from_le_bytes([ico[off + 8], ico[off + 9], ico[off + 10], ico[off + 11]])
                as usize;
            let img_off = u32::from_le_bytes([
                ico[off + 12],
                ico[off + 13],
                ico[off + 14],
                ico[off + 15],
            ]) as usize;
            let Some(end) = img_off.checked_add(sz) else {
                continue;
            };
            if end > ico.len() {
                continue;
            }
            let dist = (dim - target_size).abs();
            let replace = match best {
                None => true,
                Some((best_dist, best_dim, _)) => {
                    dist < best_dist || (dist == best_dist && dim > best_dim)
                }
            };
            if replace {
                best = Some((dist, dim, &ico[img_off..end]));
            }
        }
        best.map(|(_, dim, slice)| (dim, slice))
    }

    fn create_ico_hicon(target_size: i32) -> Option<HICON> {
        let (_, slice) = pick_ico_entry(APP_ICO_BYTES, target_size)?;
        unsafe {
            CreateIconFromResourceEx(
                slice,
                true,
                0x0003_0000,
                target_size,
                target_size,
                LR_DEFAULTCOLOR,
            )
            .ok()
        }
    }

    fn apply_runtime_window_icon(raw_ptr: *mut std::ffi::c_void) {
        if ICON_APPLIED.swap(true, Ordering::AcqRel) {
            return;
        }
        let hwnd = WinHwnd(raw_ptr);
        let big_sz = unsafe { GetSystemMetrics(SM_CXICON) }.max(32);
        let small_sz = unsafe { GetSystemMetrics(SM_CXSMICON) }.max(16);

        if let Some(h_big) = create_ico_hicon(big_sz) {
            unsafe {
                let _ = SetClassLongPtrW(hwnd, GCLP_HICON, h_big.0 as isize);
                let _ = SendMessageW(hwnd, WM_SETICON, WPARAM(ICON_BIG as usize), LPARAM(h_big.0 as isize));
            }
        }
        if let Some(h_small) = create_ico_hicon(small_sz) {
            unsafe {
                let _ = SetClassLongPtrW(hwnd, GCLP_HICONSM, h_small.0 as isize);
                let _ = SendMessageW(
                    hwnd,
                    WM_SETICON,
                    WPARAM(ICON_SMALL as usize),
                    LPARAM(h_small.0 as isize),
                );
            }
        }
    }

    pub fn ensure_snap_styles(handle_source: &impl HasWindowHandle) {
        let Ok(handle) = handle_source.window_handle() else {
            return;
        };
        let RawWindowHandle::Win32(win32) = handle.as_raw() else {
            return;
        };
        let raw_ptr = win32.hwnd.get() as *mut std::ffi::c_void;
        apply_runtime_window_icon(raw_ptr);
        let hwnd = unsafe { HWND::from_ptr(raw_ptr) };

        let cur_style = hwnd.GetWindowLongPtr(co::GWLP::STYLE) as u32;
        // Keep WS_CAPTION + WS_BORDER intact because winit hides decorations cleanly
        // via WM_NCCALCSIZE; stripping them breaks Win32 maximized rcWork sizing.
        let keep_mask = co::WS::CAPTION.raw()
            | co::WS::BORDER.raw()
            | co::WS::THICKFRAME.raw()
            | co::WS::MAXIMIZEBOX.raw()
            | co::WS::MINIMIZEBOX.raw()
            | co::WS::SYSMENU.raw();
        let target_style = cur_style | keep_mask;

        if cur_style != target_style {
            unsafe {
                hwnd.SetWindowLongPtr(co::GWLP::STYLE, target_style as isize);
            }
            let _ = hwnd.SetWindowPos(
                HwndPlace::None,
                POINT::default(),
                SIZE::default(),
                co::SWP::NOMOVE | co::SWP::NOSIZE | co::SWP::NOZORDER | co::SWP::FRAMECHANGED,
            );
        }
    }
}

/// Ensures borderless Win32 windows preserve Aero-snap and `WM_NCCALCSIZE` work-area bounds.
#[allow(unsafe_code)]
pub fn ensure_borderless_snap_frame(handle_source: &impl winit::raw_window_handle::HasWindowHandle) {
    #[cfg(target_os = "windows")]
    win32::ensure_snap_styles(handle_source);
    #[cfg(not(target_os = "windows"))]
    let _ = handle_source;
}
