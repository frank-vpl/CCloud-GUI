use crate::rtl::visual;
use eframe::egui::*;

#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: Color32,
    pub side: Color32,
    pub surface: Color32,
    pub raised: Color32,
    pub line: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub on_accent: Color32,
}
pub fn palette(light: bool) -> Palette {
    let c = Color32::from_rgb;
    if light {
        Palette {
            bg: c(243, 246, 248),
            side: c(252, 253, 254),
            surface: c(255, 255, 255),
            raised: c(229, 236, 239),
            line: c(212, 222, 226),
            text: c(21, 37, 46),
            muted: c(82, 104, 114),
            accent: c(0, 116, 90),
            on_accent: Color32::WHITE,
        }
    } else {
        Palette {
            bg: c(9, 12, 19),
            side: c(14, 18, 28),
            surface: c(21, 27, 40),
            raised: c(30, 39, 55),
            line: c(42, 55, 70),
            text: c(238, 244, 249),
            muted: c(162, 175, 197),
            accent: c(75, 227, 192),
            on_accent: c(8, 34, 28),
        }
    }
}
pub fn install_fonts(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert(
        "Vazirmatn".into(),
        std::sync::Arc::new(FontData::from_static(include_bytes!(
            "../assets/Vazirmatn-Regular.ttf"
        ))),
    );
    fonts
        .families
        .entry(FontFamily::Proportional)
        .or_default()
        .insert(0, "Vazirmatn".into());
    fonts.font_data.insert(
        "VazirBold".into(),
        std::sync::Arc::new(FontData::from_static(include_bytes!(
            "../assets/Vazirmatn-Bold.ttf"
        ))),
    );
    let mut headline = fonts.families[&FontFamily::Proportional].clone();
    headline.insert(0, "VazirBold".into());
    fonts
        .families
        .insert(FontFamily::Name("Display".into()), headline);
    ctx.set_fonts(fonts);
}
/// eframe supplies the OS theme in the first RawInput, after app creation.
/// Prepare both slots before that pass, including the named display family.
pub fn install_appearance(ctx: &Context) {
    install_fonts(ctx);
    ctx.set_style_of(Theme::Dark, app_style(false));
    ctx.set_style_of(Theme::Light, app_style(true));
}
pub fn apply_theme(ctx: &Context, saved: crate::model::Theme) -> bool {
    let choice = match saved {
        crate::model::Theme::Light => ThemePreference::Light,
        crate::model::Theme::Dark => ThemePreference::Dark,
        crate::model::Theme::System => ThemePreference::System,
    };
    if ctx.options(|opt| opt.theme_preference != choice) {
        ctx.set_theme(choice);
    }
    ctx.theme() == Theme::Light
}
fn app_style(light: bool) -> Style {
    let p = palette(light);
    let mut s = Style::default();
    s.visuals = if light {
        Visuals::light()
    } else {
        Visuals::dark()
    };
    s.visuals.panel_fill = p.bg;
    s.visuals.window_fill = p.surface;
    s.visuals.extreme_bg_color = p.side;
    s.visuals.faint_bg_color = p.raised;
    s.visuals.override_text_color = Some(p.text);
    s.visuals.selection.bg_fill = p.accent;
    s.visuals.selection.stroke = Stroke::new(1.0_f32, p.on_accent);
    s.visuals.window_corner_radius = CornerRadius::same(16);
    s.visuals.widgets.inactive.bg_fill = p.surface;
    s.visuals.widgets.inactive.weak_bg_fill = p.surface;
    s.visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.line);
    s.visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.text);
    s.visuals.widgets.hovered.bg_fill = p.raised;
    s.visuals.widgets.hovered.weak_bg_fill = p.raised;
    s.visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.accent);
    s.visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, p.text);
    s.visuals.widgets.active.bg_fill = p.accent;
    s.visuals.widgets.active.weak_bg_fill = p.raised;
    s.visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, p.text);
    s.visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.line);
    s.visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.muted);
    s.visuals.widgets.open.bg_fill = p.raised;
    s.visuals.widgets.open.weak_bg_fill = p.raised;
    for w in [
        &mut s.visuals.widgets.inactive,
        &mut s.visuals.widgets.hovered,
        &mut s.visuals.widgets.active,
        &mut s.visuals.widgets.open,
    ] {
        w.corner_radius = CornerRadius::same(9);
    }
    s.spacing.item_spacing = vec2(10., 10.);
    s.spacing.button_padding = vec2(13., 9.);
    s.spacing.interact_size.y = 34.;
    s.spacing.slider_width = 180.;
    s.text_styles
        .insert(TextStyle::Body, FontId::proportional(15.));
    s.text_styles.insert(TextStyle::Button, font(15., true));
    s.text_styles.insert(TextStyle::Heading, font(28., true));
    s.text_styles
        .insert(TextStyle::Small, FontId::proportional(12.));
    s
}
pub fn rich(s: &str, size: f32, color: Color32) -> RichText {
    RichText::new(visual(s)).size(size).color(color)
}
pub fn label(ui: &mut Ui, s: &str, size: f32, c: Color32) {
    ui.label(rich(s, size, c));
}

