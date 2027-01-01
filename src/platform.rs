//! Lapisan jendela desktop lintas platform.
//!
//! Antarmuka yang sama dipakai `main.rs` di semua OS:
//! - Linux/X11 : EWMH `BELOW + STICKY + SKIP_TASKBAR + SKIP_PAGER` via `x11rb`
//! - Windows   : Win32 `WS_EX_TOOLWINDOW` + `HWND_BOTTOM` (di bawah jendela lain)
//! - macOS     : AppKit desktop window level + `CanJoinAllSpaces` (di bawah jendela lain)
//!
//! Semua koordinat memakai pojok kiri-atas layar utama (x ke kanan, y ke bawah)
//! agar posisi preset, margin, drag, dan penyimpanan `widget_x/widget_y`
//! konsisten di ketiga sistem operasi.

use gtk4 as gtk;

#[cfg(target_os = "linux")]
mod imp {
    use super::gtk;
    use crate::x11;
    use gtk::prelude::*;

    pub use crate::x11::WorkArea;

    fn xid<W: IsA<gtk::Window>>(window: &W) -> Option<u32> {
        x11::gtk_window_xid(window)
    }

    pub fn set_widget_states<W: IsA<gtk::Window>>(window: &W) {
        if let Some(xid) = xid(window) {
            let _ = x11::set_widget_states(xid);
        }
    }

    pub fn ensure_widget_states<W: IsA<gtk::Window>>(window: &W) {
        if let Some(xid) = xid(window) {
            let _ = x11::ensure_widget_states(xid);
        }
    }

    pub fn window_size<W: IsA<gtk::Window>>(window: &W) -> Option<(i32, i32)> {
        if let Some(xid) = xid(window) {
            if let Some(size) = x11::window_size(xid) {
                return Some(size);
            }
        }
        let win = window.upcast_ref::<gtk::Window>();
        let (w, h) = (win.width(), win.height());
        (w > 0 && h > 0).then_some((w, h))
    }

    pub fn window_position<W: IsA<gtk::Window>>(window: &W) -> Option<(i32, i32)> {
        x11::window_position(xid(window)?)
    }

    pub fn move_window<W: IsA<gtk::Window>>(window: &W, x: i32, y: i32) -> Result<(), String> {
        x11::move_window(xid(window).ok_or("jendela belum memiliki XID X11")?, x, y)
    }

    pub fn pointer() -> Option<(i32, i32, bool)> {
        x11::pointer().map(|(x, y, alt)| (x as i32, y as i32, alt))
    }

    pub fn alt_pressed() -> bool {
        x11::alt_pressed()
    }

    pub fn workarea() -> Option<WorkArea> {
        x11::workarea()
    }
}

