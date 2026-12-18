use crate::{
    model::Media,
    ui::{edge, icon, lines, paint_line, Icon, Palette},
};
use eframe::egui::*;
use std::time::{Duration, Instant};

pub struct Toast {
    pub message: String,
    pub detail: String,
    pub started: Instant,
    symbol: Icon,
    warning: bool,
}
impl Toast {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            detail: String::new(),
            started: Instant::now(),
            symbol: Icon::Check,
            warning: false,
        }
    }
    pub fn action(message: &str, detail: &str, symbol: Icon) -> Self {
        Self {
            symbol,
            detail: detail.to_owned(),
            ..Self::new(message)
        }
    }
    pub fn error(message: impl Into<String>) -> Self {
        Self {
            symbol: Icon::Alert,
            warning: true,
            ..Self::new(message)
        }
    }
    pub fn for_media(message: &str, media: &Media, fa: bool, symbol: Icon) -> Self {
        Self::action(message, media.display_title(fa), symbol)
    }
    pub fn show(&self, ctx: &Context, p: Palette, fa: bool) -> bool {
        let age = self.started.elapsed().as_secs_f32();
        let ttl = if self.warning { 5. } else { 3.4 };
        if age >= ttl {
            return false;
        }
        let alpha = ((ttl - age) / 0.24).clamp(0., 1.);
        let width = (ctx.screen_rect().width() - 40.).clamp(240., 430.);
        let painter = ctx.layer_painter(LayerId::background());
        let title = lines(&painter, &self.message, width - 116., 16., 2);
        let message_h = title.len().max(1) as f32 * 25.;
        let detail_h = if self.detail.is_empty() { 0. } else { 24. };
        let height = (message_h + detail_h + 30.).max(70.);
        let mut close = false;
        let tint = if self.warning {
            if ctx.style().visuals.dark_mode {
                Color32::from_rgb(255, 144, 141)
            } else {
                Color32::from_rgb(183, 54, 67)
            }
        } else {
            p.accent
        };
        // Explicit geometry avoids inheriting a narrow wrap width from a source row.
        Area::new(Id::new("notice"))
            .anchor(Align2::CENTER_BOTTOM, vec2(0., -27. + (1. - alpha) * 7.))
            .default_size(vec2(width, height))
            .movable(false)
            .order(Order::Foreground)
            .show(ctx, |ui| {
                ui.set_opacity(alpha);
                let (r, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
                let paint = ui.painter();
                paint.add(
                    Shadow {
                        offset: [0, 6],
                        blur: 25,
                        spread: 1,
                        color: Color32::from_black_alpha(85),
                    }
                    .as_shape(r, 19),
                );
                paint.rect_filled(r, 19, p.raised);
                paint.rect_stroke(
                    r,
                    19,
                    Stroke::new(1_f32, p.line.lerp_to_gamma(tint, 0.2)),
                    StrokeKind::Inside,
                );
                let c = pos2(r.right() - 37., r.center().y - 1.);
                paint.circle_filled(c, 21., p.raised.lerp_to_gamma(tint, 0.13));
                icon(paint, c, 23., tint, self.symbol);
                let first = r.center().y - (message_h + detail_h) / 2. - 1.;
                let row = |y: f32| {
                    Rect::from_min_max(pos2(r.left() + 46., y), pos2(r.right() - 71., y + 25.))
                };
                for (i, s) in title.iter().enumerate() {
                    paint_line(
                        paint,
                        row(first + i as f32 * 25.),
                        s,
                        16.,
                        true,
                        p.text,
                        edge(true),
                    );
                }
                if !self.detail.is_empty() {
                    paint_line(
                        paint,
                        row(first + message_h),
                        &self.detail,
                        14.,
                        false,
                        p.muted,
                        edge(true),
                    );
                }
                let x = pos2(r.left() + 24., r.center().y - 1.);
                let dismiss = ui
                    .interact(
                        Rect::from_center_size(x, vec2(32., 32.)),
                        ui.id().with("close"),
                        Sense::click(),
                    )
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .on_hover_text(crate::rtl::visual(if fa { "بستن" } else { "Dismiss" }));
                if dismiss.hovered() {
                    paint.circle_filled(x, 15., p.surface);
                }
                icon(paint, x, 16., p.muted, Icon::Close);
                close = dismiss.clicked();
                let start = pos2(r.right() - 19., r.bottom() - 4.);
                paint.line_segment(
                    [start, start - vec2((width - 38.) * (1. - age / ttl), 0.)],
                    Stroke::new(2_f32, tint),
                );
            });
        ctx.request_repaint_after(Duration::from_millis(32));
        !close
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::{install_appearance, palette};

    #[test]
    fn rtl_confirmation_keeps_a_full_line_and_can_be_dismissed() {
        let ctx = Context::default();
        install_appearance(&ctx);
        let toast = Toast::action("لینک کپی شد", "Frisco King · قسمت ۱", Icon::Copy);
        let mut visible = true;
        let pos = pos2(219., 493.);
        for (frame, pressed) in [None, None, None, Some(true), Some(false)]
            .into_iter()
            .enumerate()
        {
            let mut events = vec![];
            if let Some(pressed) = pressed {
                events.push(Event::PointerMoved(pos));
                events.push(Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                });
            }
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(820., 560.))),
                events,
                ..Default::default()
            };
            let output = ctx.run(input, |ctx| {
                visible = toast.show(ctx, palette(false), true);
            });
            if frame == 2 {
                let rows = output
                    .shapes
                    .iter()
                    .filter_map(|s| match &s.shape {
                        Shape::Text(t) => Some(t),
                        _ => None,
                    })
                    .collect::<Vec<_>>();
                assert_eq!(
                    rows.len(),
                    2,
                    "{:?}",
                    rows.iter().map(|t| t.galley.text()).collect::<Vec<_>>()
                );
                assert_eq!(rows[0].galley.text(), crate::rtl::content(&toast.message));
                assert_eq!(rows[1].galley.text(), crate::rtl::content(&toast.detail));
                assert_eq!(rows[0].galley.rows.len(), 1);
                let right = |row: &epaint::TextShape| row.pos.x + row.galley.size().x;
                assert!((right(rows[0]) - right(rows[1])).abs() < 1.);
            }
        }
        assert!(!visible);
    }
}