pub fn button(ui: &mut Ui, s: &str, p: Palette, primary: bool) -> Response {
    ui.add(
        Button::new(display(s, 15., if primary { p.on_accent } else { p.text }))
            .fill(if primary { p.accent } else { p.surface })
            .stroke(Stroke::new(
                1.0_f32,
                if primary { p.accent } else { p.line },
            ))
            .corner_radius(13),
    )
}
pub fn panel(p: Palette) -> Frame {
    Frame::new()
        .fill(p.surface)
        .stroke(Stroke::new(1.0_f32, p.line))
        .corner_radius(16)
        .inner_margin(16)
}
pub fn crop_uv(texture: &TextureHandle, size: Vec2) -> Rect {
    let a = texture.size_vec2();
    let scale = (size.x / a.x).max(size.y / a.y);
    let w = (size.x / (a.x * scale)).clamp(0., 1.);
    let h = (size.y / (a.y * scale)).clamp(0., 1.);
    Rect::from_center_size(pos2(0.5, 0.5), vec2(w, h))
}
pub fn picture(ui: &mut Ui, r: Rect, t: Option<&TextureHandle>, p: Palette, radius: u8) {
    ui.painter().rect_filled(r, radius, p.raised);
    if let Some(t) = t {
        let uv = crop_uv(t, r.size());
        Image::new((t.id(), r.size()))
            .fit_to_exact_size(r.size())
            .maintain_aspect_ratio(false)
            .uv(uv)
            .corner_radius(radius)
            .paint_at(ui, r);
    } else {
        icon(ui.painter(), r.center(), 24., p.muted, Icon::Movie);
        // A low-contrast geometric placeholder, never a fake poster.
    }
}
pub fn direction(fa: bool) -> Layout {
    Layout::top_down(if fa { Align::Max } else { Align::Min })
}
pub fn edge(fa: bool) -> Align2 {
    if fa {
        Align2::RIGHT_CENTER
    } else {
        Align2::LEFT_CENTER
    }
}
pub fn opposite(fa: bool) -> Layout {
    if fa {
        Layout::left_to_right(Align::Center)
    } else {
        Layout::right_to_left(Align::Center)
    }
}
pub fn font(size: f32, bold: bool) -> FontId {
    if bold {
        FontId::new(size, FontFamily::Name("Display".into()))
    } else {
        FontId::proportional(size)
    }
}
pub fn display(text: &str, size: f32, c: Color32) -> RichText {
    RichText::new(visual(text)).font(font(size, true)).color(c)
}
pub fn paint_line(
    p: &Painter,
    area: Rect,
    text: &str,
    size: f32,
    bold: bool,
    c: Color32,
    align: Align2,
) {
    let font = font(size, bold);
    let layout = |s: &str| {
        let display = if align == Align2::RIGHT_CENTER {
            crate::rtl::content(s)
        } else {
            visual(s)
        };
        p.layout_no_wrap(display, font.clone(), c)
    };
    let mut galley = layout(text);
    if galley.size().x > area.width() {
        let mut chars: Vec<char> = text.chars().take(256).collect();
        while !chars.is_empty() {
            chars.pop();
            let mut line = chars.iter().collect::<String>();
            line.push('…');
            galley = layout(&line);
            if galley.size().x <= area.width() {
                break;
            }
        }
    }
    let pos = align.align_size_within_rect(galley.size(), area).min;
    p.with_clip_rect(p.clip_rect().intersect(area))
        .galley(pos, galley, c);
}
pub fn text_fit(p: &Painter, r: Rect, s: &str, size: f32, color: Color32, align: Align2) {
    paint_line(p, r, s, size, false, color, align)
}
// Wrap logical words first. Reorder each resulting line independently so that
// the first sentence stays at the top, including when it contains Latin names.
pub fn lines(p: &Painter, text: &str, width: f32, size: f32, limit: usize) -> Vec<String> {
    let mut out = Vec::new();
    let measure = |s: &str| {
        p.layout_no_wrap(visual(s), FontId::proportional(size), Color32::WHITE)
            .size()
            .x
    };
    for para in text.lines().filter(|s| !s.trim().is_empty()) {
        let mut line = String::new();
        for word in para.split_whitespace() {
            let candidate = if line.is_empty() {
                word.into()
            } else {
                format!("{line} {word}")
            };
            if !line.is_empty() && measure(&candidate) > width {
                out.push(std::mem::take(&mut line));
                if out.len() == limit {
                    out.last_mut().unwrap().push('…');
                    return out;
                }
                line = word.to_owned();
            } else {
                line = candidate;
            }
        }
        if !line.is_empty() {
            out.push(line);
        }
        if out.len() >= limit {
            break;
        }
    }
    out
}
pub fn paragraph(ui: &mut Ui, s: &str, size: f32, c: Color32, fa: bool) {
    let w = ui.available_width().max(10.);
    let rows = lines(ui.painter(), s, w, size, 250);
    let h = (size * 1.85).ceil();
    let (r, _) = ui.allocate_exact_size(vec2(w, h * rows.len() as f32), Sense::hover());
    for (i, line) in rows.iter().enumerate() {
        let row = Rect::from_min_size(r.min + vec2(0., i as f32 * h), vec2(w, h));
        paint_line(ui.painter(), row, line, size, false, c, edge(fa));
    }
}
pub fn search_box(
    ui: &mut Ui,
    value: &mut String,
    hint: &str,
    width: f32,
    fa: bool,
    p: Palette,
) -> Response {
    let (r, _) = ui.allocate_exact_size(vec2(width, 42.), Sense::hover());
    let id = ui.next_auto_id().with("searchtext");
    let highlight = ui.memory(|m| m.has_focus(id));
    ui.painter().rect_filled(r, 21, p.surface);
    ui.painter().rect_stroke(
        r,
        21,
        Stroke::new(1.0_f32, if highlight { p.accent } else { p.line }),
        StrokeKind::Inside,
    );
    icon(
        ui.painter(),
        pos2(
            if fa { r.right() - 23. } else { r.left() + 23. },
            r.center().y,
        ),
        19.,
        if highlight { p.accent } else { p.muted },
        Icon::Search,
    );
    let inner = if fa {
        Rect::from_min_max(r.min + vec2(14., 0.), r.max - vec2(42., 0.))
    } else {
        Rect::from_min_max(r.min + vec2(42., 0.), r.max - vec2(14., 0.))
    };
    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(inner)
            .layout(Layout::left_to_right(Align::Center)),
    );
    let mut shape = |ui: &Ui, s: &str, _w: f32| {
        ui.painter()
            .layout_no_wrap(visual(s), FontId::proportional(15.), p.text)
    };
    let output = TextEdit::singleline(value)
        .id(id)
        .frame(false)
        .char_limit(180)
        .desired_width(inner.width())
        .margin(vec2(0., 0.))
        .layouter(&mut shape)
        .hint_text(visual(hint))
        .horizontal_align(if fa { Align::Max } else { Align::Min })
        .vertical_align(Align::Center)
        .show(&mut child);
    let resp = output.response;
    // The source buffer is always logical Unicode. For RTL text, present the
    // caret and selection in visual coordinates without reversing the query.
    let rtl = value
        .chars()
        .find(|c| c.is_alphabetic())
        .is_some_and(|c| matches!(c, '\u{0600}'..='\u{08ff}'));
    if rtl && resp.has_focus() {
        use eframe::egui::text::{CCursor, CCursorRange};
        let mut state = output.state;
        let n = value.chars().count();
        let mut range = state
            .cursor
            .char_range()
            .unwrap_or(CCursorRange::one(CCursor::new(n)));
        let galley = output.galley;
        let mut origin = pos2(
            if fa {
                inner.right() - galley.size().x
            } else {
                inner.left()
            },
            inner.center().y - galley.size().y / 2.,
        );
        let pos = |k: usize| {
            galley
                .pos_from_cursor(&galley.from_ccursor(CCursor::new(n.saturating_sub(k))))
                .left()
        };
        origin.x = origin.x.clamp(
            inner.left() - pos(range.primary.index),
            inner.right() - pos(range.primary.index),
        );
        if resp.clicked() || resp.dragged() {
            let index = |xy: Pos2| {
                CCursor::new(n.saturating_sub(galley.cursor_from_pos(xy - origin).ccursor.index))
            };
            if let Some(p) = resp.interact_pointer_pos() {
                let end = index(p);
                let start = if resp.dragged() {
                    ui.input(|i| i.pointer.press_origin())
                        .map(index)
                        .unwrap_or(end)
                } else {
                    end
                };
                range = CCursorRange::two(start, end);
                state.cursor.set_char_range(Some(range));
                state.store(ui.ctx(), id);
            }
        }
        let paint = ui.painter().with_clip_rect(inner.intersect(ui.clip_rect()));
        paint.rect_filled(inner, 0, p.surface);
        let a = origin.x + pos(range.primary.index);
        let b = origin.x + pos(range.secondary.index);
        if (a - b).abs() > 0.1 {
            paint.rect_filled(
                Rect::from_min_max(
                    pos2(a.min(b), inner.center().y - 11.),
                    pos2(a.max(b), inner.center().y + 11.),
                ),
                3,
                p.raised,
            );
        }
        paint.galley(origin, galley, p.text);
        paint.line_segment(
            [
                pos2(a, inner.center().y - 10.),
                pos2(a, inner.center().y + 10.),
            ],
            Stroke::new(1.4_f32, p.accent),
        );
    }
    resp
}
#[derive(Clone, Copy)]
pub enum Icon {
    Pause,
    Folder,
    Trash,
    Retry,
    Check,
    Alert,
    File,
    Timer,
    Home,
    Movie,
    Series,
    Globe,
    Heart,
    Copy,
    History,
    Download,
    Settings,
    Search,
    Play,
    Close,
    Minus,
    Square,
    Volume,
}
pub fn icon(p: &Painter, c: Pos2, size: f32, col: Color32, k: Icon) {
    let s = size / 24.;
    let point = |x: f32, y: f32| c + vec2((x - 12.) * s, (y - 12.) * s);
    let stroke = Stroke::new(1.7 * s, col);
    let line = |pts: &[(f32, f32)]| {
        p.add(Shape::line(
            pts.iter().map(|&(x, y)| point(x, y)).collect(),
            stroke,
        ));
    };
    let rect = |x: f32, y: f32, w: f32, h: f32, r: u8| {
        p.rect_stroke(
            Rect::from_min_max(point(x, y), point(x + w, y + h)),
            r,
            stroke,
            StrokeKind::Inside,
        );
    };
    match k {
        Icon::Pause => {
            rect(6., 4., 4., 16., 1);
            rect(14., 4., 4., 16., 1);
        }
        Icon::Folder => line(&[
            (2., 7.),
            (2., 5.),
            (4., 4.),
            (9., 4.),
            (12., 7.),
            (20., 7.),
            (22., 9.),
            (22., 18.),
            (20., 20.),
            (4., 20.),
            (2., 18.),
            (2., 7.),
            (9., 7.),
        ]),
        Icon::Trash => {
            line(&[(3., 6.), (21., 6.)]);
            line(&[(9., 6.), (9., 3.), (15., 3.), (15., 6.)]);
            line(&[
                (5., 6.),
                (6., 20.),
                (8., 21.),
                (16., 21.),
                (18., 20.),
                (19., 6.),
            ]);
            line(&[(10., 10.), (10., 17.)]);
            line(&[(14., 10.), (14., 17.)]);
        }
        Icon::Retry => {
            line(&[(3., 4.), (3., 10.), (9., 10.)]);
            line(&[
                (3., 10.),
                (6., 5.),
                (10., 3.),
                (15., 3.),
                (19., 6.),
                (21., 11.),
                (20., 16.),
                (16., 20.),
                (11., 21.),
                (6., 19.),
                (4., 16.),
            ]);
        }
        Icon::Check => line(&[(4., 12.), (10., 18.), (20., 6.)]),
        Icon::Alert => {
            p.circle_stroke(c, 9. * s, stroke);
            line(&[(12., 7.), (12., 13.)]);
            p.circle_filled(point(12., 16.5), s, col);
        }
        Icon::File => {
            rect(2., 4., 20., 16., 3);
            line(&[(10., 9.), (15., 12.), (10., 15.), (10., 9.)]);
        }
        Icon::Timer => {
            p.circle_stroke(point(12., 13.), 8. * s, stroke);
            line(&[(12., 13.), (15., 9.)]);
            line(&[(10., 2.), (14., 2.)]);
        }
        Icon::Home => {
            line(&[(3., 11.), (12., 3.), (21., 11.)]);
            line(&[
                (5., 10.),
                (5., 21.),
                (10., 21.),
                (10., 15.),
                (14., 15.),
                (14., 21.),
                (19., 21.),
                (19., 10.),
            ]);
        }
        Icon::Movie => {
            rect(3., 5., 18., 14., 2);
            line(&[(7., 5.), (7., 19.)]);
            line(&[(17., 5.), (17., 19.)]);
            line(&[(3., 10.), (7., 10.)]);
            line(&[(3., 14.), (7., 14.)]);
            line(&[(17., 10.), (21., 10.)]);
            line(&[(17., 14.), (21., 14.)]);
        }
        Icon::Series => {
            rect(3., 5., 18., 13., 2);
            line(&[(8., 21.), (16., 21.)]);
            line(&[(12., 18.), (12., 21.)]);
        }
        Icon::Globe => {
            p.circle_stroke(c, 9. * s, stroke);
            line(&[(3., 12.), (21., 12.)]);
            line(&[
                (12., 3.),
                (8., 7.),
                (7., 12.),
                (8., 17.),
                (12., 21.),
                (16., 17.),
                (17., 12.),
                (16., 7.),
                (12., 3.),
            ]);
        }
        Icon::Copy => {
            rect(8., 8., 13., 13., 3);
            line(&[
                (15., 5.),
                (15., 4.),
                (14., 3.),
                (5., 3.),
                (3., 5.),
                (3., 14.),
                (4., 15.),
                (5., 15.),
            ]);
        }
        Icon::Heart => line(&[
            (12., 21.),
            (4., 13.),
            (3., 8.),
            (6., 4.),
            (10., 4.),
            (12., 7.),
            (14., 4.),
            (18., 4.),
            (21., 8.),
            (20., 13.),
            (12., 21.),
        ]),
        Icon::History => {
            p.circle_stroke(c, 9. * s, stroke);
            line(&[(12., 6.), (12., 12.), (16., 15.)]);
        }
        Icon::Download => {
            line(&[(12., 3.), (12., 15.), (7., 10.)]);
            line(&[(12., 15.), (17., 10.)]);
            line(&[(4., 16.), (4., 21.), (20., 21.), (20., 16.)]);
        }
        Icon::Settings => {
            p.circle_stroke(c, 4. * s, stroke);
            p.circle_stroke(c, 8. * s, stroke);
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::TAU / 8.;
                let v = vec2(a.cos(), a.sin());
                p.line_segment([c + v * 8. * s, c + v * 10. * s], stroke);
            }
        }
        Icon::Search => {
            p.circle_stroke(point(10., 10.), 6. * s, stroke);
            line(&[(14.5, 14.5), (21., 21.)]);
        }
        Icon::Play => {
            p.add(Shape::convex_polygon(
                vec![point(8., 4.), point(8., 20.), point(21., 12.)],
                col,
                Stroke::NONE,
            ));
        }
        Icon::Close => {
            line(&[(6., 6.), (18., 18.)]);
            line(&[(18., 6.), (6., 18.)]);
        }
        Icon::Minus => line(&[(5., 12.), (19., 12.)]),
        Icon::Square => rect(5., 5., 14., 14., 1),
        Icon::Volume => {
            line(&[
                (3., 9.),
                (7., 9.),
                (12., 4.),
                (12., 20.),
                (7., 15.),
                (3., 15.),
                (3., 9.),
            ]);
            line(&[(16., 8.), (18., 12.), (16., 16.)]);
            line(&[(19., 5.), (22., 12.), (19., 19.)]);
        }
    }
}
pub fn icon_button(ui: &mut Ui, k: Icon, tooltip: &str, p: Palette) -> Response {
    let (r, res) = ui.allocate_exact_size(vec2(36., 36.), Sense::click());
    if res.hovered() {
        ui.painter().rect_filled(r, 8, p.raised);
    }
    icon(
        ui.painter(),
        r.center(),
        19.,
        if res.hovered() { p.accent } else { p.muted },
        k,
    );
    res.on_hover_text(visual(tooltip))
}