#[cfg(target_os = "windows")]
mod imp {
    use super::gtk;
    use gtk::glib::translate::ToGlibPtr;
    use gtk::prelude::*;
    use std::cell::Cell;
    use std::ffi::c_void;
    use windows_sys::core::GUID;
    use windows_sys::Win32::Foundation::{HWND, POINT, RECT, RPC_E_CHANGED_MODE};
    use windows_sys::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
        COINIT_DISABLE_OLE1DDE,
    };
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_MENU};
    use windows_sys::Win32::UI::Shell::TaskbarList;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetCursorPos, GetWindowLongW, GetWindowRect, SetWindowLongW, SetWindowPos,
        SystemParametersInfoW, GWL_EXSTYLE, HWND_BOTTOM, SPI_GETWORKAREA, SWP_FRAMECHANGED,
        SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER, SWP_NOSIZE, WS_EX_APPWINDOW,
        WS_EX_TOOLWINDOW,
    };

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct WorkArea {
        pub x: i32,
        pub y: i32,
        pub w: i32,
        pub h: i32,
    }

    // Panggil langsung fungsi C dari GDK Win32. Binding crate `gdk4-win32`
    // menarik simbol lain (`gdk_win32_display_get_win32hcursor`) yang tidak
    // diekspor GTK4 MSYS2 UCRT64, sehingga menyebabkan gagal link.
    extern "C" {
        fn gdk_win32_surface_get_handle(surface: *mut gtk::gdk::ffi::GdkSurface) -> *mut c_void;
    }

    fn hwnd<W: IsA<gtk::Window>>(window: &W) -> Option<HWND> {
        let surface = window.upcast_ref::<gtk::Window>().surface()?;
        let handle = unsafe { gdk_win32_surface_get_handle(surface.to_glib_none().0) };
        if handle.is_null() {
            None
        } else {
            Some(handle as HWND)
        }
    }

    // ITaskbarList: COM interface untuk mencabut tombol taskbar milik HWND
    // tertentu. GTK4 Win32 secara eksplisit menghapus WS_EX_TOOLWINDOW pada
    // setiap `_gdk_win32_surface_update_style_bits`, sehingga sekadar
    // menandai tool-window tidak cukup; DeleteTab memastikan tombol taskbar
    // yang sudah terlanjur dibuat langsung hilang.
    const IID_ITASKBARLIST: GUID = GUID::from_u128(0x56fdf342_fd6d_11d0_958a_006097c9a090);

    #[repr(C)]
    struct ITaskbarListVtbl {
        QueryInterface:
            unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> i32,
        AddRef: unsafe extern "system" fn(*mut c_void) -> u32,
        Release: unsafe extern "system" fn(*mut c_void) -> u32,
        HrInit: unsafe extern "system" fn(*mut c_void) -> i32,
        AddTab: unsafe extern "system" fn(*mut c_void, HWND) -> i32,
        DeleteTab: unsafe extern "system" fn(*mut c_void, HWND) -> i32,
        ActivateTab: unsafe extern "system" fn(*mut c_void, HWND) -> i32,
        SetActiveAlt: unsafe extern "system" fn(*mut c_void, HWND) -> i32,
    }

    thread_local! {
        static TASKBAR_LIST: Cell<*mut c_void> = const { Cell::new(std::ptr::null_mut()) };
    }

    fn taskbar_list() -> Option<*mut c_void> {
        TASKBAR_LIST.with(|slot| {
            let existing = slot.get();
            if !existing.is_null() {
                return Some(existing);
            }
            unsafe {
                let hr = CoInitializeEx(
                    std::ptr::null(),
                    (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) as u32,
                );
                if hr < 0 && hr != RPC_E_CHANGED_MODE {
                    return None;
                }
                let mut ptr: *mut c_void = std::ptr::null_mut();
                let hr = CoCreateInstance(
                    &TaskbarList,
                    std::ptr::null_mut(),
                    CLSCTX_INPROC_SERVER,
                    &IID_ITASKBARLIST,
                    &mut ptr,
                );
                if hr < 0 || ptr.is_null() {
                    return None;
                }
                let vtbl = *(ptr as *mut *const ITaskbarListVtbl);
                if ((*vtbl).HrInit)(ptr) < 0 {
                    ((*vtbl).Release)(ptr);
                    return None;
                }
                slot.set(ptr);
                Some(ptr)
            }
        })
    }

    fn remove_from_taskbar(h: HWND) {
        if let Some(ptr) = taskbar_list() {
            unsafe {
                let vtbl = *(ptr as *mut *const ITaskbarListVtbl);
                ((*vtbl).DeleteTab)(ptr, h);
            }
        }
    }

    fn make_tool_window(h: HWND) -> bool {
        unsafe {
            let ex = GetWindowLongW(h, GWL_EXSTYLE);
            let wanted = (ex | WS_EX_TOOLWINDOW as i32) & !(WS_EX_APPWINDOW as i32);
            if wanted != ex {
                SetWindowLongW(h, GWL_EXSTYLE, wanted);
                true
            } else {
                false
            }
        }
    }

    fn send_to_bottom(h: HWND, move_to: Option<(i32, i32)>, frame_changed: bool) {
        let (x, y, mut flags) = match move_to {
            Some((x, y)) => (x, y, 0u32),
            None => (0, 0, SWP_NOMOVE),
        };
        flags |= SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER;
        if frame_changed {
            flags |= SWP_FRAMECHANGED;
        }
        unsafe {
            SetWindowPos(h, HWND_BOTTOM, x, y, 0, 0, flags);
        }
    }

    /// Tandai widget sebagai tool-window (tidak muncul di taskbar/Alt+Tab)
    /// dan letakkan di dasar z-order agar tidak menutupi jendela aplikasi lain.
    pub fn set_widget_states<W: IsA<gtk::Window>>(window: &W) {
        if let Some(h) = hwnd(window) {
            let changed = make_tool_window(h);
            send_to_bottom(h, None, changed);
            // Cabut tombol taskbar yang mungkin sudah dibuat sebelum gaya
            // tool-window diterapkan (atau setelah GTK mereset ex-style).
            remove_from_taskbar(h);
        }
    }

    pub fn ensure_widget_states<W: IsA<gtk::Window>>(window: &W) {
        set_widget_states(window);
    }

    pub fn window_size<W: IsA<gtk::Window>>(window: &W) -> Option<(i32, i32)> {
        let h = hwnd(window)?;
        let mut rect: RECT = unsafe { std::mem::zeroed() };
        unsafe {
            if GetWindowRect(h, &mut rect) == 0 {
                return None;
            }
        }
        let (w, hh) = (rect.right - rect.left, rect.bottom - rect.top);
        (w > 0 && hh > 0).then_some((w, hh))
    }

    pub fn window_position<W: IsA<gtk::Window>>(window: &W) -> Option<(i32, i32)> {
        let h = hwnd(window)?;
        let mut rect: RECT = unsafe { std::mem::zeroed() };
        unsafe {
            if GetWindowRect(h, &mut rect) == 0 {
                return None;
            }
        }
        Some((rect.left, rect.top))
    }

    pub fn move_window<W: IsA<gtk::Window>>(window: &W, x: i32, y: i32) -> Result<(), String> {
        let h = hwnd(window).ok_or("jendela belum memiliki HWND Win32")?;
        send_to_bottom(h, Some((x, y)), false);
        Ok(())
    }

    pub fn pointer() -> Option<(i32, i32, bool)> {
        let mut pt: POINT = unsafe { std::mem::zeroed() };
        unsafe {
            if GetCursorPos(&mut pt) == 0 {
                return None;
            }
        }
        Some((pt.x, pt.y, alt_pressed()))
    }

    pub fn alt_pressed() -> bool {
        unsafe { ((GetAsyncKeyState(VK_MENU as i32) as u16) & 0x8000) != 0 }
    }

    pub fn workarea() -> Option<WorkArea> {
        let mut rect: RECT = unsafe { std::mem::zeroed() };
        unsafe {
            if SystemParametersInfoW(
                SPI_GETWORKAREA,
                0,
                &mut rect as *mut RECT as *mut c_void,
                0,
            ) == 0
            {
                return None;
            }
        }
        let (w, h) = (rect.right - rect.left, rect.bottom - rect.top);
        (w > 0 && h > 0).then_some(WorkArea {
            x: rect.left,
            y: rect.top,
            w,
            h,
        })
    }
}

