//! The black window under the page that libVLC draws into. The page over it is
//! see-through where it has no colour of its own, so buttons can lie on the video.

use std::sync::atomic::{AtomicIsize, Ordering};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{BLACK_BRUSH, GetStockObject};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, HWND_BOTTOM, RegisterClassW, SWP_NOACTIVATE, SetWindowPos, WNDCLASSW, WS_CHILD, WS_CLIPCHILDREN, WS_DISABLED, WS_VISIBLE,
};

static SURFACE: AtomicIsize = AtomicIsize::new(0);

unsafe extern "system" fn procedure(hwnd: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe { DefWindowProcW(hwnd, message, w, l) }
}

/// Makes it inside of `parent`. Call it on the thread of the parent's window.
pub fn create(parent: isize, width: u32, height: u32) -> isize {
    let class: Vec<u16> = "FreeTVPicture\0".encode_utf16().collect();
    // SAFETY: plain window calls on the thread that owns the parent.
    let hwnd = unsafe {
        let module = GetModuleHandleW(std::ptr::null());
        let mut kind: WNDCLASSW = std::mem::zeroed();
        kind.lpfnWndProc = Some(procedure);
        kind.hInstance = module;
        kind.hbrBackground = GetStockObject(BLACK_BRUSH);
        kind.lpszClassName = class.as_ptr();
        RegisterClassW(&kind);
        // Disabled: the mouse and the focus belong to the page.
        CreateWindowExW(
            0,
            class.as_ptr(),
            std::ptr::null(),
            WS_CHILD | WS_VISIBLE | WS_DISABLED | WS_CLIPCHILDREN,
            0,
            0,
            width as i32,
            height as i32,
            parent as HWND,
            std::ptr::null_mut(),
            module,
            std::ptr::null(),
        )
    } as isize;
    SURFACE.store(hwnd, Ordering::Relaxed);
    resize(width, height);
    hwnd
}

pub fn resize(width: u32, height: u32) {
    let hwnd = SURFACE.load(Ordering::Relaxed);
    if hwnd != 0 {
        // SAFETY: the window lives as long as the program's.
        unsafe { SetWindowPos(hwnd as HWND, HWND_BOTTOM, 0, 0, width as i32, height as i32, SWP_NOACTIVATE) };
    }
}
