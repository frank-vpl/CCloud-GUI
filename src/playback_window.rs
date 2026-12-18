//! Window placement is independent of mpv's fit/fill choice.
use eframe::egui::{Context, ViewportCommand};

#[derive(Default)]
pub struct PlaybackWindow {
    pub fullscreen: bool,
    restore_maximized: bool,
    // Wait for the native window to acknowledge an asynchronous mode change.
    pending: bool,
}

impl PlaybackWindow {
    pub fn set(&mut self, ctx: &Context, fullscreen: bool) {
        self.change(ctx, fullscreen, cfg!(target_os = "windows"));
    }

    pub fn toggle(&mut self, ctx: &Context) {
        self.set(ctx, !self.fullscreen);
    }

    fn change(&mut self, ctx: &Context, fullscreen: bool, windows: bool) {
        if self.fullscreen == fullscreen {
            return;
        }
        if fullscreen {
            // On Win32 a maximized undecorated winit window restricts its
            // client rect to rcWork in WM_NCCALCSIZE, excluding the taskbar.
            // Restore it BEFORE the borderless fullscreen placement is saved.
            self.restore_maximized = windows && ctx.input(|i| i.viewport().maximized == Some(true));
            if self.restore_maximized {
                ctx.send_viewport_cmd(ViewportCommand::Maximized(false));
            }
        }
        ctx.send_viewport_cmd(ViewportCommand::Fullscreen(fullscreen));
        if !fullscreen {
            self.restore(ctx);
        }
        self.fullscreen = fullscreen;
        self.pending = true;
        ctx.request_repaint();
    }

    fn restore(&mut self, ctx: &Context) {
        if std::mem::take(&mut self.restore_maximized) {
            ctx.send_viewport_cmd(ViewportCommand::Maximized(true));
        }
    }

    pub fn sync(&mut self, ctx: &Context) {
        let Some(native) = ctx.input(|i| i.viewport().fullscreen) else {
            return;
        };
        if self.fullscreen == native {
            self.pending = false;
        } else if !self.pending {
            // Also handle the OS leaving native fullscreen (e.g. on macOS).
            self.fullscreen = native;
            if !native {
                self.restore(ctx);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{RawInput, ViewportCommand::*, ViewportId};

    #[test]
    fn win32_restores_before_entry_and_remaximizes_after_exit() {
        for maximized in [true, false] {
            let ctx = Context::default();
            let mut mode = PlaybackWindow::default();
            let mut pass = |native: bool, desired: bool| {
                let mut input = RawInput::default();
                let viewport = input.viewports.get_mut(&ViewportId::ROOT).unwrap();
                viewport.maximized = Some(maximized && !native);
                viewport.fullscreen = Some(native);
                let out = ctx.run(input, |ctx| {
                    mode.sync(ctx);
                    mode.change(ctx, desired, true);
                    assert_eq!(mode.fullscreen, desired);
                });
                out.viewport_output[&ViewportId::ROOT].commands.clone()
            };
            let enter = pass(false, true);
            if maximized {
                assert!(matches!(
                    enter.as_slice(),
                    [Maximized(false), Fullscreen(true)]
                ));
            } else {
                assert!(matches!(enter.as_slice(), [Fullscreen(true)]));
            }
            assert!(pass(false, true).is_empty());
            assert!(pass(true, true).is_empty());
            let leave = pass(true, false);
            if maximized {
                assert!(matches!(
                    leave.as_slice(),
                    [Fullscreen(false), Maximized(true)]
                ));
            } else {
                assert!(matches!(leave.as_slice(), [Fullscreen(false)]));
            }
            assert!(pass(false, false).is_empty());
        }
    }
}