#[cfg(target_os = "macos")]
#[allow(deprecated)] // cocoa 0.26 masih API yang paling ringkas untuk AppKit di sini
mod imp {
    use super::gtk;
    use cocoa::appkit::{
        NSEvent, NSEventModifierFlags, NSScreen, NSWindow, NSWindowCollectionBehavior,
    };
    use cocoa::base::{id, nil, NO};
    use cocoa::foundation::{NSInteger, NSPoint};
    use gdk4_macos::MacosSurface;
    use gtk::prelude::*;

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct WorkArea {
        pub x: i32,
        pub y: i32,
        pub w: i32,
        pub h: i32,
    }

    /// `kCGDesktopWindowLevel`: di atas wallpaper, di bawah ikon desktop dan
    /// seluruh jendela aplikasi biasa.
    const DESKTOP_WINDOW_LEVEL: NSInteger = -2_147_483_627;

    fn ns_window<W: IsA<gtk::Window>>(window: &W) -> Option<id> {
        let surface = window.upcast_ref::<gtk::Window>().surface()?;
        let mac = surface.downcast::<MacosSurface>().ok()?;
        let ptr = mac.native();
        if ptr.is_null() {
            None
        } else {
            Some(ptr)
        }
    }

    /// Tinggi layar utama dalam point (sistem koordinat AppKit berasal dari
    /// kiri-bawah; konversi ke kiri-atas dilakukan dengan tinggi ini).
    fn primary_height() -> f64 {
        unsafe {
            let screen = NSScreen::mainScreen(nil);
            if screen == nil {
                return 0.0;
            }
            NSScreen::frame(screen).size.height as f64
        }
    }

