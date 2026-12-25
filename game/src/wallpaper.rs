//! The place behind the icons of the Windows desktop.
//!
//! Windows has no official way to put a window there, so this does what all live wallpapers do:
//! a message makes the desktop open a layer of its own for wallpapers. Since Windows 11 24H2 the icons
//! are a see-through child of the desktop window and the wallpaper lies right below them; before,
//! it had a window of its own.

/// Asks a running wallpaper to save its world and end, and waits until it has.
pub fn end_running() {
    #[cfg(windows)]
    system::end_running();
}

#[cfg(windows)]
pub use system::{covered, Place, Stop};
#[cfg(not(windows))]
pub use elsewhere::{covered, Place, Stop};

/// On other systems the wallpaper is an ordinary window, for trying it out.
#[cfg(not(windows))]
mod elsewhere {
    pub struct Stop;
    impl Stop {
        pub fn new() -> Self {
            Self
        }
        pub fn asked(&self) -> bool {
            false
        }
    }
    pub struct Place;
    impl Place {
        pub fn take(window: &winit::window::Window) -> Option<Self> {
            window.set_visible(true);
            Some(Self)
        }
        pub fn keep(&mut self) -> bool {
            true
        }
        pub fn there(&self) -> bool {
            true
        }
    }
    pub fn covered() -> bool {
        false
    }
}

