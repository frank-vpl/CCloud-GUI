//! Keeps the custom title bar's undecorated window truly borderless on Windows.
//!
//! winit 0.30 gives an undecorated window the `WS_CAPTION | WS_BORDER`
//! styles and hides the non-client area by spreading the client rect over
//! it (`WM_NCCALCSIZE`). On some Windows systems the desktop compositor
//! still reserves that frame for the window surface: the content is drawn
//! offset by the caption and border (about one title-bar height low)
//! while the pointer keeps the un-offset client coordinates, so the row
//! below the cursor highlights and clicks land under what is drawn
//! (rust-windowing/winit#2419). A maximized window is unaffected, which
//! matches the report in frank-vpl/CCloud-GUI#2.
//!
//! [`WindowFrame::maintain`] strips the two styles and has Windows
//! recalculate the frame. winit puts them back whenever it changes the
//! window flags (maximize, restore, …), so the guard runs every frame;
//! it is a no-op once the styles are gone. The sizing border
//! (`WS_THICKFRAME`), system menu and minimize/maximize boxes stay, so
//! edge resizing, Aero snap and the taskbar buttons keep working.
//! While maximized or fullscreen the styles are left alone: the offset
//! does not occur there, and Windows sizes a maximize by the frame its
//! styles describe, so stripping the caption mid-maximize could cover
//! the taskbar. Restoring re-applies the guard on the next frame.

/// `WS_BORDER` style bit.
const WS_BORDER: u32 = 0x0080_0000;
/// `WS_CAPTION` style bits (includes `WS_BORDER`).
const WS_CAPTION: u32 = 0x00C0_0000;

/// The window style with the native caption and border removed.
fn borderless_style(style: u32) -> u32 {
    style & !(WS_CAPTION | WS_BORDER)
}

/// Guard that keeps the undecorated window borderless on Windows.
///
/// A no-op on other platforms, where the window manager draws no frame
/// for an undecorated window.
#[derive(Default)]
pub struct WindowFrame {
    #[cfg(windows)]
    hwnd: isize,
}

impl WindowFrame {
    /// Capture the native window handle from eframe's creation context
    /// and strip the caption styles right away, before the first frame.
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        #[cfg(windows)]
        {
            use raw_window_handle::{HasWindowHandle, RawWindowHandle};
            let hwnd = match cc.window_handle().map(|handle| handle.as_raw()) {
                Ok(RawWindowHandle::Win32(handle)) => handle.hwnd.get(),
                _ => 0,
            };
            let frame = Self { hwnd };
            frame.strip();
            frame
        }
        #[cfg(not(windows))]
        {
            let _ = cc;
            Self::default()
        }
    }

    /// Re-apply the borderless style if winit restored the caption.
    ///
    /// Call once per frame; skipped while maximized or fullscreen,
    /// where the pointer offset does not occur.
    pub fn maintain(&self, maximized: bool, fullscreen: bool) {
        #[cfg(windows)]
        if !maximized && !fullscreen {
            self.strip();
        }
        #[cfg(not(windows))]
        let _ = (maximized, fullscreen);
    }

    /// Remove `WS_CAPTION`/`WS_BORDER` and recalculate the frame.
    #[cfg(windows)]
    fn strip(&self) {
        use windows_sys::Win32::Foundation::HWND;
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            GetWindowLongPtrW, SetWindowLongPtrW, SetWindowPos, GWL_STYLE, SWP_FRAMECHANGED,
            SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
        };
        if self.hwnd == 0 {
            return;
        }
        let hwnd = self.hwnd as HWND;
        // SAFETY: `hwnd` is this process's own top-level window, captured
        // from eframe at creation; the calls only read and rewrite its
        // style bits and ask Windows to recalculate the frame in place.
        unsafe {
            let style = GetWindowLongPtrW(hwnd, GWL_STYLE) as u32;
            let borderless = borderless_style(style);
            if borderless == style {
                return;
            }
            SetWindowLongPtrW(hwnd, GWL_STYLE, borderless as isize);
            SetWindowPos(
                hwnd,
                std::ptr::null_mut(),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn borderless_style_drops_caption_and_border_only() {
        // WS_POPUP | WS_VISIBLE | WS_CLIPSIBLINGS | WS_CAPTION |
        // WS_SYSMENU | WS_THICKFRAME | WS_MINIMIZEBOX | WS_MAXIMIZEBOX,
        // the style winit 0.30 gives an undecorated resizable window.
        let winit_style = 0x8000_0000
            | 0x1000_0000
            | 0x0400_0000
            | WS_CAPTION
            | 0x0008_0000
            | 0x0004_0000
            | 0x0002_0000
            | 0x0001_0000;
        let stripped = borderless_style(winit_style);
        assert_eq!(stripped & WS_CAPTION, 0);
        assert_eq!(stripped & WS_BORDER, 0);
        // Sizing border, system menu and window buttons stay.
        assert_eq!(stripped, winit_style & !WS_CAPTION);
        assert_ne!(stripped & 0x0004_0000, 0, "WS_THICKFRAME kept");
        assert_ne!(stripped & 0x0008_0000, 0, "WS_SYSMENU kept");
        // Idempotent: maintaining an already borderless window is a no-op.
        assert_eq!(borderless_style(stripped), stripped);
    }
}