    pub fn set_widget_states<W: IsA<gtk::Window>>(window: &W) {
        let Some(w) = ns_window(window) else {
            return;
        };
        unsafe {
            w.setHidesOnDeactivate_(NO);
            w.setLevel_(DESKTOP_WINDOW_LEVEL);
            w.setCollectionBehavior_(
                NSWindowCollectionBehavior::NSWindowCollectionBehaviorCanJoinAllSpaces
                    | NSWindowCollectionBehavior::NSWindowCollectionBehaviorStationary
                    | NSWindowCollectionBehavior::NSWindowCollectionBehaviorIgnoresCycle,
            );
            w.orderFrontRegardless();
        }
    }

    pub fn ensure_widget_states<W: IsA<gtk::Window>>(window: &W) {
        let Some(w) = ns_window(window) else {
            return;
        };
        unsafe {
            w.setHidesOnDeactivate_(NO);
            w.setLevel_(DESKTOP_WINDOW_LEVEL);
            w.setCollectionBehavior_(
                NSWindowCollectionBehavior::NSWindowCollectionBehaviorCanJoinAllSpaces
                    | NSWindowCollectionBehavior::NSWindowCollectionBehaviorStationary
                    | NSWindowCollectionBehavior::NSWindowCollectionBehaviorIgnoresCycle,
            );
        }
    }

    pub fn window_size<W: IsA<gtk::Window>>(window: &W) -> Option<(i32, i32)> {
        let w = ns_window(window)?;
        let frame = unsafe { NSWindow::frame(w) };
        let (ww, hh) = (frame.size.width as i32, frame.size.height as i32);
        (ww > 0 && hh > 0).then_some((ww, hh))
    }

    pub fn window_position<W: IsA<gtk::Window>>(window: &W) -> Option<(i32, i32)> {
        let w = ns_window(window)?;
        let frame = unsafe { NSWindow::frame(w) };
        let h = primary_height();
        let top = h - (frame.origin.y as f64 + frame.size.height as f64);
        Some((frame.origin.x as i32, top.round() as i32))
    }

    pub fn move_window<W: IsA<gtk::Window>>(window: &W, x: i32, y: i32) -> Result<(), String> {
        let w = ns_window(window).ok_or("jendela belum memiliki NSWindow")?;
        let h = primary_height();
        unsafe {
            // setFrameTopLeftPoint memakai koordinat AppKit (origin kiri-bawah).
            w.setFrameTopLeftPoint_(NSPoint::new(x as f64, h - y as f64));
            w.setLevel_(DESKTOP_WINDOW_LEVEL);
            w.orderFrontRegardless();
        }
        Ok(())
    }

    pub fn pointer() -> Option<(i32, i32, bool)> {
        unsafe {
            let p = NSEvent::mouseLocation(nil);
            let alt = NSEvent::currentModifierFlags(nil)
                .contains(NSEventModifierFlags::NSAlternateKeyMask);
            let h = primary_height();
            Some((p.x as i32, (h - p.y as f64).round() as i32, alt))
        }
    }

    pub fn alt_pressed() -> bool {
        unsafe {
            NSEvent::currentModifierFlags(nil)
                .contains(NSEventModifierFlags::NSAlternateKeyMask)
        }
    }

    pub fn workarea() -> Option<WorkArea> {
        unsafe {
            let screen = NSScreen::mainScreen(nil);
            if screen == nil {
                return None;
            }
            let frame = NSScreen::frame(screen);
            let visible = NSScreen::visibleFrame(screen);
            let h = frame.size.height as f64;
            let top = h - (visible.origin.y as f64 + visible.size.height as f64);
            let w = visible.size.width as i32;
            let hh = visible.size.height as i32;
            (w > 0 && hh > 0).then_some(WorkArea {
                x: visible.origin.x as i32,
                y: top.round() as i32,
                w,
                h: hh,
            })
        }
    }
}

pub use imp::*;