#[cfg(windows)]
mod system {
    use std::time::{Duration, Instant};
    use windows::{
        core::{w, BOOL, PCWSTR},
        Win32::{
            Foundation::{CloseHandle, HANDLE, HWND, LPARAM, POINT, RECT, WAIT_OBJECT_0, WPARAM},
            Graphics::{
                Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED},
                Gdi::{GetMonitorInfoW, MapWindowPoints, MonitorFromPoint, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTOPRIMARY},
            },
            System::{
                Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS},
                StationsAndDesktops::{CloseDesktop, OpenInputDesktop, DESKTOP_CONTROL_FLAGS, DESKTOP_READOBJECTS},
                Threading::{CreateEventW, OpenEventW, SetEvent, WaitForSingleObject, EVENT_MODIFY_STATE},
            },
            UI::WindowsAndMessaging::*,
        },
    };

    const STOP: PCWSTR = w!("Local\\NexEvolution.Wallpaper.Stop");

    pub fn end_running() {
        let open = || unsafe { OpenEventW(EVENT_MODIFY_STATE, false, STOP) };
        let begun = Instant::now();
        // The event is gone once the wallpaper has saved its world and closed.
        while let Ok(e) = open() {
            unsafe {
                let _ = SetEvent(e);
                let _ = CloseHandle(e);
            }
            if begun.elapsed() > Duration::from_secs(20) {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    /// Tells the wallpaper when the game wants the world back.
    pub struct Stop(Option<HANDLE>);
    impl Stop {
        pub fn new() -> Self {
            Self(unsafe { CreateEventW(None, true, false, STOP) }.ok())
        }
        pub fn asked(&self) -> bool {
            self.0.is_some_and(|e| unsafe { WaitForSingleObject(e, 0) } == WAIT_OBJECT_0)
        }
    }

    fn child(of: Option<HWND>, after: Option<HWND>, class: PCWSTR) -> Option<HWND> {
        unsafe { FindWindowExW(of, after, class, None) }.ok().filter(|h| !h.is_invalid())
    }
    fn style(h: HWND) -> WINDOW_EX_STYLE {
        WINDOW_EX_STYLE(unsafe { GetWindowLongPtrW(h, GWL_EXSTYLE) } as u32)
    }
    fn rect(h: HWND) -> RECT {
        let mut r = RECT::default();
        let _ = unsafe { GetWindowRect(h, &mut r) };
        r
    }
    /// The main screen.
    fn screen() -> RECT {
        let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = unsafe { GetMonitorInfoW(MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY), &mut m) };
        m.rcMonitor
    }

    /// The window that wallpapers go into, and the icons above them if they are in the same window.
    fn layer() -> Option<(HWND, Option<HWND>)> {
        let desktop = unsafe { FindWindowW(w!("Progman"), None) }.ok()?;
        let icons = child(Some(desktop), None, w!("SHELLDLL_DefView"));
        if let (Some(icons), true) = (icons, style(desktop).contains(WS_EX_NOREDIRECTIONBITMAP)) {
            return Some((desktop, Some(icons)));
        }
        // Before 24H2: the icons are in one WorkerW, and the wallpaper is in the next.
        let mut at = None;
        while let Some(w) = child(None, at, w!("WorkerW")) {
            if child(Some(w), None, w!("SHELLDLL_DefView")).is_some() {
                return child(None, Some(w), w!("WorkerW")).map(|w| (w, None));
            }
            at = Some(w);
        }
        None
    }

    /// Where the wallpaper is.
    pub struct Place {
        window: HWND,
        parent: HWND,
        icons: Option<HWND>,
        screen: RECT,
    }
    impl Place {
        pub fn take(window: &winit::window::Window) -> Option<Self> {
            use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
            let RawWindowHandle::Win32(h) = window.window_handle().ok()?.as_raw() else { return None };
            let window = HWND(h.hwnd.get() as *mut _);
            let desktop = unsafe { FindWindowW(w!("Progman"), None) }.ok()?;
            let wallpapers = child(Some(desktop), None, w!("WorkerW")).is_some();
            if layer().is_none_or(|l| l.1.is_some() && !wallpapers) {
                // Asks the desktop for a layer of its own for wallpapers.
                unsafe { SendMessageTimeoutW(desktop, 0x052C, WPARAM(0xD), LPARAM(1), SMTO_NORMAL, 2000, None) };
                std::thread::sleep(Duration::from_millis(300));
            }
            let (parent, icons) = layer()?;
            unsafe {
                SetWindowLongPtrW(window, GWL_STYLE, (WS_CHILD | WS_CLIPSIBLINGS).0 as isize);
                SetWindowLongPtrW(window, GWL_EXSTYLE, (WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE).0 as isize);
                // Without this, a window inside the new desktop is never shown.
                SetLayeredWindowAttributes(window, Default::default(), 255, LWA_ALPHA).ok()?;
                SetParent(window, Some(parent)).ok()?;
            }
            let mut p = Self { window, parent, icons, screen: RECT::default() };
            p.settle();
            Some(p)
        }
        fn settle(&mut self) {
            self.screen = screen();
            let mut corner = [POINT { x: self.screen.left, y: self.screen.top }];
            unsafe {
                MapWindowPoints(None, Some(self.parent), &mut corner);
                let (w, h) = (self.screen.right - self.screen.left, self.screen.bottom - self.screen.top);
                let _ = SetWindowPos(self.window, Some(self.icons.unwrap_or(HWND_TOP)), corner[0].x, corner[0].y, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_FRAMECHANGED);
            }
        }
        /// The window goes away together with the desktop, when that starts anew.
        pub fn there(&self) -> bool {
            [self.window, self.parent].iter().all(|w| unsafe { IsWindow(Some(*w)) }.as_bool())
        }
        /// Goes back to its place if the desktop or the screen changed. Returns whether it is still there.
        pub fn keep(&mut self) -> bool {
            if !self.there() {
                return false;
            }
            // A new picture of Windows itself may have slipped in between.
            let above = self.icons.is_some_and(|i| unsafe { GetWindow(i, GW_HWNDNEXT) }.ok() != Some(self.window));
            if above || self.screen != screen() {
                self.settle();
            }
            true
        }
    }

    /// Whether nobody can see the wallpaper: something fills the main screen, it is locked, or power is short.
    pub fn covered() -> bool {
        unsafe {
            match OpenInputDesktop(DESKTOP_CONTROL_FLAGS(0), false, DESKTOP_READOBJECTS) {
                Ok(d) => {
                    let _ = CloseDesktop(d);
                }
                Err(_) => return true,
            }
            let mut power = SYSTEM_POWER_STATUS::default();
            if GetSystemPowerStatus(&mut power).is_ok() && power.SystemStatusFlag == 1 {
                return true;
            }
            let mut found = false;
            // It ends with an error when the search stops early.
            let _ = EnumWindows(Some(look), LPARAM(&mut found as *mut bool as isize));
            found
        }
    }
    unsafe extern "system" fn look(h: HWND, found: LPARAM) -> BOOL {
        let mut cloaked = 0u32;
        let mut class = [0u16; 32];
        unsafe {
            if !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() || style(h).contains(WS_EX_TRANSPARENT) {
                return true.into();
            }
            let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut cloaked as *mut u32 as *mut _, 4);
            let n = GetClassNameW(h, &mut class) as usize;
            let class = String::from_utf16_lossy(&class[..n]);
            if cloaked != 0 || class == "Progman" || class == "WorkerW" {
                return true.into();
            }
            let mut alpha = 255;
            let mut flags = LAYERED_WINDOW_ATTRIBUTES_FLAGS(0);
            if GetLayeredWindowAttributes(h, None, Some(&mut alpha), Some(&mut flags)).is_ok() && flags.contains(LWA_ALPHA) && alpha == 0 {
                return true.into();
            }
            let (r, s) = (rect(h), screen());
            let main = MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST) == MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY);
            let fills = r.left <= s.left && r.top <= s.top && r.right >= s.right && r.bottom >= s.bottom;
            if main && (IsZoomed(h).as_bool() || fills) {
                *(found.0 as *mut bool) = true;
                return false.into();
            }
        }
        true.into()
    }
}
