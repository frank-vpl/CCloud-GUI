// Full-bleed playback surface. No player controls participate in video sizing.
use crate::{
    app::clock,
    model::{PlayItem, Preferences},
    playback_window::PlaybackWindow,
    player::{subtitle_hex, Command as Cmd, Snapshot},
    rtl::visual,
    ui::{direction, edge, font, icon, paint_line, Icon},
};
use eframe::egui::*;
use std::time::Duration;
const WHITE: Color32 = Color32::WHITE;
const MINT: Color32 = Color32::from_rgb(73, 235, 207);
const DIM: Color32 = Color32::from_rgb(190, 201, 218);
const GLASS: Color32 = Color32::from_rgba_premultiplied(15, 21, 32, 247);

#[derive(Default, Clone, Copy, PartialEq, Eq, Debug)]
enum Panel {
    #[default]
    Closed,
    Speed,
    Audio,
    Subtitles,
    Video,
    Episodes,
}
#[derive(Default)]
pub struct Hud {
    panel: Panel,
    last_motion: Option<f64>,
    seek: Option<f64>,
    last_volume: f64,
    single_click: Option<f64>,
    color_mixer: bool,
    fill: bool,
    looping: bool,
    audio_delay: f64,
    subtitle_delay: f64,
    zoom: f64,
    aspect: usize,
}
#[derive(Default)]
pub struct Actions {
    pub finish: bool,
    pub switch: Option<usize>,
    pub quality: Option<usize>,
    pub commands: Vec<Cmd>,
    pub save: bool,
}
impl Actions {
    fn send(&mut self, c: Cmd) {
        self.commands.push(c);
    }
    fn set(&mut self, k: &str, v: impl ToString) {
        self.send(Cmd::Set(k.into(), v.to_string()));
    }
}
pub struct View<'a> {
    pub snapshot: &'a Snapshot,
    pub queue: &'a [PlayItem],
    pub index: usize,
    pub texture: Option<&'a TextureHandle>,
    pub prefs: &'a mut Preferences,
    pub window: &'a mut PlaybackWindow,
}
fn box_at(center: Pos2, w: f32, h: f32) -> Rect {
    Rect::from_center_size(center, vec2(w, h))
}
fn tint(p: &Painter, r: Rect, top: u8, bottom: u8) {
    let mut m = Mesh::default();
    for (point, opacity) in [
        (r.left_top(), top),
        (r.right_top(), top),
        (r.right_bottom(), bottom),
        (r.left_bottom(), bottom),
    ] {
        m.colored_vertex(point, Color32::from_black_alpha(opacity));
    }
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    p.add(Shape::mesh(m));
}
fn video_rect(r: Rect, source: Vec2, fill: bool) -> Rect {
    // Round-off from the integer software target must not leave a one-pixel seam.
    if (source.x * r.height() / r.width() - source.y).abs() <= 0.51 {
        return r;
    }
    let ratio = r.size() / source;
    Rect::from_center_size(
        r.center(),
        source
            * if fill {
                ratio.x.max(ratio.y)
            } else {
                ratio.x.min(ratio.y)
            },
    )
}
#[derive(Clone, Copy)]
enum Symbol {
    Play,
    Pause,
    Skip(f32),
    Volume(bool),
    Full(bool),
    Captions,
    Audio,
    Settings,
    Next,
    Queue,
    Back(bool),
    Close,
}
fn glyph(p: &Painter, c: Pos2, s: f32, sym: Symbol, col: Color32) {
    let k = s / 24.;
    let st = Stroke::new(1.7 * k, col);
    let at = |x: f32, y: f32| c + vec2(x, y) * k;
    let line = |pts: &[(f32, f32)]| {
        p.add(Shape::line(
            pts.iter().map(|(x, y)| at(*x, *y)).collect(),
            st,
        ));
    };
    let triangle = |a, b, d| {
        p.add(Shape::convex_polygon(vec![a, b, d], col, Stroke::NONE));
    };
    match sym {
        Symbol::Play => triangle(at(-6., -9.), at(9., 0.), at(-6., 9.)),
        Symbol::Pause => {
            for x in [-4.6, 4.6] {
                p.rect_filled(box_at(at(x, 0.), 4.6 * k, 17. * k), 1, col);
            }
        }
        Symbol::Next => {
            triangle(at(-7., -8.), at(5., 0.), at(-7., 8.));
            line(&[(7., -8.), (7., 8.)]);
        }
        Symbol::Volume(false) => icon(p, c, s, col, Icon::Volume),
        Symbol::Volume(true) => {
            line(&[
                (-10., -3.),
                (-6., -3.),
                (-1., -8.),
                (-1., 8.),
                (-6., 3.),
                (-10., 3.),
                (-10., -3.),
            ]);
            line(&[(3., -3.), (10., 4.)]);
            line(&[(3., 4.), (10., -3.)]);
        }
        Symbol::Back(rtl) => {
            let d = if rtl { 1. } else { -1. };
            line(&[(-9. * d, 0.), (9. * d, 0.)]);
            line(&[(d, -8.), (9. * d, 0.), (d, 8.)]);
        }
        Symbol::Close => icon(p, c, s, col, Icon::Close),
        Symbol::Settings => icon(p, c, s, col, Icon::Settings),
        Symbol::Skip(d) => {
            let pts: Vec<_> = (0..=40)
                .map(|i| {
                    let a = -1.52 - i as f32 * 5.45 / 40.;
                    at(d * 9. * a.cos(), 1. + 9. * a.sin())
                })
                .collect();
            p.add(Shape::line(pts, st));
            line(&[(-2.7 * d, -11.), (0.7 * d, -8.), (-2.7 * d, -5.)]);
            p.text(
                at(0., 1.4),
                Align2::CENTER_CENTER,
                "10",
                font(8.7 * k, true),
                col,
            );
        }
        Symbol::Full(full) => {
            for x in [-1., 1.] {
                for y in [-1., 1.] {
                    let (a, b) = if full { (4., 9.) } else { (9., 4.) };
                    line(&[(x * b, y * a), (x * a, y * a), (x * a, y * b)]);
                }
            }
        }
        Symbol::Captions => {
            line(&[
                (-9., -8.),
                (9., -8.),
                (10., -7.),
                (10., 5.),
                (9., 6.),
                (-1., 6.),
                (-6., 10.),
                (-6., 6.),
                (-9., 6.),
                (-10., 5.),
                (-10., -7.),
                (-9., -8.),
            ]);
            line(&[(-6., -3.), (2., -3.)]);
            line(&[(-6., 1.), (-2., 1.)]);
            line(&[(0., 1.), (6., 1.)]);
        }
        Symbol::Audio => {
            for (x, h) in [(-9., 3.), (-4.5, 6.), (0., 10.), (4.5, 5.), (9., 2.)] {
                line(&[(x, -h), (x, h)]);
            }
        }
        Symbol::Queue => {
            p.rect_stroke(
                box_at(at(2., -2.), 16. * k, 13. * k),
                2,
                st,
                StrokeKind::Inside,
            );
            line(&[(-10., -5.), (-10., 9.), (6., 9.)]);
            triangle(at(0., -5.), at(5., -2.), at(0., 1.));
        }
    }
}
fn hit(ui: &mut Ui, r: Rect, id: &str) -> Response {
    ui.interact(r, ui.id().with(id), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand)
}
fn tool(ui: &mut Ui, c: Pos2, w: f32, id: &str, sym: Symbol, active: bool) -> bool {
    let r = box_at(c, w, 44.);
    let res = hit(ui, r, id);
    if res.hovered() || active {
        ui.painter()
            .rect_filled(r, 22, Color32::from_white_alpha(30));
    }
    glyph(
        ui.painter(),
        c,
        if w >= 49. { 31. } else { 26. },
        sym,
        if active || res.hovered() { MINT } else { WHITE },
    );
    res.on_hover_text(visual(id)).clicked()
}
fn bar(
    ui: &mut Ui,
    r: Rect,
    id: &str,
    value: f64,
    cache: f64,
    total: f64,
    timeline: bool,
) -> (Option<f64>, bool) {
    let resp = ui
        .interact(r, ui.id().with(id), Sense::click_and_drag())
        .on_hover_cursor(CursorIcon::PointingHand);
    let p = ui.painter();
    let hot = resp.hovered() || resp.dragged();
    let width = if hot { 6. } else { 4. };
    let track = box_at(r.center(), r.width(), width);
    let left = r.left();
    let y = r.center().y;
    let x = |v: f64| left + r.width() * (v / total.max(0.1)).clamp(0., 1.) as f32;
    let selected = resp
        .interact_pointer_pos()
        .map(|pos| ((pos.x - left) / r.width()).clamp(0., 1.) as f64 * total);
    let point = x(selected.unwrap_or(value));
    p.rect_filled(track, 3, Color32::from_white_alpha(65));
    if cache > 0. {
        p.rect_filled(
            Rect::from_min_max(track.min, pos2(x(value + cache), track.bottom())),
            3,
            Color32::from_white_alpha(90),
        );
    }
    p.rect_filled(
        Rect::from_min_max(track.min, pos2(point, track.bottom())),
        3,
        if timeline { MINT } else { WHITE },
    );
    if hot || timeline {
        p.circle_filled(
            pos2(point, y),
            if hot { 7.5 } else { 5.5 },
            if timeline { MINT } else { WHITE },
        );
    }
    if timeline && hot && total > 0. {
        if let Some(pos) = ui.input(|i| i.pointer.hover_pos()) {
            let sec = ((pos.x - left) / r.width()).clamp(0., 1.) as f64 * total;
            let tip = box_at(
                pos2(x(sec).clamp(left + 43., r.right() - 43.), y - 33.),
                86.,
                32.,
            );
            p.rect_filled(tip, 8, GLASS);
            p.text(
                tip.center(),
                Align2::CENTER_CENTER,
                clock(sec),
                font(14., true),
                WHITE,
            );
        }
    }
    let change = if total > 0. && (resp.dragged() || resp.clicked() || resp.drag_stopped()) {
        selected
    } else {
        None
    };
    (change, resp.drag_stopped() || resp.clicked())
}
impl Hud {
    pub fn reset(&mut self) {
        self.seek = None;
        self.panel = Panel::Closed;
        self.single_click = None;
        self.last_motion = None;
    }
    fn toggle(&mut self, panel: Panel) {
        self.panel = if self.panel == panel {
            Panel::Closed
        } else {
            panel
        };
        self.single_click = None;
    }
    fn toggle_fill(&mut self, out: &mut Actions) {
        self.fill = !self.fill;
        out.set("panscan", u8::from(self.fill));
    }
    fn mute(&mut self, vol: f64, out: &mut Actions) {
        if vol > 0. {
            self.last_volume = vol;
            out.send(Cmd::Volume(0.));
        } else {
            out.send(Cmd::Volume(if self.last_volume > 0. {
                self.last_volume
            } else {
                75.
            }));
        }
    }
    pub fn show(&mut self, ui: &mut Ui, mut view: View<'_>) -> Actions {
        let mut out = Actions::default();
        let s = view.snapshot;
        let fa = view.prefs.persian;
        let t = |a: &'static str, b: &'static str| if fa { a } else { b };
        let item = &view.queue[view.index];
        // Fullscreen owns every pixel, including the former sidebar and taskbar strip.
        let r = if view.window.fullscreen {
            ui.ctx().screen_rect()
        } else {
            ui.max_rect()
        };
        ui.set_clip_rect(r);
        ui.painter().rect_filled(r, 0, Color32::BLACK);
        if let Some(tex) = view.texture {
            let frame = video_rect(r, tex.size_vec2(), self.fill);
            ui.painter().image(
                tex.id(),
                frame,
                Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                WHITE,
            );
        }
        let now = ui.input(|i| i.time);
        let activity = ui.input(|i| {
            i.pointer.delta() != Vec2::ZERO
                || i.pointer.any_down()
                || i.events
                    .iter()
                    .any(|e| matches!(e, Event::Key { .. } | Event::MouseWheel { .. }))
        });
        let wait = s.loading || s.error.is_some() || s.ended || view.texture.is_none();
        let fixed = wait || s.paused || self.panel != Panel::Closed || self.seek.is_some();
        if activity || fixed || self.last_motion.is_none() {
            self.last_motion = Some(now);
        }
        let age = now - self.last_motion.unwrap_or(now);
        let alpha = ((2.85 - age) / 0.28).clamp(0., 1.) as f32;
        let compact = r.width() < 1024. || r.height() < 610.;
        let pad = if compact {
            22.
        } else {
            (r.width() * 0.033).clamp(32., 74.)
        };
        let left = r.left() + pad;
        let right = r.right() - pad;
        let y = r.bottom() - if compact { 41. } else { 58. };
        let seek_y = y - if compact { 42. } else { 53. };
        let top = r.top() + if compact { 38. } else { 57. };
        let in_panel = self.panel != Panel::Closed;
        let canvas = ui.interact(r, ui.id().with("cinema-surface"), Sense::click());
        if canvas.clicked() && in_panel {
            self.panel = Panel::Closed;
            self.single_click = None;
        } else if canvas.double_clicked() {
            self.single_click = None;
            view.window.toggle(ui.ctx());
        } else if canvas.clicked() && !wait {
            self.single_click = Some(now);
        }
        if let Some(time) = self.single_click {
            if now - time > 0.30 {
                out.send(Cmd::Toggle);
                self.single_click = None;
            } else {
                ui.ctx().request_repaint_after(Duration::from_millis(32));
            }
        }
        let mut toggle_screen = false;
        ui.input(|i| {
            if i.key_pressed(Key::Space) && !wait {
                out.send(Cmd::Toggle);
            }
            if i.key_pressed(Key::ArrowLeft) {
                out.send(Cmd::Skip(-10.));
            }
            if i.key_pressed(Key::ArrowRight) {
                out.send(Cmd::Skip(10.));
            }
            if i.key_pressed(Key::ArrowUp) {
                out.send(Cmd::Volume((s.volume + 5.).min(100.)));
            }
            if i.key_pressed(Key::ArrowDown) {
                out.send(Cmd::Volume((s.volume - 5.).max(0.)));
            }
            if i.key_pressed(Key::Z) && !i.modifiers.command {
                self.toggle_fill(&mut out);
            }
            if i.key_pressed(Key::M) {
                self.mute(s.volume, &mut out);
            }
            if i.key_pressed(Key::C) {
                self.toggle(Panel::Subtitles);
            }
            if (i.key_pressed(Key::F) || i.key_pressed(Key::F11)) && !i.modifiers.command {
                toggle_screen = true;
            }
            if i.key_pressed(Key::Escape) {
                if self.panel != Panel::Closed {
                    self.panel = Panel::Closed;
                } else if view.window.fullscreen {
                    toggle_screen = true;
                } else {
                    out.finish = true;
                }
            }
        });
        if toggle_screen {
            view.window.toggle(ui.ctx());
        }
        if alpha <= 0. {
            ui.ctx().set_cursor_icon(CursorIcon::None);
            return out;
        }
        if age > 2.5 {
            ui.ctx().request_repaint();
        }
        ui.set_opacity(alpha);
        let p = ui.painter().clone();
        tint(
            &p,
            Rect::from_min_max(r.min, pos2(r.right(), top + 110.)),
            186,
            0,
        );
        tint(
            &p,
            Rect::from_min_max(pos2(r.left(), seek_y - 132.), r.max),
            0,
            227,
        );
        let backx = if fa { right - 16. } else { left + 16. };
        if tool(
            ui,
            pos2(backx, top),
            48.,
            t("بازگشت", "Back"),
            Symbol::Back(fa),
            false,
        ) {
            out.finish = true;
        }
        let title = item
            .media
            .as_ref()
            .filter(|m| !m.series())
            .map(|m| m.display_title(fa))
            .unwrap_or(&item.title);
        let title_area = Rect::from_min_max(
            pos2(if fa { left + 145. } else { left + 56. }, top - 24.),
            pos2(if fa { right - 56. } else { right - 145. }, top + 24.),
        );
        paint_line(
            &p,
            title_area,
            title,
            if compact { 20. } else { 26. },
            true,
            WHITE,
            edge(fa),
        );
        let logo = pos2(if fa { left } else { right - 94. }, top);
        p.rect_filled(box_at(logo + vec2(2., 0.), 4., 22.), 2, MINT);
        p.text(
            logo + vec2(14., 0.),
            Align2::LEFT_CENTER,
            "CCloud",
            font(20., true),
            WHITE,
        );
        if wait {
            if s.error.is_some() || s.ended {
                let b = box_at(r.center(), r.width().min(560.) - 48., 142.);
                p.rect_filled(b, 22, GLASS);
                let mut child = ui.new_child(UiBuilder::new().max_rect(b.shrink(16.)));
                child.vertical_centered(|ui| {
                    ui.label(
                        RichText::new(visual(
                            s.error
                                .as_deref()
                                .unwrap_or(t("پخش تمام شد", "Playback finished")),
                        ))
                        .font(font(16., false))
                        .color(WHITE),
                    );
                    ui.add_space(12.);
                    let txt = if s.ended {
                        t("پخش دوباره", "Replay")
                    } else {
                        t("تلاش مجدد", "Retry")
                    };
                    if ui
                        .add(
                            Button::new(RichText::new(visual(txt)).color(Color32::BLACK))
                                .fill(MINT)
                                .corner_radius(18)
                                .min_size(vec2(134., 38.)),
                        )
                        .clicked()
                    {
                        if s.ended {
                            out.send(Cmd::Load(item.location().unwrap_or_default(), 0.));
                        } else {
                            out.switch = Some(view.index);
                        }
                    }
                });
            } else {
                ui.put(
                    box_at(r.center(), 48., 48.),
                    Spinner::new().size(42.).color(MINT),
                );
            }
        } else if s.paused && !in_panel {
            let c = r.center();
            let play = hit(ui, box_at(c, 86., 86.), "resume-video");
            p.circle_filled(c, 43., Color32::from_black_alpha(154));
            p.circle_stroke(c, 43., Stroke::new(1.5_f32, Color32::from_white_alpha(120)));
            glyph(
                &p,
                c + vec2(2., 0.),
                43.,
                Symbol::Play,
                if play.hovered() { MINT } else { WHITE },
            );
            if play.clicked() {
                out.send(Cmd::Pause(false));
            }
        }
        let line = box_at(pos2(r.center().x, seek_y), right - left, 24.);
        let position = self.seek.unwrap_or(s.pos);
        let (drag, commit) = bar(ui, line, "scrub", position, s.cache, s.duration, true);
        if let Some(value) = drag {
            self.seek = Some(value);
        }
        if commit {
            if let Some(value) = self.seek.take() {
                out.send(Cmd::Seek(value));
            }
        }
        let time = if s.duration > 0. {
            format!("{}   /   {}", clock(position), clock(s.duration))
        } else {
            clock(position)
        };
        p.text(
            pos2(left, seek_y - 24.),
            Align2::LEFT_CENTER,
            time,
            font(if compact { 13. } else { 16. }, true),
            WHITE,
        );
        if let Some(src) = item.sources.get(item.source_index) {
            paint_line(
                &p,
                box_at(pos2(right - 115., seek_y - 24.), 230., 25.),
                &src.label(),
                14.,
                false,
                DIM,
                Align2::RIGHT_CENTER,
            );
        }
        let step = if compact { 44. } else { 54. };
        let loc = |n: f32| pos2(left + 16. + n * step, y);
        if tool(
            ui,
            loc(0.),
            step - 2.,
            t("پخش یا مکث", "Play or pause"),
            if s.paused {
                Symbol::Play
            } else {
                Symbol::Pause
            },
            false,
        ) {
            if s.ended {
                out.send(Cmd::Load(item.location().unwrap_or_default(), 0.));
            } else if s.ready {
                out.send(Cmd::Toggle);
            }
        }
        for (i, dir, id) in [
            (1., -1., t("۱۰ ثانیه عقب", "Back 10 seconds")),
            (2., 1., t("۱۰ ثانیه جلو", "Forward 10 seconds")),
        ] {
            if tool(ui, loc(i), step - 2., id, Symbol::Skip(dir), false) {
                out.send(Cmd::Skip(dir as f64 * 10.));
            }
        }
        if tool(
            ui,
            loc(3.),
            step - 2.,
            t("قطع یا وصل صدا", "Mute"),
            Symbol::Volume(s.volume <= 0.),
            false,
        ) {
            self.mute(s.volume, &mut out);
        }
        let vol_w = if compact { 72. } else { 101. };
        let volume_area = box_at(loc(3.) + vec2(step * 0.52 + vol_w / 2., 0.), vol_w, 32.);
        if let (Some(vol), _) = bar(ui, volume_area, "volume", s.volume, 0., 100., false) {
            out.set("mute", "no");
            out.send(Cmd::Volume(vol));
        }
        let at = |n: f32| pos2(right - 16. - step * n, y);
        if tool(
            ui,
            at(0.),
            step - 2.,
            if view.window.fullscreen {
                t("خروج از تمام‌صفحه", "Exit fullscreen")
            } else {
                t("تمام‌صفحه", "Fullscreen")
            },
            Symbol::Full(view.window.fullscreen),
            false,
        ) {
            view.window.toggle(ui.ctx());
        }
        for (n, id, sym, panel) in [
            (
                1.,
                t("تصویر و کیفیت", "Video and quality"),
                Symbol::Settings,
                Panel::Video,
            ),
            (
                2.,
                t("زیرنویس و رنگ", "Subtitles and color"),
                Symbol::Captions,
                Panel::Subtitles,
            ),
            (3., t("صدا", "Audio"), Symbol::Audio, Panel::Audio),
        ] {
            if tool(ui, at(n), step - 2., id, sym, self.panel == panel) {
                self.toggle(panel);
            }
        }
        let speed = box_at(at(4.) - vec2(12., 0.), 66., 34.);
        let res = hit(ui, speed, "speed");
        let active = res.hovered() || self.panel == Panel::Speed;
        p.rect_filled(
            speed,
            17,
            Color32::from_white_alpha(if active { 48 } else { 19 }),
        );
        p.rect_stroke(
            speed,
            17,
            Stroke::new(1.0_f32, Color32::from_white_alpha(65)),
            StrokeKind::Inside,
        );
        p.text(
            speed.center(),
            Align2::CENTER_CENTER,
            format!("{}×", s.speed),
            font(16., true),
            if active { MINT } else { WHITE },
        );
        if res
            .on_hover_text(visual(t("سرعت پخش", "Playback speed")))
            .clicked()
        {
            self.toggle(Panel::Speed);
        }
        if view.queue.len() > 1 {
            if tool(
                ui,
                at(5.) - vec2(26., 0.),
                step - 2.,
                t("قسمت‌ها", "Episodes"),
                Symbol::Queue,
                self.panel == Panel::Episodes,
            ) {
                self.toggle(Panel::Episodes);
            }
            if view.index + 1 < view.queue.len()
                && tool(
                    ui,
                    at(6.) - vec2(26., 0.),
                    step - 2.,
                    t("قسمت بعد", "Next episode"),
                    Symbol::Next,
                    false,
                )
            {
                out.switch = Some(view.index + 1);
            }
        }
        if let Some(msg) = &s.notice {
            paint_line(
                &p,
                box_at(pos2(r.center().x, top + 55.), r.width() - 2. * pad, 32.),
                msg,
                15.,
                false,
                WHITE,
                Align2::CENTER_CENTER,
            );
        }
        if self.panel != Panel::Closed {
            let b = Rect::from_min_max(
                pos2(right - 368., (seek_y - 478.).max(top + 28.)),
                pos2(right, seek_y - 48.),
            );
            // Panel clicks must never toggle the video underneath.
            ui.interact(b, ui.id().with("options.background"), Sense::click());
            self.options(ui, b, &mut view, &mut out);
        }
        out
    }
    fn options(&mut self, ui: &mut Ui, b: Rect, v: &mut View<'_>, out: &mut Actions) {
        let fa = v.prefs.persian;
        let t = |a: &'static str, b: &'static str| if fa { a } else { b };
        let s = v.snapshot;
        let p = ui.painter().clone();
        p.rect_filled(b, 20, GLASS);
        p.rect_stroke(
            b,
            20,
            Stroke::new(1.0_f32, Color32::from_white_alpha(48)),
            StrokeKind::Inside,
        );
        let title = match self.panel {
            Panel::Audio => t("صدا", "Audio"),
            Panel::Subtitles => t("زیرنویس", "Subtitles"),
            Panel::Speed => t("سرعت پخش", "Playback speed"),
            Panel::Video => t("تصویر و کیفیت", "Video & quality"),
            Panel::Episodes => t("قسمت‌ها", "Episodes"),
            Panel::Closed => return,
        };
        let y = b.top() + 31.;
        paint_line(
            &p,
            box_at(pos2(b.center().x, y), b.width() - 44., 36.),
            title,
            21.,
            true,
            WHITE,
            edge(fa),
        );
        if tool(
            ui,
            pos2(if fa { b.left() + 28. } else { b.right() - 28. }, y),
            36.,
            t("بستن", "Close"),
            Symbol::Close,
            false,
        ) {
            self.panel = Panel::Closed;
            return;
        }
        let inner = Rect::from_min_max(b.min + vec2(17., 62.), b.max - vec2(17., 16.));
        let mut menu = ui.new_child(
            UiBuilder::new()
                .id_salt(("controls", self.panel as usize))
                .max_rect(inner)
                .layout(direction(fa)),
        );
        menu.set_clip_rect(inner);
        menu.visuals_mut().override_text_color = Some(WHITE);
        menu.visuals_mut().selection.bg_fill = MINT;
        menu.spacing_mut().item_spacing = vec2(6., 5.);
        let ui = &mut menu;
        ScrollArea::vertical()
            .id_salt("control-list")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                match self.panel {
                    Panel::Subtitles => {
                        let before = v.prefs.subtitle_color;
                        let chosen = &mut v.prefs.subtitle_color;
                        let preview = slot(ui, 48.);
                        ui.painter()
                            .rect_filled(preview, 10, Color32::from_rgb(4, 8, 14));
                        paint_line(
                            ui.painter(),
                            preview.shrink(5.),
                            t("نمونهٔ رنگ زیرنویس", "Subtitle preview"),
                            (18. * v.prefs.subtitle_scale as f32).clamp(13., 24.),
                            true,
                            Color32::from_rgb(chosen[0], chosen[1], chosen[2]),
                            Align2::CENTER_CENTER,
                        );
                        let swatches = [
                            [255, 255, 255],
                            [255, 222, 70],
                            [91, 235, 206],
                            [94, 205, 255],
                            [176, 154, 255],
                            [255, 137, 180],
                            [255, 151, 72],
                            [161, 243, 116],
                        ];
                        let strip = slot(ui, 44.);
                        for (n, rgb) in swatches.iter().enumerate() {
                            let c = pos2(
                                strip.left() + strip.width() * (n as f32 + 0.5) / 8.,
                                strip.center().y,
                            );
                            let res = hit(ui, box_at(c, 36., 39.), &format!("color{n}"));
                            ui.painter().circle_filled(
                                c,
                                12.5,
                                Color32::from_rgb(rgb[0], rgb[1], rgb[2]),
                            );
                            if *chosen == *rgb || res.hovered() {
                                ui.painter()
                                    .circle_stroke(c, 16., Stroke::new(1.7_f32, WHITE));
                            }
                            if res.clicked() {
                                *chosen = *rgb;
                            }
                        }
                        if row(
                            ui,
                            &format!(
                                "{}   {}",
                                t("رنگ دلخواه", "Custom color"),
                                subtitle_hex(*chosen).trim_start_matches('#')
                            ),
                            self.color_mixer,
                            fa,
                        ) {
                            self.color_mixer = !self.color_mixer;
                        }
                        if self.color_mixer {
                            for (n, channel) in ["R", "G", "B"].iter().enumerate() {
                                let r = slot(ui, 26.);
                                ui.painter().text(
                                    r.left_center() + vec2(10., 0.),
                                    Align2::LEFT_CENTER,
                                    *channel,
                                    font(14., true),
                                    DIM,
                                );
                                ui.painter().text(
                                    r.right_center() - vec2(6., 0.),
                                    Align2::RIGHT_CENTER,
                                    chosen[n].to_string(),
                                    font(14., false),
                                    WHITE,
                                );
                                if let (Some(q), _) = bar(
                                    ui,
                                    box_at(r.center() - vec2(7., 0.), r.width() - 91., 24.),
                                    channel,
                                    chosen[n] as f64,
                                    0.,
                                    255.,
                                    false,
                                ) {
                                    chosen[n] = q.round() as u8;
                                }
                            }
                        }
                        if *chosen != before {
                            out.set("sub-color", subtitle_hex(*chosen));
                            out.save = true;
                        }
                        if stepper(
                            ui,
                            t("اندازه", "Size"),
                            &mut v.prefs.subtitle_scale,
                            0.1,
                            0.5..=2.5,
                            "×",
                            fa,
                        ) {
                            out.set("sub-scale", v.prefs.subtitle_scale);
                            out.save = true;
                        }
                        if stepper(
                            ui,
                            t("زمان‌بندی", "Timing"),
                            &mut self.subtitle_delay,
                            0.2,
                            -90.0..=90.0,
                            "s",
                            fa,
                        ) {
                            out.set("sub-delay", self.subtitle_delay);
                        }
                        if row(
                            ui,
                            t("افزودن فایل زیرنویس", "Load subtitle file"),
                            false,
                            fa,
                        ) {
                            if let Some(path) = tinyfiledialogs::open_file_dialog(
                                "Subtitle file",
                                "",
                                Some((&["*.srt", "*.ass", "*.ssa", "*.vtt", "*.sub"], "Subtitles")),
                            ) {
                                out.send(Cmd::Subtitle(path));
                                self.panel = Panel::Closed;
                            }
                        }
                        let tracks = || s.tracks.iter().filter(|tr| tr.kind == "sub");
                        if row(ui, t("خاموش", "Off"), !tracks().any(|tr| tr.selected), fa) {
                            out.set("sid", "no");
                        }
                        for tr in tracks() {
                            if row(ui, &format!("{}   {}", tr.id, tr.title), tr.selected, fa) {
                                out.set("sid", &tr.id);
                            }
                        }
                        if row(
                            ui,
                            t("بازنشانی تنظیمات زیرنویس", "Reset subtitle settings"),
                            false,
                            fa,
                        ) {
                            *chosen = [255; 3];
                            v.prefs.subtitle_scale = 1.;
                            self.subtitle_delay = 0.;
                            out.set("sub-color", "#FFFFFF");
                            out.set("sub-scale", 1);
                            out.set("sub-delay", 0);
                            out.save = true;
                        }
                    }
                    Panel::Audio => {
                        if stepper(
                            ui,
                            t("تأخیر صدا", "Audio delay"),
                            &mut self.audio_delay,
                            0.1,
                            -15.0..=15.0,
                            "s",
                            fa,
                        ) {
                            out.set("audio-delay", self.audio_delay);
                        }
                        if row(ui, t("بازنشانی تأخیر", "Reset timing"), false, fa) {
                            self.audio_delay = 0.;
                            out.set("audio-delay", 0);
                        }
                        for tr in s.tracks.iter().filter(|tr| tr.kind == "audio") {
                            if row(ui, &format!("{}   {}", tr.id, tr.title), tr.selected, fa) {
                                out.set("aid", &tr.id);
                                self.panel = Panel::Closed;
                            }
                        }
                        caption(ui, &s.audio, fa);
                    }
                    Panel::Speed => {
                        for speed in [0.5, 0.75, 1., 1.25, 1.5, 1.75, 2., 2.5, 3.] {
                            if row(ui, &format!("{speed}×"), (s.speed - speed).abs() < 0.01, fa) {
                                out.send(Cmd::Speed(speed));
                                self.panel = Panel::Closed;
                            }
                        }
                    }
                    Panel::Episodes => {
                        for (i, it) in v.queue.iter().enumerate() {
                            if row(ui, &it.title, i == v.index, fa) {
                                out.switch = Some(i);
                                self.panel = Panel::Closed;
                            }
                        }
                    }
                    Panel::Video => {
                        let item = &v.queue[v.index];
                        for (i, src) in item.sources.iter().enumerate() {
                            if src.valid()
                                && row(ui, &src.label(), i == item.source_index, fa)
                                && i != item.source_index
                            {
                                out.quality = Some(i);
                                self.panel = Panel::Closed;
                            }
                        }
                        if row(ui, t("پر کردن صفحه", "Fill screen"), self.fill, fa) {
                            self.toggle_fill(out);
                        }
                        if stepper(
                            ui,
                            t("بزرگ‌نمایی", "Zoom"),
                            &mut self.zoom,
                            0.1,
                            -1.0..=3.0,
                            "",
                            fa,
                        ) {
                            out.set("video-zoom", self.zoom);
                        }
                        for (n, (name, value)) in [
                            (t("نسبت اصلی", "Original aspect"), "no"),
                            ("16:9", "16:9"),
                            ("4:3", "4:3"),
                        ]
                        .iter()
                        .enumerate()
                        {
                            if row(ui, name, self.aspect == n, fa) {
                                self.aspect = n;
                                out.set("video-aspect-override", value);
                            }
                        }
                        if row(ui, t("تکرار فایل", "Repeat file"), self.looping, fa) {
                            self.looping = !self.looping;
                            out.set("loop-file", if self.looping { "inf" } else { "no" });
                        }
                        if row(ui, t("ذخیرهٔ تصویر", "Save video frame"), false, fa) {
                            if let Some(path) = tinyfiledialogs::save_file_dialog(
                                "Save screenshot",
                                "ccloud-frame.png",
                            ) {
                                out.send(Cmd::Screenshot(path));
                            }
                        }
                        caption(ui, &s.video, fa);
                        caption(ui, &format!("Buffer   {:.1} s", s.cache), false);
                    }
                    Panel::Closed => {}
                }
            });
    }
}
fn slot(ui: &mut Ui, h: f32) -> Rect {
    ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover())
        .0
}
fn caption(ui: &mut Ui, label: &str, fa: bool) {
    let r = slot(ui, 30.);
    paint_line(ui.painter(), r.shrink(4.), label, 13., false, DIM, edge(fa));
}
fn row(ui: &mut Ui, label: &str, selected: bool, fa: bool) -> bool {
    let (r, response) = ui.allocate_exact_size(vec2(ui.available_width(), 36.), Sense::click());
    let p = ui.painter();
    if selected || response.hovered() {
        p.rect_filled(
            r,
            9,
            if selected {
                Color32::from_rgb(23, 61, 62)
            } else {
                Color32::from_white_alpha(22)
            },
        );
    }
    if selected {
        p.circle_filled(
            pos2(
                if fa { r.left() + 17. } else { r.right() - 17. },
                r.center().y,
            ),
            4.,
            MINT,
        );
    }
    let text = box_at(
        r.center() + vec2(if fa { 8. } else { -8. }, 0.),
        r.width() - 42.,
        r.height(),
    );
    paint_line(
        p,
        text,
        label,
        15.,
        selected,
        if selected { MINT } else { WHITE },
        edge(fa),
    );
    response.on_hover_cursor(CursorIcon::PointingHand).clicked()
}
fn stepper(
    ui: &mut Ui,
    name: &str,
    val: &mut f64,
    delta: f64,
    range: std::ops::RangeInclusive<f64>,
    unit: &str,
    fa: bool,
) -> bool {
    let r = slot(ui, 38.);
    let y = r.center().y;
    let x = if fa { r.left() + 74. } else { r.right() - 74. };
    let txt = box_at(
        pos2(if fa { r.right() - 86. } else { r.left() + 86. }, y),
        144.,
        34.,
    );
    paint_line(ui.painter(), txt, name, 15., false, WHITE, edge(fa));
    ui.painter().text(
        pos2(x, y),
        Align2::CENTER_CENTER,
        format!("{:.1}{unit}", *val),
        font(14., true),
        MINT,
    );
    for (d, s) in [(-1., "−"), (1., "+")] {
        let c = pos2(x + 52. * d, y);
        let res = hit(ui, box_at(c, 36., 36.), &format!("{name}{s}"));
        ui.painter().circle_filled(
            c,
            15.,
            Color32::from_white_alpha(if res.hovered() { 65 } else { 24 }),
        );
        ui.painter()
            .text(c, Align2::CENTER_CENTER, s, font(20., false), WHITE);
        if res.clicked() {
            *val = (((*val + delta * d as f64) * 10.).round() / 10.)
                .clamp(*range.start(), *range.end());
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        model::{Library, Source},
        player::Track,
    };
    #[test]
    fn fits_without_reserving_toolbar_space() {
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(1920., 1080.));
        assert_eq!(video_rect(screen, vec2(1280., 720.), false), screen);
        let wide = vec2(2560., 1080.);
        assert_eq!(video_rect(screen, wide, false).width(), screen.width());
        assert_eq!(video_rect(screen, wide, true).height(), screen.height());
    }
    #[test]
    fn preserves_legacy_preferences_and_color() {
        let mut old: Library = serde_json::from_str(r#"{"preferences":{"volume":40.0}}"#).unwrap();
        assert_eq!(old.preferences.subtitle_color, [255; 3]);
        assert_eq!(old.preferences.volume, 40.);
        old.preferences.subtitle_color = [255, 222, 70];
        let saved: Library = serde_json::from_str(&serde_json::to_string(&old).unwrap()).unwrap();
        assert_eq!(subtitle_hex(saved.preferences.subtitle_color), "#FFDE46");
        let example: Library =
            serde_json::from_str(include_str!("../docs/settings.example.json")).unwrap();
        assert_eq!(
            serde_json::to_value(example.preferences).unwrap(),
            serde_json::to_value(Preferences::default()).unwrap()
        );
    }
    #[test]
    fn player_overlays() {
        let ctx = Context::default();
        crate::ui::install_fonts(&ctx);
        let mut hud = Hud::default();
        let mut prefs = Preferences {
            subtitle_color: [255, 222, 70],
            ..Default::default()
        };
        let mut fs = PlaybackWindow::default();
        fs.fullscreen = true;
        let queue = [PlayItem {
            title: "گشت روح".into(),
            sources: vec![Source {
                quality: "1080p".into(),
                kind: "".into(),
                ..Default::default()
            }],
            ..Default::default()
        }];
        let s = Snapshot {
            ready: true,
            loading: false,
            volume: 62.,
            pos: 1387.,
            duration: 6006.,
            cache: 178.,
            tracks: vec![Track {
                kind: "sub".into(),
                title: "فارسی".into(),
                id: "1".into(),
                selected: true,
            }],
            ..Default::default()
        };
        let root = std::env::var_os("CCLOUD_PREVIEW_DATA").map(std::path::PathBuf::from);
        let cover = if let Some(dir) = &root {
            let frame = image::open(dir.join("hero-full.jpg"))
                .unwrap()
                .resize_to_fill(1440, 810, image::imageops::FilterType::Triangle)
                .into_rgba8();
            ColorImage::from_rgba_unmultiplied([1440, 810], &frame)
        } else {
            ColorImage::new([16, 9], Color32::DARK_GRAY)
        };
        let tex = ctx.load_texture("mock-video", cover, TextureOptions::LINEAR);
        let mut renderer = crate::qa::Renderer::default();
        let mut time = 0.;
        let mut run = |hud: &mut Hud,
                       prefs: &mut Preferences,
                       fs: &mut PlaybackWindow,
                       w: usize,
                       h: usize,
                       events: Vec<Event>,
                       name: &str,
                       dt: f64| {
            time += dt;
            let mut action = Actions::default();
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(w as f32, h as f32))),
                time: Some(time),
                events,
                ..Default::default()
            };
            let output = ctx.run(input, |ctx| {
                CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
                    action = hud.show(
                        ui,
                        View {
                            snapshot: &s,
                            queue: &queue,
                            index: 0,
                            texture: Some(&tex),
                            prefs,
                            window: fs,
                        },
                    );
                });
            });
            assert!(!output.shapes.is_empty());
            if let Some(dir) = &root {
                if !name.is_empty() {
                    renderer
                        .render(&ctx, output, w, h)
                        .save(dir.join(format!("{name}-preview.png")))
                        .unwrap();
                }
            }
            action
        };
        run(
            &mut hud,
            &mut prefs,
            &mut fs,
            1440,
            810,
            vec![],
            "player",
            0.01,
        );
        hud.panel = Panel::Subtitles;
        run(
            &mut hud,
            &mut prefs,
            &mut fs,
            1440,
            810,
            vec![],
            "subtitle",
            0.01,
        );
        run(
            &mut hud,
            &mut prefs,
            &mut fs,
            860,
            580,
            vec![],
            "small-player",
            0.01,
        );
        let point = pos2(591., 207.);
        let click = |pressed| Event::PointerButton {
            pos: point,
            button: PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        run(
            &mut hud,
            &mut prefs,
            &mut fs,
            860,
            580,
            vec![Event::PointerMoved(point), click(true)],
            "",
            0.02,
        );
        let change = run(
            &mut hud,
            &mut prefs,
            &mut fs,
            860,
            580,
            vec![click(false)],
            "",
            0.03,
        );
        assert!(change.save, "picker click must persist");
        assert!(change
            .commands
            .iter()
            .any(|cmd| matches!(cmd,Cmd::Set(k,_) if k=="sub-color")));
        let esc = || Event::Key {
            key: Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Default::default(),
        };
        run(
            &mut hud,
            &mut prefs,
            &mut fs,
            860,
            580,
            vec![esc()],
            "",
            0.01,
        );
        assert!(fs.fullscreen);
        assert_eq!(hud.panel, Panel::Closed);
        run(
            &mut hud,
            &mut prefs,
            &mut fs,
            860,
            580,
            vec![esc()],
            "",
            0.01,
        );
        assert!(!fs.fullscreen);
        let key = |key| Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        let toggle = run(
            &mut hud,
            &mut prefs,
            &mut fs,
            860,
            580,
            vec![key(Key::F11), key(Key::Z)],
            "",
            0.02,
        );
        assert!(fs.fullscreen && hud.fill);
        assert!(toggle
            .commands
            .iter()
            .any(|c| matches!(c, Cmd::Set(k, v) if k == "panscan" && v == "1")));
        for panel in [Panel::Speed, Panel::Video, Panel::Audio, Panel::Episodes] {
            hud.panel = panel;
            run(&mut hud, &mut prefs, &mut fs, 860, 580, vec![], "", 0.03);
        }
    }
}
