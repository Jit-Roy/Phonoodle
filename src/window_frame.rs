#[cfg(target_os = "windows")]
mod win32 {
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use winsafe::{HWND, HwndPlace, POINT, SIZE, co};

    pub fn ensure_snap_styles(handle_source: &impl HasWindowHandle) {
        let Ok(handle) = handle_source.window_handle() else {
            return;
        };
        let RawWindowHandle::Win32(win32) = handle.as_raw() else {
            return;
        };
        let raw_ptr = win32.hwnd.get() as *mut std::ffi::c_void;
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
