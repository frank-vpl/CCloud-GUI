use crate::model::Theme;
use crate::{
    api::{Api, Data, Query, Response as ApiResponse},
    downloads::{Downloads, Status},
    images::Images,
    model::*,
    player::{Command as Pc, Player},
    rtl::visual,
    ui::*,
};
use eframe::egui::{self, *};
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::mpsc,
    time::{Duration, Instant},
};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Home,
    Movies,
    Series,
    Countries,
    Favorites,
    History,
    Downloads,
    Settings,
    Search,
    Detail,
    Player,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Target {
    HomeMovie,
    HomeSeries,
    List,
    Genres,
    Countries,
    Seasons,
    Update,
}
struct Detail {
    media: Media,
    seasons: Vec<Season>,
    season: usize,
    return_page: Page,
    loading: bool,
    error: Option<String>,
}
struct Playing {
    queue: Vec<PlayItem>,
    index: usize,
    return_page: Page,
    engine: Player,
    texture: Option<TextureHandle>,
    fullscreen: bool,
    hud: crate::cinema::Hud,
    last_save: Instant,
    auto_advanced: bool,
}
pub struct App {
    lib: Library,
    api: Api,
    images: Images,
    downloads: Downloads,
    tx: mpsc::Sender<ApiResponse>,
    rx: mpsc::Receiver<ApiResponse>,
    pending: HashMap<Target, u64>,
    counter: u64,
    page: Page,
    home_movies: Vec<Media>,
    home_series: Vec<Media>,
    items: Vec<Media>,
    countries: Vec<Country>,
    genres: Vec<Genre>,
    country: Option<Country>,
    genre: i64,
    sort: Sort,
    current_page: u32,
    has_more: bool,
    errors: HashMap<Target, String>,
    detail: Option<Detail>,
    playing: Option<Playing>,
    hero_index: usize,
    search: String,
    last_search: String,
    search_changed: Instant,
    country_search: String,
    toast: Option<(String, Instant)>,
    settings_changed: bool,
    light: bool,
    logo: TextureHandle,
    stream_dialog: bool,
    stream_url: String,
    release: Option<(String, String)>,
}
impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        Self::from_context(&cc.egui_ctx, Library::load(), true)
    }
    fn from_context(ctx: &Context, lib: Library, live: bool) -> Self {
        install_fonts(ctx);
        let light = matches!(lib.preferences.theme, Theme::Light);
        style(ctx, palette(light), light);
        let raw = image::load_from_memory(include_bytes!("../assets/logo.png"))
            .unwrap()
            .thumbnail(128, 128)
            .into_rgba8();
        let logo = ctx.load_texture(
            "brand",
            ColorImage::from_rgba_unmultiplied(
                [raw.width() as usize, raw.height() as usize],
                raw.as_raw(),
            ),
            TextureOptions::LINEAR,
        );
        let (tx, rx) = mpsc::channel();
        let api = Api::new(&lib.preferences);
        let mut s = Self {
            lib,
            api,
            images: Images::new(),
            downloads: Downloads::new(),
            tx,
            rx,
            pending: HashMap::new(),
            counter: 0,
            page: Page::Home,
            home_movies: Vec::new(),
            home_series: Vec::new(),
            items: Vec::new(),
            countries: Vec::new(),
            genres: Vec::new(),
            country: None,
            genre: 0,
            sort: Sort::Latest,
            current_page: 0,
            has_more: true,
            errors: HashMap::new(),
            detail: None,
            playing: None,
            hero_index: 0,
            search: String::new(),
            last_search: String::new(),
            search_changed: Instant::now(),
            country_search: String::new(),
            toast: None,
            settings_changed: false,
            light,
            logo,
            stream_dialog: false,
            stream_url: String::new(),
            release: None,
        };
        if live {
            s.home_load(ctx);
            s.req(Target::Genres, Query::Genres, ctx);
        }
        s
    }
    fn tr(&self, fa: &'static str, en: &'static str) -> &'static str {
        if self.lib.preferences.persian {
            fa
        } else {
            en
        }
    }
    fn p(&self) -> Palette {
        palette(self.light)
    }
    fn say(&mut self, s: impl Into<String>) {
        self.toast = Some((s.into(), Instant::now()));
    }
    fn save(&mut self) {
        if let Err(e) = self.lib.save() {
            self.say(format!("Storage: {e}"));
        }
    }
    fn req(&mut self, t: Target, q: Query, ctx: &Context) {
        self.counter = self.counter.wrapping_add(1);
        self.pending.insert(t, self.counter);
        self.errors.remove(&t);
        self.api
            .request(self.counter, q, self.tx.clone(), ctx.clone());
    }
    fn busy(&self, t: Target) -> bool {
        self.pending.contains_key(&t)
    }
    fn home_load(&mut self, ctx: &Context) {
        self.req(
            Target::HomeMovie,
            Query::Movies {
                genre: 0,
                page: 0,
                sort: Sort::Latest,
            },
            ctx,
        );
        self.req(
            Target::HomeSeries,
            Query::Series {
                genre: 0,
                page: 0,
                sort: Sort::Latest,
            },
            ctx,
        );
    }
    fn query(&self) -> Option<Query> {
        match self.page {
            Page::Movies => Some(Query::Movies {
                genre: self.genre,
                page: self.current_page,
                sort: self.sort,
            }),
            Page::Series => Some(Query::Series {
                genre: self.genre,
                page: self.current_page,
                sort: self.sort,
            }),
            Page::Countries => self.country.as_ref().map(|c| Query::Country {
                id: c.id,
                page: self.current_page,
                sort: self.sort,
            }),
            Page::Search => Some(Query::Search(self.search.trim().to_owned()))
                .filter(|_| !self.search.trim().is_empty()),
            _ => None,
        }
    }
    fn refresh_list(&mut self, ctx: &Context) {
        self.pending.remove(&Target::List);
        self.errors.remove(&Target::List);
        self.current_page = 0;
        self.items.clear();
        self.has_more = true;
        if let Some(q) = self.query() {
            self.req(Target::List, q, ctx);
        }
    }
    fn more(&mut self, ctx: &Context) {
        if self.busy(Target::List) || !self.has_more || self.page == Page::Search {
            return;
        }
        self.current_page += 1;
        if let Some(q) = self.query() {
            self.req(Target::List, q, ctx);
        }
    }
    fn navigate(&mut self, page: Page, ctx: &Context) {
        if self.page == Page::Player {
            self.finish_player(ctx);
        }
        if self.page == page {
            return;
        }
        self.page = page;
        self.pending.remove(&Target::List);
        self.current_page = 0;
        self.genre = 0;
        self.sort = Sort::Latest;
        match page {
            Page::Home => {
                if self.home_movies.is_empty() && !self.busy(Target::HomeMovie) {
                    self.home_load(ctx);
                }
            }
            Page::Movies | Page::Series | Page::Search => self.refresh_list(ctx),
            Page::Countries => {
                self.country = None;
                if self.countries.is_empty() && !self.busy(Target::Countries) {
                    self.req(Target::Countries, Query::Countries, ctx);
                }
            }
            _ => {}
        }
    }
    fn poll(&mut self, ctx: &Context) {
        while let Ok(r) = self.rx.try_recv() {
            let target = self
                .pending
                .iter()
                .find_map(|(t, &id)| (id == r.id).then_some(*t));
            let Some(t) = target else {
                continue;
            };
            self.pending.remove(&t);
            match r.result {
                Ok(Data::Media(mut media)) => {
                    let hint = match r.query {
                        Query::Movies { .. } => "movie",
                        Query::Series { .. } => "serie",
                        _ => "",
                    };
                    for m in &mut media {
                        if m.kind.is_empty() {
                            m.kind = hint.into();
                        }
                    }
                    media.retain(|m| {
                        m.id > 0
                            && !m.title.trim().is_empty()
                            && matches!(m.kind.as_str(), "movie" | "serie" | "series")
                    });
                    match t {
                        Target::HomeMovie => self.home_movies = media,
                        Target::HomeSeries => self.home_series = media,
                        Target::List => {
                            let empty = media.is_empty();
                            let before = self.items.len();
                            for m in media {
                                if !self.items.iter().any(|x| x.key() == m.key()) {
                                    self.items.push(m);
                                }
                            }
                            self.has_more = !empty
                                && self.items.len() > before
                                && !matches!(r.query, Query::Search(_));
                        }
                        _ => {}
                    }
                }
                Ok(Data::Countries(c)) => self.countries = c,
                Ok(Data::Genres(g)) => self.genres = g,
                Ok(Data::Seasons(s)) => {
                    if let Some(d) = &mut self.detail {
                        d.seasons = s;
                        d.loading = false;
                        d.error = None;
                    }
                }
                Ok(Data::Update(v)) => self.release = v,
                Err(e) => {
                    if t == Target::Seasons {
                        if let Some(d) = &mut self.detail {
                            d.loading = false;
                            d.error = Some(e.clone());
                        }
                    }
                    self.errors.insert(t, e);
                }
            }
        }
        self.images.tick(ctx);
        let finished = self.downloads.tick(ctx);
        if !finished.is_empty() {
            self.lib.downloads.extend(finished);
            self.save();
            self.say(self.tr("دانلود تمام شد", "Download completed"));
        }
        if self.search != self.last_search
            && self.search_changed.elapsed() >= Duration::from_millis(450)
            && self.page == Page::Search
        {
            self.last_search = self.search.clone();
            self.refresh_list(ctx);
        }
        if let Some(pl) = &mut self.playing {
            if let Some(f) = pl.engine.frame() {
                let image = ColorImage::from_rgba_unmultiplied(f.size, &f.rgba);
                if let Some(t) = &mut pl.texture {
                    t.set(image, TextureOptions::LINEAR);
                } else {
                    pl.texture = Some(ctx.load_texture("video", image, TextureOptions::LINEAR));
                }
            }
            let s = pl.engine.snapshot();
            if pl.last_save.elapsed() >= Duration::from_secs(8) && s.ready && s.pos > 0.0 {
                self.lib.remember(&pl.queue[pl.index], s.pos, s.duration);
                self.lib.preferences.volume = s.volume;
                self.lib.preferences.speed = s.speed;
                let _ = self.lib.save();
                pl.last_save = Instant::now();
            }
            if s.ended && !pl.auto_advanced {
                pl.auto_advanced = true;
                if s.duration > 0.0 {
                    self.lib
                        .remember(&pl.queue[pl.index], s.duration, s.duration);
                    let _ = self.lib.save();
                }
                if self.lib.preferences.autoplay && pl.index + 1 < pl.queue.len() {
                    let index = pl.index + 1;
                    self.play_index(index, ctx);
                }
            }
        }
    }
    fn page_name(&self, page: Page) -> &'static str {
        match page {
            Page::Home => self.tr("خانه", "Discover"),
            Page::Movies => self.tr("فیلم‌ها", "Movies"),
            Page::Series => self.tr("سریال‌ها", "Series"),
            Page::Countries => self.tr("کشورها", "Countries"),
            Page::Favorites => self.tr("علاقه‌مندی‌ها", "Watchlist"),
            Page::History => self.tr("ادامه تماشا", "Continue watching"),
            Page::Downloads => self.tr("دانلودها", "Downloads"),
            Page::Settings => self.tr("تنظیمات", "Settings"),
            Page::Search => self.tr("جست‌وجو", "Search"),
            Page::Detail => self.tr("جزئیات", "Details"),
            Page::Player => self.tr("پلیر", "Player"),
        }
    }
    fn top(&mut self, ctx: &Context) {
        let p = self.p();
        let fa = self.lib.preferences.persian;
        TopBottomPanel::top("window_chrome")
            .exact_height(44.)
            .frame(
                Frame::new()
                    .fill(p.side)
                    .inner_margin(Margin::symmetric(10, 4)),
            )
            .show(ctx, |ui| {
                ui.with_layout(
                    if fa {
                        Layout::right_to_left(Align::Center)
                    } else {
                        Layout::left_to_right(Align::Center)
                    },
                    |ui| {
                        ui.add_space(4.);
                        let (r, drag) = ui.allocate_exact_size(
                            vec2((ui.available_width() - 140.).max(60.), 36.),
                            Sense::click_and_drag(),
                        );
                        let mark = Rect::from_center_size(
                            pos2(
                                if fa { r.right() - 16. } else { r.left() + 16. },
                                r.center().y,
                            ),
                            vec2(27., 27.),
                        );
                        Image::new((self.logo.id(), mark.size())).paint_at(ui, mark);
                        let txt = if fa {
                            Rect::from_min_max(r.min, r.max - vec2(39., 0.))
                        } else {
                            Rect::from_min_max(r.min + vec2(39., 0.), r.max)
                        };
                        paint_line(ui.painter(), txt, "CCloud", 20., true, p.text, edge(fa));
                        if drag.drag_started() {
                            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                        }
                        let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                        if drag.double_clicked() {
                            ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized));
                        }
                        if icon_button(ui, Icon::Minus, self.tr("کوچک کردن", "Minimize"), p)
                            .clicked()
                        {
                            ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
                        }
                        if icon_button(
                            ui,
                            Icon::Square,
                            self.tr("بزرگ‌نمایی", "Maximize / restore"),
                            p,
                        )
                        .clicked()
                        {
                            ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized));
                        }
                        if icon_button(ui, Icon::Close, self.tr("بستن", "Close"), p).clicked() {
                            ctx.send_viewport_cmd(ViewportCommand::Close);
                        }
                    },
                );
            });
    }
    fn nav_row(&mut self, ui: &mut Ui, pg: Page, ic: Icon, ctx: &Context) {
        let p = self.p();
        let fa = self.lib.preferences.persian;
        let selected = self.page == pg
            || (self.page == Page::Detail
                && self.detail.as_ref().is_some_and(|d| d.return_page == pg));
        let (r, res) = ui.allocate_exact_size(vec2(ui.available_width(), 43.), Sense::click());
        let hover = ctx.animate_bool_with_time(res.id, res.hovered(), 0.12);
        let bg = if self.light {
            Color32::from_rgb(214, 244, 236)
        } else {
            Color32::from_rgb(18, 55, 55)
        };
        if selected || hover > 0. {
            ui.painter().rect_filled(
                r,
                13,
                if selected {
                    bg
                } else {
                    p.raised.gamma_multiply(hover)
                },
            );
        }
        let color = if selected {
            p.accent
        } else if res.hovered() {
            p.text
        } else {
            p.muted
        };
        let x = if fa { r.right() - 23. } else { r.left() + 23. };
        icon(ui.painter(), pos2(x, r.center().y), 21., color, ic);
        let area = if fa {
            Rect::from_min_max(r.min + vec2(12., 0.), r.max - vec2(46., 0.))
        } else {
            Rect::from_min_max(r.min + vec2(46., 0.), r.max - vec2(12., 0.))
        };
        paint_line(
            ui.painter(),
            area,
            self.page_name(pg),
            16.,
            selected,
            if selected { p.accent } else { p.text },
            edge(fa),
        );
        if selected {
            ui.painter().circle_filled(
                pos2(
                    if fa { r.left() + 16. } else { r.right() - 16. },
                    r.center().y,
                ),
                3.,
                p.accent,
            );
        }
        if res.on_hover_cursor(CursorIcon::PointingHand).clicked() {
            self.navigate(pg, ctx);
        }
    }
    fn sidebar(&mut self, ctx: &Context) {
        let p = self.p();
        let fa = self.lib.preferences.persian;
        let narrow = ctx.screen_rect().width() < 1060.;
        let side = if fa {
            SidePanel::right("navigation")
        } else {
            SidePanel::left("navigation")
        };
        side.exact_width(if narrow { 179. } else { 214. })
            .resizable(false)
            .frame(Frame::new().fill(p.side).inner_margin(13))
            .show(ctx, |ui| {
                let height = ui.available_height();
                let mut area = ui.new_child(
                    UiBuilder::new()
                        .max_rect(ui.max_rect())
                        .layout(direction(fa)),
                );
                let ui = &mut area;
                ScrollArea::vertical()
                    .id_salt("side_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 5.;
                        ui.add_space(9.);
                        for (pg, ic) in [
                            (Page::Home, Icon::Home),
                            (Page::Movies, Icon::Movie),
                            (Page::Series, Icon::Series),
                            (Page::Countries, Icon::Globe),
                            (Page::Search, Icon::Search),
                        ] {
                            self.nav_row(ui, pg, ic, ctx);
                        }
                        ui.add_space(10.);
                        ui.separator();
                        ui.add_space(9.);
                        let (r, _) =
                            ui.allocate_exact_size(vec2(ui.available_width(), 25.), Sense::hover());
                        text_fit(
                            ui.painter(),
                            r.shrink2(vec2(12., 0.)),
                            self.tr("کتابخانه من", "My library"),
                            14.,
                            p.muted,
                            edge(fa),
                        );
                        for (pg, ic) in [
                            (Page::Favorites, Icon::Heart),
                            (Page::History, Icon::History),
                            (Page::Downloads, Icon::Download),
                        ] {
                            self.nav_row(ui, pg, ic, ctx);
                        }
                        ui.add_space((height - 621.).max(13.));
                        let (r, res) =
                            ui.allocate_exact_size(vec2(ui.available_width(), 44.), Sense::click());
                        ui.painter().rect_filled(
                            r,
                            13,
                            if res.hovered() { p.raised } else { p.surface },
                        );
                        ui.painter().rect_stroke(
                            r,
                            13,
                            Stroke::new(1_f32, p.line),
                            StrokeKind::Inside,
                        );
                        let tx = if narrow {
                            self.tr("فایل یا لینک", "File or URL")
                        } else {
                            self.tr("پخش فایل یا لینک", "File or URL")
                        };
                        let x = if fa { r.right() - 23. } else { r.left() + 23. };
                        icon(
                            ui.painter(),
                            pos2(x, r.center().y),
                            19.,
                            p.accent,
                            Icon::Play,
                        );
                        text_fit(
                            ui.painter(),
                            r.shrink2(vec2(17., 0.))
                                .translate(vec2(if fa { -25. } else { 25. }, 0.)),
                            tx,
                            14.,
                            p.text,
                            edge(fa),
                        );
                        if res.clicked() {
                            self.stream_dialog = true;
                        }
                        self.nav_row(ui, Page::Settings, Icon::Settings, ctx);
                        ui.add_space(7.);
                        ui.separator();
                        ui.add_space(5.);
                        ui.horizontal(|ui| {
                            ui.add_space(9.);
                            label(ui, "by Hossein Pira", 13., p.muted);
                        });
                    });
            });
    }
    fn toolbar(&mut self, ui: &mut Ui, ctx: &Context) {
        let p = self.p();
        let fa = self.lib.preferences.persian;
        ui.horizontal(|ui| {
            let heading = if self.page == Page::Countries {
                self.country
                    .as_ref()
                    .map(|c| c.title.clone())
                    .unwrap_or_else(|| self.page_name(self.page).into())
            } else {
                self.page_name(self.page).into()
            };
            ui.label(display(&heading, 26., p.text));
            ui.with_layout(opposite(fa), |ui| {
                let hint = self.tr("جست‌وجوی فیلم و سریال", "Find a movie or series");
                let r = search_box(
                    ui,
                    &mut self.search,
                    hint,
                    ui.available_width().min(354.),
                    fa,
                    p,
                );
                if ctx.input(|i| i.modifiers.command && i.key_pressed(Key::K)) {
                    r.request_focus();
                }
                if r.changed() {
                    self.search_changed = Instant::now();
                    if self.page != Page::Search {
                        self.page = Page::Search;
                        self.genre = 0;
                        self.sort = Sort::Latest;
                        self.current_page = 0;
                    }
                    self.pending.remove(&Target::List);
                    self.errors.remove(&Target::List);
                    self.items.clear();
                    ctx.request_repaint_after(Duration::from_millis(460));
                }
                if (r.has_focus() || r.lost_focus()) && ui.input(|i| i.key_pressed(Key::Enter)) {
                    self.page = Page::Search;
                    self.last_search = self.search.clone();
                    self.refresh_list(ctx);
                }
            });
        });
        ui.add_space(10.);
    }
    fn error(&mut self, ui: &mut Ui, t: Target, ctx: &Context) {
        let p = self.p();
        if self.busy(t) {
            ui.horizontal(|ui| {
                ui.spinner();
                label(
                    ui,
                    self.tr("در حال دریافت اطلاعات…", "Loading catalog…"),
                    15.,
                    p.muted,
                );
            });
        }
        if let Some(e) = self.errors.get(&t).cloned() {
            panel(p).show(ui, |ui| {
                label(
                    ui,
                    self.tr("اتصال برقرار نشد", "Unable to connect"),
                    19.,
                    p.text,
                );
                if self.lib.preferences.persian {
                    label(
                        ui,
                        "اتصال به سرور را بررسی کنید و دوباره تلاش کنید.",
                        14.,
                        p.muted,
                    );
                } else {
                    label(ui, &e, 13., p.muted);
                }
                if button(ui, self.tr("تلاش دوباره", "Retry"), p, true).clicked() {
                    match t {
                        Target::HomeMovie | Target::HomeSeries => self.home_load(ctx),
                        Target::Countries => self.req(t, Query::Countries, ctx),
                        Target::Genres => self.req(t, Query::Genres, ctx),
                        Target::List => {
                            if let Some(q) = self.query() {
                                self.req(t, q, ctx);
                            }
                        }
                        Target::Seasons => {
                            if let Some(d) = &self.detail {
                                self.req(t, Query::Seasons(d.media.id), ctx);
                            }
                        }
                        Target::Update => self.req(t, Query::Update, ctx),
                    }
                }
            });
        }
    }
    fn open_detail(&mut self, m: Media, ctx: &Context) {
        let back = if self.page == Page::Detail {
            self.detail
                .as_ref()
                .map(|d| d.return_page)
                .unwrap_or(Page::Home)
        } else {
            self.page
        };
        let series = m.series();
        let id = m.id;
        self.detail = Some(Detail {
            media: m,
            seasons: Vec::new(),
            season: 0,
            return_page: back,
            loading: series,
            error: None,
        });
        self.page = Page::Detail;
        if series {
            self.req(Target::Seasons, Query::Seasons(id), ctx);
        }
    }
    fn toggle_favorite(&mut self, m: &Media) {
        self.lib.toggle(m);
        self.save();
    }
    fn card(&mut self, ui: &mut Ui, m: &Media, w: f32, ctx: &Context) {
        let p = self.p();
        let h = w * 1.44;
        let fa = self.lib.preferences.persian;
        let (r, res) = ui.allocate_exact_size(vec2(w, h + 67.), Sense::click());
        let poster = Rect::from_min_size(r.min, vec2(w, h));
        if !ui.is_rect_visible(r) {
            return;
        }
        let t = self.images.texture(m.poster());
        picture(ui, poster, t.as_ref(), p, 12);
        let highlight = ctx.animate_bool_with_time(res.id, res.hovered(), 0.14);
        if highlight > 0. {
            ui.painter().rect_filled(
                poster,
                12,
                Color32::from_black_alpha((80. * highlight) as u8),
            );
            ui.painter().circle_filled(
                poster.center(),
                18. + 6. * highlight,
                p.accent.gamma_multiply(highlight),
            );
            icon(ui.painter(), poster.center(), 23., p.on_accent, Icon::Play);
            ui.painter().rect_stroke(
                poster,
                12,
                Stroke::new(1.5_f32, p.accent),
                StrokeKind::Inside,
            );
        }
        if m.imdb > 0.0 {
            let rate = Rect::from_min_size(poster.min + vec2(8., 8.), vec2(56., 25.));
            ui.painter()
                .rect_filled(rate, 7, Color32::from_rgba_unmultiplied(9, 15, 22, 210));
            text_fit(
                ui.painter(),
                rate,
                &format!("★ {:.1}", m.imdb),
                13.,
                Color32::from_rgb(250, 209, 111),
                Align2::CENTER_CENTER,
            );
        }
        let f = Rect::from_min_size(
            pos2(poster.right() - 36., poster.top() + 5.),
            vec2(30., 30.),
        );
        let fr = ui.interact(f, res.id.with("favorite"), Sense::click());
        ui.painter()
            .rect_filled(f, 8, Color32::from_black_alpha(150));
        icon(
            ui.painter(),
            f.center(),
            18.,
            if self.lib.favorite(m) {
                p.accent
            } else {
                Color32::WHITE
            },
            Icon::Heart,
        );
        if fr.clicked() {
            self.toggle_favorite(m);
        } else if res.clicked() {
            self.open_detail(m.clone(), ctx);
        }
        let title =
            Rect::from_min_size(pos2(r.left() + 1., poster.bottom() + 9.), vec2(w - 2., 25.));

        paint_line(
            ui.painter(),
            title,
            m.display_title(fa),
            17.,
            true,
            p.text,
            edge(fa),
        );
        let meta = Rect::from_min_size(
            pos2(r.left() + 1., poster.bottom() + 36.),
            vec2(w - 2., 22.),
        );
        let year = if m.year > 0 {
            m.year.to_string()
        } else {
            String::new()
        };
        let genre = m
            .genres
            .first()
            .map(|g| g.title.clone())
            .unwrap_or_else(|| {
                if m.series() {
                    self.tr("سریال", "Series").into()
                } else {
                    self.tr("فیلم", "Movie").into()
                }
            });
        text_fit(
            ui.painter(),
            meta,
            &format!("{genre}   ·   {year}"),
            14.,
            p.muted,
            edge(fa),
        );
        res.on_hover_text(visual(&m.title));
    }
    fn grid(&mut self, ui: &mut Ui, items: &[Media], ctx: &Context) {
        let gap = 16.;
        let n = ((ui.available_width() + gap) / (171. + gap))
            .floor()
            .clamp(2., 8.) as usize;
        let w = (ui.available_width() - gap * (n - 1) as f32) / n as f32;
        for chunk in items.chunks(n) {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for m in chunk {
                    self.card(ui, m, w, ctx);
                }
            });
            ui.add_space(10.);
            if self.page == Page::Detail {
                break;
            }
        }
    }
    fn section(&mut self, ui: &mut Ui, title: &str, page: Page, items: &[Media], ctx: &Context) {
        let p = self.p();
        let fa = self.lib.preferences.persian;
        ui.horizontal(|ui| {
            ui.label(display(title, 23., p.text));
            ui.with_layout(opposite(fa), |ui| {
                if ui
                    .add(
                        Button::new(display(
                            self.tr("‹  مشاهده همه", "View all  ›"),
                            14.,
                            p.accent,
                        ))
                        .frame(false),
                    )
                    .clicked()
                {
                    self.navigate(page, ctx);
                }
            });
        });
        ui.add_space(2.);
        let n = ((ui.available_width() + 16.) / 187.).floor().clamp(2., 8.) as usize;
        self.grid(ui, &items[..n.min(items.len())], ctx);
    }
    fn spotlight(&mut self, ui: &mut Ui, ctx: &Context, m: &Media, detail: bool, total: usize) {
        let fa = self.lib.preferences.persian;
        let w = ui.available_width();
        let compact = w < 810.;
        let h = if compact {
            310.
        } else {
            (w * 0.32).clamp(330., 392.)
        };
        let (r, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
        let paint = ui.painter().clone();
        let ink = Color32::from_rgb(14, 21, 34);
        let mint = Color32::from_rgb(79, 233, 199);
        let white = Color32::from_rgb(248, 251, 255);
        let secondary = Color32::from_rgb(194, 207, 223);
        paint.rect_filled(r, 22, ink);
        let art = if compact { w * 0.74 } else { w * 0.66 };
        let cover = Rect::from_min_size(
            if fa {
                r.min
            } else {
                pos2(r.right() - art, r.top())
            },
            vec2(art, h),
        );
        let tex = self
            .images
            .texture(m.backdrop())
            .or_else(|| self.images.texture(m.poster()));
        if let Some(t) = tex {
            let mut uv = crop_uv(&t, cover.size());
            // Keep faces near the middle and avoid lettering at the top of poster-derived artwork.
            if uv.height() < 0.92 {
                uv = uv.translate(vec2(0., (1. - uv.height()) * 0.26));
            }
            Image::new((t.id(), cover.size()))
                .fit_to_exact_size(cover.size())
                .maintain_aspect_ratio(false)
                .uv(uv)
                .corner_radius(22)
                .paint_at(ui, cover);
        }
        // Blend the film's own cover gradually into the reading area.
        let mut mesh = Mesh::default();
        for (i, (t, alpha)) in [
            (0., 36),
            (0.27, 24),
            (0.46, 60),
            (0.62, 160),
            (0.80, 238),
            (0.96, 255),
            (1., 255),
        ]
        .into_iter()
        .enumerate()
        {
            let x = if fa {
                cover.left() + t * art
            } else {
                cover.right() - t * art
            };
            let a = if compact { alpha.max(125) } else { alpha };
            let col = Color32::from_rgba_unmultiplied(14, 21, 34, a);
            mesh.colored_vertex(pos2(x, r.top()), col);
            mesh.colored_vertex(pos2(x, r.bottom()), col);
            if i > 0 {
                let j = (i * 2) as u32;
                mesh.add_triangle(j - 2, j - 1, j);
                mesh.add_triangle(j, j - 1, j + 1);
            }
        }
        paint.add(Shape::mesh(mesh));
        paint.rect_stroke(
            r,
            22,
            Stroke::new(1_f32, Color32::from_rgb(42, 51, 68)),
            StrokeKind::Inside,
        );
        let inset = if compact { 21. } else { 35. };
        let bw = if compact {
            w * 0.69
        } else {
            (w * 0.49).min(624.)
        };
        let x = if fa {
            r.right() - inset - bw
        } else {
            r.left() + inset
        };
        let y = r.top() + if compact { 17. } else { (h - 306.) / 2. + 7. };
        let row = |dy: f32, rh: f32| Rect::from_min_size(pos2(x, y + dy), vec2(bw, rh));
        let title = m.display_title(fa);
        let subtitle = if title != m.title {
            m.title.as_str()
        } else {
            if m.series() {
                self.tr("سریال", "Series")
            } else {
                self.tr("فیلم سینمایی", "Feature film")
            }
        };
        let title_size = if compact { 31. } else { 43. };
        paint_line(
            &paint,
            row(0., if compact { 46. } else { 59. }),
            title,
            title_size,
            true,
            white,
            edge(fa),
        );
        let d = if compact { 45. } else { 57. };
        paint_line(
            &paint,
            row(d, 26.),
            subtitle,
            16.,
            false,
            secondary,
            edge(fa),
        );
        let facts = row(d + 35., 26.);
        let mut meta = facts;
        if m.imdb > 0. {
            let chip = Rect::from_min_size(
                pos2(
                    if fa {
                        facts.right() - 63.
                    } else {
                        facts.left()
                    },
                    facts.top(),
                ),
                vec2(63., 26.),
            );
            paint.rect_filled(chip, 8, Color32::from_rgba_unmultiplied(252, 198, 78, 27));
            paint_line(
                &paint,
                chip,
                &format!("★  {:.1}", m.imdb),
                14.,
                true,
                Color32::from_rgb(255, 211, 108),
                Align2::CENTER_CENTER,
            );
            if fa {
                meta.max.x -= 77.;
            } else {
                meta.min.x += 77.;
            }
        }
        paint_line(&paint, meta, &m.facts(fa), 15., false, white, edge(fa));
        let copy = m.story();
        for (i, line) in lines(&paint, &copy, bw, if compact { 14. } else { 16. }, 3)
            .iter()
            .enumerate()
        {
            paint_line(
                &paint,
                row(d + 73. + i as f32 * 26., 26.),
                line,
                if compact { 14. } else { 16. },
                false,
                secondary,
                edge(fa),
            );
        }
        let actions = Rect::from_min_size(
            pos2(x, r.bottom() - if compact { 64. } else { 77. }),
            vec2(bw, 47.),
        );
        let mut child = ui.new_child(UiBuilder::new().max_rect(actions).layout(if fa {
            Layout::right_to_left(Align::Center)
        } else {
            Layout::left_to_right(Align::Center)
        }));
        let fav = self.lib.favorite(m);
        let primary = if detail && m.series() {
            self.tr("قسمت‌ها", "Episodes")
        } else if detail {
            self.tr("پخش فیلم", "Play movie")
        } else {
            self.tr("تماشا", "Watch")
        };
        let play = child.add_sized(
            [if compact { 108. } else { 136. }, 46.],
            Button::new(display(
                &format!("▶   {primary}"),
                16.,
                Color32::from_rgb(6, 34, 32),
            ))
            .fill(mint)
            .stroke(Stroke::NONE)
            .corner_radius(14),
        );
        if play.clicked() {
            if !detail {
                self.open_detail(m.clone(), ctx);
            } else if m.series() {
                ui.scroll_to_rect(
                    Rect::from_min_size(r.left_bottom(), vec2(2., 60.)),
                    Some(Align::Min),
                );
            } else if let Some(idx) = m.sources.iter().position(Source::valid) {
                self.launch(vec![Self::make_movie(m, idx)], 0, ctx);
            } else {
                self.say(self.tr("منبع پخش موجود نیست", "No playable source"));
            }
        }
        let (save, resp) =
            child.allocate_exact_size(vec2(if compact { 46. } else { 146. }, 46.), Sense::click());
        paint.rect_filled(
            save,
            14,
            if resp.hovered() {
                Color32::from_rgb(53, 67, 86)
            } else {
                Color32::from_rgb(34, 45, 60)
            },
        );
        paint.rect_stroke(
            save,
            14,
            Stroke::new(1_f32, Color32::from_rgb(67, 81, 100)),
            StrokeKind::Inside,
        );
        let heart = if compact {
            save.center()
        } else {
            pos2(
                if fa {
                    save.right() - 24.
                } else {
                    save.left() + 24.
                },
                save.center().y,
            )
        };
        icon(
            &paint,
            heart,
            21.,
            if fav { mint } else { white },
            Icon::Heart,
        );
        let save_text = if fav {
            self.tr("ذخیره شده", "Saved")
        } else {
            self.tr("فهرست من", "My list")
        };
        if !compact {
            paint_line(
                &paint,
                save.translate(vec2(if fa { -12. } else { 12. }, 0.)),
                save_text,
                15.,
                true,
                white,
                Align2::CENTER_CENTER,
            );
        }
        if resp.on_hover_text(visual(save_text)).clicked() {
            self.toggle_favorite(m);
        }
        if !detail && total > 1 {
            let center = pos2(
                if fa { r.left() + 73. } else { r.right() - 73. },
                r.bottom() - 37.,
            );
            let nav = Rect::from_center_size(center, vec2(110., 36.));
            paint.rect_filled(nav, 18, Color32::from_black_alpha(155));
            for (i, delta) in [-1isize, 1].iter().enumerate() {
                let c = pos2(nav.left() + 18. + 74. * i as f32, center.y);
                let resp = ui.interact(
                    Rect::from_center_size(c, vec2(35., 34.)),
                    ui.id().with(("hero_switch", i)),
                    Sense::click(),
                );
                let dir = if i == 0 { -1. } else { 1. };
                paint.add(Shape::line(
                    vec![
                        c + vec2(-dir * 2., -5.),
                        c + vec2(dir * 3., 0.),
                        c + vec2(-dir * 2., 5.),
                    ],
                    Stroke::new(1.9_f32, if resp.hovered() { mint } else { white }),
                ));
                if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                    let step = if fa { -*delta } else { *delta };
                    self.hero_index =
                        (self.hero_index as isize + step).rem_euclid(total as isize) as usize;
                }
            }
            paint_line(
                &paint,
                Rect::from_center_size(center, vec2(46., 26.)),
                &format!("{} / {}", self.hero_index % total + 1, total),
                12.,
                false,
                white,
                Align2::CENTER_CENTER,
            );
        }
    }
    fn hero(&mut self, ui: &mut Ui, ctx: &Context) {
        let source = if self.home_movies.is_empty() {
            &self.home_series
        } else {
            &self.home_movies
        };
        let n = source.len().min(8);
        if let Some(m) = source.get(self.hero_index % n.max(1)).cloned() {
            self.spotlight(ui, ctx, &m, false, n);
        } else {
            let p = self.p();
            panel(p).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.set_min_height(220.);
                ui.vertical_centered(|ui| {
                    ui.add_space(58.);
                    ui.add(Image::new((self.logo.id(), vec2(42., 42.))));
                    if self.busy(Target::HomeMovie) || self.busy(Target::HomeSeries) {
                        ui.spinner();
                        label(
                            ui,
                            self.tr("در حال دریافت فیلم‌ها…", "Loading movies…"),
                            15.,
                            p.muted,
                        );
                    } else if button(ui, self.tr("تلاش دوباره", "Reconnect"), p, true).clicked()
                    {
                        self.home_load(ctx);
                    }
                });
            });
        }
    }
    fn home(&mut self, ui: &mut Ui, ctx: &Context) {
        self.hero(ui, ctx);
        ui.add_space(18.);
        let hist: Vec<Resume> = self
            .lib
            .history
            .iter()
            .filter(|x| x.seconds > 5. && x.duration > x.seconds + 15.)
            .take(4)
            .cloned()
            .collect();
        if !hist.is_empty() {
            ui.label(
                rich(
                    self.tr("ادامه تماشا", "Continue watching"),
                    22.,
                    self.p().text,
                )
                .strong(),
            );
            for r in hist {
                self.resume_row(ui, &r, ctx);
            }
            ui.add_space(14.);
        }
        let movies = self.home_movies.clone();
        let series = self.home_series.clone();
        self.section(
            ui,
            self.tr("تازه‌ترین فیلم‌ها", "Latest movies"),
            Page::Movies,
            &movies,
            ctx,
        );
        self.error(ui, Target::HomeMovie, ctx);
        ui.add_space(15.);
        self.section(
            ui,
            self.tr("جدیدترین سریال‌ها", "Latest series"),
            Page::Series,
            &series,
            ctx,
        );
        self.error(ui, Target::HomeSeries, ctx);
    }
    fn filters(&mut self, ui: &mut Ui, ctx: &Context, country: bool) {
        let p = self.p();
        let old = (self.genre, self.sort);
        let all_genres = visual(self.tr("همه ژانرها", "All genres"));
        ui.horizontal_wrapped(|ui| {
            if country && button(ui, self.tr("همه کشورها", "← All countries"), p, false).clicked()
            {
                self.country = None;
                self.pending.remove(&Target::List);
                return;
            }
            if !country {
                let name = self
                    .genres
                    .iter()
                    .find(|g| g.id == self.genre)
                    .map(|g| g.title.as_str())
                    .unwrap_or(self.tr("همه ژانرها", "All genres"));
                ComboBox::from_id_salt("genre")
                    .selected_text(visual(name))
                    .width(175.)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.genre, 0, &all_genres);
                        for g in &self.genres {
                            ui.selectable_value(&mut self.genre, g.id, visual(&g.title));
                        }
                    });
            }
            let opts = [
                (Sort::Latest, self.tr("تازه‌ها", "Latest")),
                (Sort::Year, self.tr("سال ساخت", "Release year")),
                (Sort::Imdb, "IMDb"),
            ];
            for (s, n) in opts {
                let active = self.sort == s;
                if button(ui, n, p, active).clicked() {
                    self.sort = s;
                }
            }
            if button(ui, self.tr("بازخوانی", "Refresh"), p, false).clicked() {
                self.refresh_list(ctx);
            }
        });
        if old != (self.genre, self.sort) {
            self.refresh_list(ctx);
        }
        ui.add_space(10.);
    }
    fn catalog(&mut self, ui: &mut Ui, ctx: &Context) {
        let p = self.p();
        let page = self.page;
        if page != Page::Search {
            self.filters(ui, ctx, page == Page::Countries);
        }
        if page == Page::Countries && self.country.is_none() {
            return;
        }
        let items = self.items.clone();
        if !items.is_empty() {
            self.grid(ui, &items, ctx);
        }
        self.error(ui, Target::List, ctx);
        if items.is_empty() && !self.busy(Target::List) && !self.errors.contains_key(&Target::List)
        {
            label(
                ui,
                if page == Page::Search && self.search.trim().is_empty() {
                    self.tr(
                        "عنوان فیلم یا سریال را وارد کنید",
                        "Enter a movie or series title",
                    )
                } else {
                    self.tr("نتیجه‌ای پیدا نشد", "No titles found")
                },
                18.,
                p.muted,
            );
        }
        if self.has_more
            && !items.is_empty()
            && self.page == page
            && page != Page::Search
            && !self.busy(Target::List)
            && !self.errors.contains_key(&Target::List)
        {
            let btn = ui.add_sized(
                [ui.available_width(), 44.],
                Button::new(visual(self.tr("نمایش موارد بیشتر", "Load more"))),
            );
            if btn.clicked() || btn.rect.top() < ui.clip_rect().bottom() + 30. {
                self.more(ctx);
            }
        }
    }
    fn countries(&mut self, ui: &mut Ui, ctx: &Context) {
        if self.country.is_some() {
            self.catalog(ui, ctx);
            return;
        }
        let p = self.p();
        let hint = self.tr("جست‌وجوی کشور", "Search countries");
        search_box(
            ui,
            &mut self.country_search,
            hint,
            300.,
            self.lib.preferences.persian,
            p,
        );
        ui.add_space(12.);
        let search = self.country_search.to_lowercase();
        let countries: Vec<Country> = self
            .countries
            .iter()
            .filter(|c| c.visible() && c.title.to_lowercase().contains(&search))
            .cloned()
            .collect();
        let n = (ui.available_width() / 200.).floor().clamp(2., 6.) as usize;
        let w = (ui.available_width() - 12. * (n - 1) as f32) / n as f32;
        for chunk in countries.chunks(n) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 12.;
                for c in chunk {
                    let (r, res) = ui.allocate_exact_size(vec2(w, 82.), Sense::click());
                    ui.painter().rect_filled(
                        r,
                        12,
                        if res.hovered() { p.raised } else { p.surface },
                    );
                    ui.painter().rect_stroke(
                        r,
                        12,
                        Stroke::new(1.0_f32, if res.hovered() { p.accent } else { p.line }),
                        StrokeKind::Inside,
                    );
                    let fa = self.lib.preferences.persian;
                    let img = Rect::from_min_size(
                        if fa {
                            pos2(r.right() - 77., r.top() + 14.)
                        } else {
                            r.min + vec2(10., 14.)
                        },
                        vec2(67., 54.),
                    );
                    let tex = self.images.texture(&c.image);
                    picture(ui, img, tex.as_ref(), p, 6);
                    text_fit(
                        ui.painter(),
                        if fa {
                            Rect::from_min_max(
                                r.min + vec2(9., 0.),
                                pos2(img.left() - 12., r.bottom()),
                            )
                        } else {
                            Rect::from_min_max(
                                pos2(img.right() + 12., r.top()),
                                r.max - vec2(9., 0.),
                            )
                        },
                        &c.title,
                        17.,
                        p.text,
                        edge(fa),
                    );
                    if res.clicked() {
                        self.country = Some(c.clone());
                        self.refresh_list(ctx);
                        ctx.request_repaint();
                    }
                }
            });
            ui.add_space(2.);
        }
        self.error(ui, Target::Countries, ctx);
    }
}
impl App {
    fn make_movie(m: &Media, index: usize) -> PlayItem {
        PlayItem {
            key: m.key(),
            title: m.title.clone(),
            media: Some(m.clone()),
            sources: m.sources.clone(),
            source_index: index,
            local: None,
        }
    }
    fn episode_queue(
        m: &Media,
        seasons: &[Season],
        selected: i64,
        index: usize,
    ) -> (Vec<PlayItem>, usize) {
        let mut queue = Vec::new();
        let mut at = 0;
        for season in seasons {
            for e in &season.episodes {
                let Some(first) = e.sources.iter().position(Source::valid) else {
                    continue;
                };
                if e.id == selected {
                    at = queue.len();
                }
                queue.push(PlayItem {
                    key: format!("{}:episode:{}", m.key(), e.id),
                    title: format!("{} · {} · {}", m.title, season.title, e.title),
                    media: Some(m.clone()),
                    sources: e.sources.clone(),
                    source_index: if e.id == selected { index } else { first },
                    local: None,
                });
            }
        }
        (queue, at)
    }
    fn launch(&mut self, queue: Vec<PlayItem>, index: usize, ctx: &Context) {
        let Some(item) = queue.get(index) else {
            return;
        };
        let Some(location) = item.location() else {
            self.say(self.tr("لینک پخش معتبر نیست", "Invalid playback source"));
            return;
        };
        let back = if self.page == Page::Player {
            self.playing
                .as_ref()
                .map(|p| p.return_page)
                .unwrap_or(Page::Home)
        } else {
            self.page
        };
        if self.playing.is_some() {
            self.finish_player(ctx);
        }
        let start = if self.lib.preferences.resume {
            self.lib.position(&item.key)
        } else {
            0.
        };
        let engine = Player::start(location, start, self.lib.preferences.clone(), ctx.clone());
        self.playing = Some(Playing {
            queue,
            index,
            return_page: back,
            engine,
            texture: None,
            fullscreen: self.lib.preferences.fullscreen_on_play,
            hud: Default::default(),
            last_save: Instant::now(),
            auto_advanced: false,
        });
        self.page = Page::Player;
        if self.lib.preferences.fullscreen_on_play {
            ctx.send_viewport_cmd(ViewportCommand::Fullscreen(true));
        }
    }
    fn save_player(&mut self) {
        if let Some(pl) = &self.playing {
            let s = pl.engine.snapshot();
            if s.ready && s.pos > 0.0 {
                self.lib.remember(&pl.queue[pl.index], s.pos, s.duration);
                self.lib.preferences.volume = s.volume;
                self.lib.preferences.speed = s.speed;
                self.save();
            }
        }
    }
    fn finish_player(&mut self, ctx: &Context) {
        self.save_player();
        if let Some(pl) = self.playing.take() {
            self.page = pl.return_page;
            if pl.fullscreen {
                ctx.send_viewport_cmd(ViewportCommand::Fullscreen(false));
            }
        }
    }
    fn play_index(&mut self, index: usize, ctx: &Context) {
        self.save_player();
        let start = if let Some(pl) = &self.playing {
            pl.queue
                .get(index)
                .map(|it| {
                    if self.lib.preferences.resume {
                        self.lib.position(&it.key)
                    } else {
                        0.
                    }
                })
                .unwrap_or(0.)
        } else {
            0.
        };
        if let Some(pl) = &mut self.playing {
            if let Some(location) = pl.queue.get(index).and_then(PlayItem::location) {
                pl.index = index;
                pl.engine.send(Pc::Load(location, start));
                pl.texture = None;
                pl.auto_advanced = false;
                pl.hud.reset();
                pl.last_save = Instant::now();
                ctx.request_repaint();
            }
        }
    }
    fn download_source(&mut self, title: &str, src: &Source) {
        if !src.valid() {
            self.say(self.tr("لینک معتبر نیست", "Invalid source URL"));
            return;
        }
        let safe: String = title
            .chars()
            .map(|c| {
                if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
                    '_'
                } else {
                    c
                }
            })
            .take(90)
            .collect();
        let ext = url::Url::parse(&src.url)
            .ok()
            .and_then(|u| {
                u.path_segments()
                    .and_then(|mut s| s.next_back())
                    .and_then(|s| s.rsplit_once('.'))
                    .map(|(_, ext)| ext.to_string())
            })
            .filter(|s| s.len() < 8 && s.chars().all(|c| c.is_ascii_alphanumeric()))
            .unwrap_or_else(|| "mp4".into());
        let path = dirs::download_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join(format!("{}.{}", safe, ext.to_lowercase()));
        if let Some(p) = tinyfiledialogs::save_file_dialog(
            self.tr("مسیر ذخیره", "Save media"),
            &path.to_string_lossy(),
        ) {
            match self
                .downloads
                .add(title.into(), src.url.clone(), PathBuf::from(p))
            {
                Ok(()) => self.say(self.tr("به صف دانلود اضافه شد", "Added to downloads")),
                Err(e) => self.say(e),
            }
        }
    }
    fn source_row(&mut self, ui: &mut Ui, src: &Source, title: &str, ctx: &Context) -> bool {
        let p = self.p();
        let mut play = false;
        panel(p).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(165., 38.), Sense::hover());
                paint_line(
                    ui.painter(),
                    r,
                    &src.label(),
                    16.,
                    true,
                    p.accent,
                    edge(self.lib.preferences.persian),
                );
                if ui
                    .add_enabled(
                        src.valid(),
                        Button::new(rich(self.tr("▶ پخش", "▶ Play"), 15., p.on_accent))
                            .fill(p.accent),
                    )
                    .clicked()
                {
                    play = true;
                }
                if ui
                    .add_enabled(
                        src.valid(),
                        Button::new(visual(self.tr("دانلود", "Download"))),
                    )
                    .clicked()
                {
                    self.download_source(title, src);
                }
                if ui
                    .add_enabled(
                        src.valid(),
                        Button::new(visual(self.tr("کپی لینک", "Copy link"))),
                    )
                    .clicked()
                {
                    ctx.copy_text(src.url.clone());
                    self.say(self.tr("لینک کپی شد", "Link copied"));
                }
                if ui
                    .add_enabled(
                        src.valid(),
                        Button::new(visual(self.tr("اشتراک لینک", "Share link"))),
                    )
                    .clicked()
                {
                    ctx.copy_text(format!("{title}\n{}\n{}", src.quality, src.url));
                    self.say(self.tr("متن اشتراک‌گذاری کپی شد", "Share text copied"));
                }
                if ui.add_enabled(src.valid(), Button::new("VLC")).clicked() {
                    let result = if cfg!(target_os = "macos") {
                        std::process::Command::new("open")
                            .args(["-a", "VLC", &src.url])
                            .spawn()
                    } else {
                        std::process::Command::new("vlc").arg(&src.url).spawn()
                    };
                    if result.is_err() {
                        self.say(self.tr("VLC پیدا نشد", "VLC is not installed or not on PATH"));
                    }
                }
            });
        });
        play
    }
    fn detail_view(&mut self, ui: &mut Ui, ctx: &Context) {
        let Some(d) = &self.detail else {
            self.page = Page::Home;
            return;
        };
        let m = d.media.clone();
        let seasons = d.seasons.clone();
        let mut season = d.season;
        let back = d.return_page;
        let p = self.p();
        if button(ui, self.tr("بازگشت", "← Back"), p, false).clicked() {
            self.page = back;
            return;
        }
        self.spotlight(ui, ctx, &m, true, 1);
        ui.add_space(14.);
        let fa = self.lib.preferences.persian;
        let info = m
            .countries
            .iter()
            .map(|c| c.title.as_str())
            .collect::<Vec<_>>()
            .join("، ");
        let director =
            crate::film::field(&m.description, &["کارگردان", "سازنده"]).unwrap_or_default();
        let cast = crate::film::field(&m.description, &["ستارگان", "بازیگران"]).unwrap_or_default();
        if !info.is_empty() || !director.is_empty() || !cast.is_empty() {
            panel(p).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                for (title, value) in [
                    (self.tr("کشور سازنده", "Country"), info.as_str()),
                    (self.tr("کارگردان", "Director"), director),
                    (self.tr("بازیگران", "Cast"), cast),
                ] {
                    if value.is_empty() {
                        continue;
                    }
                    ui.horizontal_top(|ui| {
                        let (r, _) = ui.allocate_exact_size(vec2(104., 29.), Sense::hover());
                        paint_line(ui.painter(), r, title, 15., true, p.muted, edge(fa));
                        ui.with_layout(direction(fa), |ui| paragraph(ui, value, 15., p.text, fa));
                    });
                }
            });
            ui.add_space(12.);
        }
        if m.series() {
            ui.label(rich(self.tr("فصل‌ها و قسمت‌ها", "Seasons & episodes"), 23., p.text).strong());
            self.error(ui, Target::Seasons, ctx);
            if !seasons.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    for (i, s) in seasons.iter().enumerate() {
                        if button(ui, &s.title, p, i == season).clicked() {
                            season = i;
                        }
                    }
                });
                if let Some(d) = &mut self.detail {
                    d.season = season;
                }
                if let Some(s) = seasons.get(season) {
                    for e in &s.episodes {
                        panel(p).show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let url = e.image.as_deref().unwrap_or("");
                                let t = self.images.texture(url);
                                let (r, _) =
                                    ui.allocate_exact_size(vec2(130., 75.), Sense::hover());
                                picture(ui, r, t.as_ref(), p, 9);
                                ui.with_layout(direction(fa), |ui| {
                                    ui.label(rich(&e.title, 19., p.text).strong());
                                    if let Some(d) = &e.duration {
                                        label(ui, d, 13., p.muted);
                                    }
                                    if !e.description.is_empty() {
                                        let d: String = e.description.chars().take(150).collect();
                                        paragraph(ui, &d, 14., p.muted, fa);
                                    }
                                });
                            });
                            for (idx, src) in e.sources.iter().enumerate() {
                                if self.source_row(
                                    ui,
                                    src,
                                    &format!("{} - {}", m.title, e.title),
                                    ctx,
                                ) {
                                    let (q, at) = Self::episode_queue(&m, &seasons, e.id, idx);
                                    self.launch(q, at, ctx);
                                }
                            }
                            if e.sources.is_empty() {
                                label(
                                    ui,
                                    self.tr("منبع پخش موجود نیست", "No streams available"),
                                    14.,
                                    p.muted,
                                );
                            }
                        });
                        ui.add_space(5.);
                        if self.page == Page::Player {
                            return;
                        }
                    }
                }
            }
        } else {
            ui.label(rich(self.tr("کیفیت‌های موجود", "Available sources"), 23., p.text).strong());
            for (i, src) in m.sources.iter().enumerate() {
                if self.source_row(ui, src, &m.title, ctx) {
                    self.launch(vec![Self::make_movie(&m, i)], 0, ctx);
                    return;
                }
            }
            if m.sources.is_empty() {
                label(
                    ui,
                    self.tr("منبع پخش موجود نیست", "No streams available"),
                    15.,
                    p.muted,
                );
            }
        }
        ui.add_space(15.);
        if !m.description.is_empty() {
            let compact = m
                .description
                .lines()
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .collect::<Vec<_>>()
                .join("\n");
            panel(p).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.label(rich(self.tr("درباره اثر", "Overview"), 22., p.text).strong());
                paragraph(ui, &compact, 16., p.muted, fa);
            });
        }
    }
    fn favorites(&mut self, ui: &mut Ui, ctx: &Context) {
        let p = self.p();
        ui.horizontal_wrapped(|ui| {
            if button(ui, self.tr("ورود JSON", "Import JSON"), p, false).clicked() {
                if let Some(path) = tinyfiledialogs::open_file_dialog(
                    "Import favorites",
                    "",
                    Some((&["*.json"], "JSON")),
                ) {
                    match std::fs::read(path)
                        .ok()
                        .and_then(|v| serde_json::from_slice::<Vec<Media>>(&v).ok())
                    {
                        Some(v) => {
                            let count = v.len();
                            for m in v {
                                if m.id > 0 && !self.lib.favorite(&m) {
                                    self.lib.favorites.push(m);
                                }
                            }
                            self.save();
                            self.say(format!("Imported {count} favorites"));
                        }
                        None => self.say("Invalid favorites JSON"),
                    }
                }
            }
            if button(ui, self.tr("خروجی JSON", "Export JSON"), p, false).clicked() {
                if let Some(path) =
                    tinyfiledialogs::save_file_dialog("Export favorites", "favorites.json")
                {
                    match serde_json::to_vec_pretty(&self.lib.favorites)
                        .ok()
                        .and_then(|b| std::fs::write(path, b).ok())
                    {
                        Some(_) => self.say(self.tr("ذخیره شد", "Exported favorites")),
                        None => self.say("Could not export favorites"),
                    }
                }
            }
            if button(ui, self.tr("پاک کردن همه", "Clear all"), p, false).clicked()
                && tinyfiledialogs::message_box_yes_no(
                    "Watchlist",
                    self.tr("همه علاقه‌مندی‌ها پاک شوند؟", "Remove all favorites?"),
                    tinyfiledialogs::MessageBoxIcon::Warning,
                    tinyfiledialogs::YesNo::No,
                ) == tinyfiledialogs::YesNo::Yes
            {
                self.lib.favorites.clear();
                self.save();
            }
        });
        ui.add_space(12.);
        let items = self.lib.favorites.clone();
        if items.is_empty() {
            self.empty(
                ui,
                Icon::Heart,
                self.tr("هنوز علاقه‌مندی ندارید", "Your watchlist is empty"),
                self.tr(
                    "با لمس قلب هر فیلم، آن را ذخیره کنید.",
                    "Save movies and series using the heart button.",
                ),
            );
        } else {
            self.grid(ui, &items, ctx);
        }
    }
    fn empty(&self, ui: &mut Ui, ic: Icon, title: &str, sub: &str) {
        let p = self.p();
        panel(p).show(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(28.);
                let (r, _) = ui.allocate_exact_size(vec2(56., 56.), Sense::hover());
                ui.painter().circle_filled(r.center(), 28., p.raised);
                icon(ui.painter(), r.center(), 25., p.accent, ic);
                ui.add_space(10.);
                ui.label(rich(title, 22., p.text).strong());
                label(ui, sub, 15., p.muted);
                ui.add_space(26.);
            });
        });
    }
    fn resume_row(&mut self, ui: &mut Ui, r: &Resume, ctx: &Context) {
        let p = self.p();
        panel(p).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                let t = r
                    .item
                    .media
                    .as_ref()
                    .and_then(|m| self.images.texture(m.poster()));
                let (rect, _) = ui.allocate_exact_size(vec2(58., 78.), Sense::hover());
                picture(ui, rect, t.as_ref(), p, 8);
                let fa = self.lib.preferences.persian;
                ui.allocate_ui_with_layout(
                    vec2((ui.available_width() - 182.).max(150.), 82.),
                    direction(fa),
                    |ui| {
                        ui.set_max_width(ui.available_width());
                        ui.add(Label::new(display(&r.item.title, 17., p.text)).truncate());
                        label(
                            ui,
                            &format!("{} / {}", clock(r.seconds), clock(r.duration)),
                            13.,
                            p.muted,
                        );
                        if r.duration > 0. {
                            ui.add(
                                ProgressBar::new((r.seconds / r.duration).clamp(0., 1.) as f32)
                                    .desired_width(220.)
                                    .fill(p.accent),
                            );
                        }
                    },
                );
                ui.with_layout(opposite(self.lib.preferences.persian), |ui| {
                    if button(ui, self.tr("▶ ادامه", "▶ Resume"), p, true).clicked() {
                        self.launch(vec![r.item.clone()], 0, ctx);
                    }
                    if icon_button(
                        ui,
                        Icon::Close,
                        self.tr("حذف از تاریخچه", "Remove from history"),
                        p,
                    )
                    .clicked()
                    {
                        self.lib.history.retain(|x| x.item.key != r.item.key);
                        self.save();
                    }
                });
            });
        });
    }
    fn history(&mut self, ui: &mut Ui, ctx: &Context) {
        let p = self.p();
        if button(ui, self.tr("پاک کردن تاریخچه", "Clear history"), p, false).clicked()
            && tinyfiledialogs::message_box_yes_no(
                "History",
                self.tr("تمام تاریخچه پاک شود؟", "Clear all viewing history?"),
                tinyfiledialogs::MessageBoxIcon::Warning,
                tinyfiledialogs::YesNo::No,
            ) == tinyfiledialogs::YesNo::Yes
        {
            self.lib.history.clear();
            self.save();
        }
        let h = self.lib.history.clone();
        if h.is_empty() {
            self.empty(
                ui,
                Icon::History,
                self.tr("هنوز چیزی تماشا نکردید", "No viewing history"),
                self.tr(
                    "پخش فیلم‌ها از آخرین موقعیت ادامه پیدا می‌کند.",
                    "Your playback position will appear here.",
                ),
            );
        } else {
            for r in &h {
                self.resume_row(ui, r, ctx);
            }
        }
    }
    fn downloads_view(&mut self, ui: &mut Ui, ctx: &Context) {
        let p = self.p();
        let fa = self.lib.preferences.persian;
        if self.downloads.jobs.is_empty() && self.lib.downloads.is_empty() {
            self.empty(
                ui,
                Icon::Download,
                self.tr("دانلودی ندارید", "No downloads"),
                self.tr(
                    "گزینه دانلود را در صفحه فیلم یا سریال انتخاب کنید.",
                    "Choose Download from a movie or episode source.",
                ),
            );
        }
        let mut retry = None;
        for job in &self.downloads.jobs {
            panel(p).show(ui, |ui| {
                ui.label(rich(&job.title, 18., p.text).strong());
                label(ui, &job.path.to_string_lossy(), 12., p.muted);
                match &job.status {
                    Status::Queued => {
                        label(ui, if fa { "در صف" } else { "Queued" }, 14., p.muted);
                        if button(ui, if fa { "لغو" } else { "Cancel" }, p, false).clicked() {
                            job.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
                        }
                    }
                    Status::Running { bytes, total } => {
                        label(
                            ui,
                            &format!(
                                "{} / {}",
                                bytes_text(*bytes),
                                total.map(bytes_text).unwrap_or_else(|| "—".into())
                            ),
                            14.,
                            p.muted,
                        );
                        if let Some(t) = total {
                            ui.add(
                                ProgressBar::new(
                                    (*bytes as f64 / (*t).max(1) as f64).clamp(0., 1.) as f32,
                                )
                                .show_percentage()
                                .fill(p.accent),
                            );
                        } else {
                            ui.spinner();
                        }
                        if button(ui, if fa { "لغو" } else { "Cancel" }, p, false).clicked() {
                            job.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
                        }
                    }
                    Status::Done(n) => label(ui, &format!("✓ {}", bytes_text(*n)), 14., p.accent),
                    Status::Failed(e) => {
                        label(ui, e, 14., Color32::LIGHT_RED);
                        if button(ui, if fa { "تلاش دوباره" } else { "Retry" }, p, false).clicked()
                        {
                            retry = Some((job.title.clone(), job.url.clone(), job.path.clone()));
                        }
                    }
                    Status::Cancelled => {
                        label(ui, if fa { "لغو شد" } else { "Cancelled" }, 14., p.muted);
                        if button(ui, if fa { "تلاش دوباره" } else { "Retry" }, p, false).clicked()
                        {
                            retry = Some((job.title.clone(), job.url.clone(), job.path.clone()));
                        }
                    }
                }
            });
        }
        if let Some((t, u, p)) = retry {
            if let Err(e) = self.downloads.add(t, u, p) {
                self.say(e);
            }
        }
        let completed = self.lib.downloads.clone();
        if !completed.is_empty() {
            ui.label(
                rich(
                    self.tr("فایل‌های دانلود شده", "Downloaded files"),
                    22.,
                    p.text,
                )
                .strong(),
            );
        }
        for r in completed {
            panel(p).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(rich(&r.title, 17., p.text).strong());
                    label(ui, &bytes_text(r.size), 13., p.muted);
                    if button(ui, self.tr("▶ پخش", "▶ Play"), p, true).clicked() {
                        self.open_local(r.path.clone(), ctx);
                    }
                    if button(ui, self.tr("پوشه", "Folder"), p, false).clicked() {
                        if let Some(path) = r.path.parent() {
                            let _ = open::that(path);
                        }
                    }
                    if icon_button(
                        ui,
                        Icon::Close,
                        self.tr("حذف از فهرست (بدون حذف فایل)", "Remove record (keep file)"),
                        p,
                    )
                    .clicked()
                    {
                        self.lib.downloads.retain(|x| x.path != r.path);
                        self.save();
                    }
                });
            });
        }
    }
    fn settings(&mut self, ui: &mut Ui, ctx: &Context) {
        let p = self.p();
        let fa = self.lib.preferences.persian;
        let t = |a: &'static str, b: &'static str| if fa { a } else { b };
        let mut changed = false;
        panel(p).show(ui, |ui| {
            ui.label(rich(t("ظاهر و زبان", "Appearance & language"), 22., p.text).strong());
            ui.horizontal_wrapped(|ui| {
                for (theme, name) in [
                    (Theme::Dark, t("تیره", "Dark")),
                    (Theme::Light, t("روشن", "Light")),
                    (Theme::System, t("سیستم", "System")),
                ] {
                    if button(ui, name, p, self.lib.preferences.theme == theme).clicked() {
                        self.lib.preferences.theme = theme;
                        changed = true;
                    }
                }
            });
            ui.horizontal(|ui| {
                if button(ui, "فارسی", p, fa).clicked() {
                    self.lib.preferences.persian = true;
                    changed = true;
                }
                if button(ui, "English", p, !fa).clicked() {
                    self.lib.preferences.persian = false;
                    changed = true;
                }
            });
        });
        panel(p).show(ui, |ui| {
            ui.label(rich(t("پخش و عملکرد", "Playback & performance"), 22., p.text).strong());
            changed |= ui
                .checkbox(
                    &mut self.lib.preferences.fullscreen_on_play,
                    visual(t(
                        "شروع پخش در حالت تمام‌صفحه",
                        "Start playback in fullscreen",
                    )),
                )
                .changed();
            ui.horizontal(|ui| {
                label(ui, t("رنگ زیرنویس", "Subtitle color"), 16., p.text);
                changed |= ui
                    .color_edit_button_srgb(&mut self.lib.preferences.subtitle_color)
                    .changed();
            });
            changed |= ui
                .checkbox(
                    &mut self.lib.preferences.hardware,
                    visual(t(
                        "رمزگشایی سخت‌افزاری (در صورت پشتیبانی)",
                        "Hardware decoding when available",
                    )),
                )
                .changed();
            changed |= ui
                .checkbox(
                    &mut self.lib.preferences.autoplay,
                    visual(t("پخش خودکار قسمت بعدی", "Autoplay next episode")),
                )
                .changed();
            changed |= ui
                .checkbox(
                    &mut self.lib.preferences.resume,
                    visual(t("ادامه از آخرین موقعیت", "Resume from last position")),
                )
                .changed();
            ui.horizontal(|ui| {
                label(
                    ui,
                    t("وضوح نمایش داخلی", "Internal render resolution"),
                    15.,
                    p.text,
                );
                for h in [480, 720, 1080] {
                    if button(
                        ui,
                        &format!("{h}p"),
                        p,
                        self.lib.preferences.player_height == h,
                    )
                    .clicked()
                    {
                        self.lib.preferences.player_height = h;
                        changed = true;
                    }
                }
            });
            label(
                ui,
                t(
                    "موتور libmpv؛ رزولوشن کمتر مصرف پردازنده را کاهش می‌دهد.",
                    "Native libmpv engine. Lower render resolution reduces CPU usage.",
                ),
                13.,
                p.muted,
            );
        });
        panel(p).show(ui, |ui| {
            ui.label(rich(t("اتصال به کاتالوگ", "Catalog connection"), 22., p.text).strong());
            label(
                ui,
                t(
                    "آدرس API اختیاری (خالی = سرور اصلی)",
                    "Optional API base URL (blank = upstream server)",
                ),
                14.,
                p.muted,
            );
            self.settings_changed |= ui
                .add(
                    TextEdit::singleline(&mut self.lib.preferences.api_root)
                        .hint_text("https://example.org/api")
                        .desired_width(f32::INFINITY),
                )
                .changed();
            label(ui, t("شناسه API اختیاری", "Optional API key"), 14., p.muted);
            self.settings_changed |= ui
                .add(
                    TextEdit::singleline(&mut self.lib.preferences.api_key)
                        .password(true)
                        .desired_width(f32::INFINITY),
                )
                .changed();
            self.settings_changed |= ui
                .checkbox(
                    &mut self.lib.preferences.mirrors,
                    visual(t(
                        "استفاده از سرورهای جایگزین اصلی",
                        "Use original fallback servers",
                    )),
                )
                .changed();
            if button(ui, t("ذخیره و اتصال دوباره", "Save & reconnect"), p, true).clicked()
            {
                if self.lib.preferences.api_root.trim().is_empty()
                    || valid_url(self.lib.preferences.api_root.trim())
                {
                    self.api = Api::new(&self.lib.preferences);
                    self.home_movies.clear();
                    self.home_series.clear();
                    self.country = None;
                    self.countries.clear();
                    self.genres.clear();
                    self.home_load(ctx);
                    self.req(Target::Genres, Query::Genres, ctx);
                    self.settings_changed = false;
                    changed = true;
                    self.say(t("تنظیمات ذخیره شد", "Connection settings saved"));
                } else {
                    self.say("Enter a valid HTTP(S) API URL");
                }
            }
        });
        panel(p).show(ui, |ui| {
            ui.label(display("CCloud 2.2   ·   by Hossein Pira", 22., p.text));
            label(ui, "Rust · egui · libmpv · MIT", 15., p.accent);
            label(
                ui,
                t(
                    "بازنویسی مستقل پروژه CCloud-GUI با حفظ قرارداد API اصلی.",
                    "Native rewrite of CCloud-GUI using the original API contract.",
                ),
                15.,
                p.muted,
            );
            ui.horizontal_wrapped(|ui| {
                if button(ui, "GitHub", p, false).clicked() {
                    let _ = open::that("https://github.com/frank-vpl/CCloud-GUI");
                }
                if button(
                    ui,
                    t("نسخه‌های پروژه اصلی", "Original project releases"),
                    p,
                    false,
                )
                .clicked()
                {
                    self.req(Target::Update, Query::Update, ctx);
                }
                if button(ui, t("پوشه اطلاعات", "Data folder"), p, false).clicked() {
                    if let Some(path) = Library::path().parent() {
                        let _ = std::fs::create_dir_all(path);
                        let _ = open::that(path);
                    }
                }
            });
            if let Some((tag, url)) = &self.release {
                label(ui, &format!("Upstream: {tag}"), 14., p.muted);
                if valid_url(url)
                    && button(ui, t("مشاهده نسخه", "View release"), p, false).clicked()
                {
                    let _ = open::that(url);
                }
            }
        });
        self.error(ui, Target::Update, ctx);
        if changed {
            self.save();
        }
    }
    fn open_local(&mut self, path: PathBuf, ctx: &Context) {
        if !path.is_file() {
            self.say("File no longer exists");
            return;
        }
        let title = path
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Local media".into());
        self.launch(
            vec![PlayItem {
                key: format!("local:{}", path.display()),
                title,
                local: Some(path),
                ..Default::default()
            }],
            0,
            ctx,
        );
    }
    fn open_dialog(&mut self, ctx: &Context) {
        if !self.stream_dialog {
            return;
        }
        let p = self.p();
        let mut open = true;
        let mut action = None;
        Window::new(visual(self.tr("پخش رسانه", "Open media")))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, vec2(0., 0.))
            .show(ctx, |ui| {
                let mut child = ui.new_child(
                    UiBuilder::new()
                        .max_rect(ui.available_rect_before_wrap())
                        .layout(direction(self.lib.preferences.persian)),
                );
                let host = ui;
                let ui = &mut child;
                if button(
                    ui,
                    self.tr("انتخاب فایل ویدیو", "Choose local video"),
                    p,
                    true,
                )
                .clicked()
                {
                    if let Some(path) = tinyfiledialogs::open_file_dialog(
                        "Open media",
                        "",
                        Some((
                            &[
                                "*.mp4", "*.mkv", "*.webm", "*.avi", "*.mov", "*.mp3", "*.m4v",
                                "*.ts",
                            ],
                            "Media",
                        )),
                    ) {
                        action = Some(Ok(PathBuf::from(path)));
                    }
                }
                label(
                    ui,
                    self.tr("یا لینک مستقیم رسانه", "Or paste a direct media URL"),
                    14.,
                    p.muted,
                );
                ui.add_sized(
                    [450., 36.],
                    TextEdit::singleline(&mut self.stream_url).hint_text("https://…"),
                );
                if button(ui, self.tr("پخش لینک", "Play URL"), p, false).clicked() {
                    if valid_url(self.stream_url.trim()) {
                        action = Some(Err(self.stream_url.trim().to_owned()));
                    } else {
                        self.toast = Some(("Invalid HTTP(S) URL".into(), Instant::now()));
                    }
                }
                host.advance_cursor_after_rect(ui.min_rect());
            });
        self.stream_dialog = open && action.is_none();
        match action {
            Some(Ok(path)) => self.open_local(path, ctx),
            Some(Err(url)) => {
                let title = url::Url::parse(&url)
                    .ok()
                    .and_then(|u| {
                        u.path_segments()
                            .and_then(|mut s| s.next_back())
                            .map(str::to_owned)
                    })
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| "Network stream".into());
                self.launch(
                    vec![PlayItem {
                        key: format!("url:{url}"),
                        title,
                        sources: vec![Source {
                            url,
                            quality: "Auto".into(),
                            ..Default::default()
                        }],
                        ..Default::default()
                    }],
                    0,
                    ctx,
                );
            }
            None => {}
        }
    }
    fn player_view(&mut self, ui: &mut Ui, ctx: &Context) {
        let Some(pl) = &mut self.playing else {
            self.page = Page::Home;
            return;
        };
        let s = pl.engine.snapshot();
        let response = pl.hud.show(
            ui,
            crate::cinema::View {
                snapshot: &s,
                queue: &pl.queue,
                index: pl.index,
                texture: pl.texture.as_ref(),
                prefs: &mut self.lib.preferences,
                fullscreen: &mut pl.fullscreen,
            },
        );
        let send = |c| pl.engine.send(c);
        for c in response.commands {
            send(c);
        }
        let finish = response.finish;
        let switch = response.switch;
        let quality = response.quality;
        if response.save {
            let _ = self.lib.save();
        }
        if let Some(i) = quality {
            pl.queue[pl.index].source_index = i;
            if let Some(url) = pl.queue[pl.index].location() {
                send(Pc::Load(url, s.pos));
                pl.texture = None;
                pl.auto_advanced = false;
            }
        }
        if finish {
            self.finish_player(ctx);
        } else if let Some(i) = switch {
            // Recreate a failed engine (e.g. dependency installed after the app opened).
            if s.error.is_some() {
                let q = pl.queue.clone();
                self.launch(q, i, ctx);
            } else {
                self.play_index(i, ctx);
            }
        }
    }
}
pub(crate) fn clock(v: f64) -> String {
    let s = v.max(0.) as u64;
    if s >= 3600 {
        format!("{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{:02}:{:02}", s / 60, s % 60)
    }
}
fn bytes_text(n: u64) -> String {
    if n >= 1024 * 1024 * 1024 {
        format!("{:.2} GB", n as f64 / 1073741824.)
    } else {
        format!("{:.1} MB", n as f64 / 1048576.)
    }
}
impl App {
    fn draw(&mut self, ctx: &Context) {
        let light = match self.lib.preferences.theme {
            Theme::Light => true,
            Theme::Dark => false,
            Theme::System => ctx.system_theme() == Some(egui::Theme::Light),
        };
        if light != self.light {
            self.light = light;
            style(ctx, self.p(), light);
        }
        self.poll(ctx);
        let p = self.p();
        let fullscreen = self.playing.as_ref().is_some_and(|pl| pl.fullscreen);
        if !fullscreen {
            self.top(ctx);
            self.resize_edges(ctx);
        }
        if self.page != Page::Player {
            self.sidebar(ctx);
        }
        CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(p.bg)
                    .inner_margin(Margin::same(if self.page == Page::Player { 0 } else { 24 })),
            )
            .show(ctx, |ui| {
                if self.page == Page::Player {
                    self.player_view(ui, ctx);
                    return;
                }
                let pg = self.page;
                ui.with_layout(direction(self.lib.preferences.persian), |ui| {
                    ui.set_min_width(ui.available_width());
                    if pg != Page::Detail {
                        self.toolbar(ui, ctx);
                    }
                    ScrollArea::vertical()
                        .id_salt((
                            "view",
                            pg as u8,
                            if pg == Page::Countries {
                                self.country.as_ref().map(|c| c.id).unwrap_or(0)
                            } else if pg == Page::Detail {
                                self.detail.as_ref().map(|d| d.media.id).unwrap_or(0)
                            } else {
                                0
                            },
                        ))
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            match self.page {
                                Page::Home => self.home(ui, ctx),
                                Page::Movies | Page::Series | Page::Search => self.catalog(ui, ctx),
                                Page::Countries => self.countries(ui, ctx),
                                Page::Favorites => self.favorites(ui, ctx),
                                Page::History => self.history(ui, ctx),
                                Page::Downloads => self.downloads_view(ui, ctx),
                                Page::Settings => self.settings(ui, ctx),
                                Page::Detail => self.detail_view(ui, ctx),
                                Page::Player => {}
                            }
                            ui.add_space(16.);
                        });
                });
            });
        self.images.tick(ctx);
        self.open_dialog(ctx);
        if let Some((msg, time)) = &self.toast {
            if time.elapsed() < Duration::from_secs(5) {
                Area::new(Id::new("toast"))
                    .anchor(Align2::CENTER_BOTTOM, vec2(0., -24.))
                    .order(Order::Foreground)
                    .show(ctx, |ui| {
                        Frame::new()
                            .fill(p.raised)
                            .stroke(Stroke::new(1.0_f32, p.accent))
                            .corner_radius(12)
                            .inner_margin(14)
                            .show(ui, |ui| {
                                label(ui, msg, 15., p.text);
                            });
                    });
                ctx.request_repaint_after(Duration::from_millis(500));
            } else {
                self.toast = None;
            }
        }
        if self.playing.is_some()
            || self.busy(Target::List)
            || self
                .downloads
                .jobs
                .iter()
                .any(|j| matches!(j.status, Status::Running { .. } | Status::Queued))
        {
            ctx.request_repaint_after(Duration::from_millis(120));
        }
        if ctx.input(|i| i.viewport().close_requested()) {
            self.save_player();
            self.save();
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.draw(ctx);
    }
}
impl App {
    fn resize_edges(&self, ctx: &Context) {
        if ctx.input(|i| i.viewport().maximized.unwrap_or(false)) {
            return;
        }
        let screen = ctx.screen_rect();
        let Some(mouse) = ctx.input(|i| i.pointer.hover_pos()) else {
            return;
        };
        let near = 5.0;
        let (l, r, t, b) = (
            mouse.x - screen.left() < near,
            screen.right() - mouse.x < near,
            mouse.y - screen.top() < near,
            screen.bottom() - mouse.y < near,
        );
        use egui::ResizeDirection::*;
        let dir = match (l, r, t, b) {
            (true, _, true, _) => Some((NorthWest, CursorIcon::ResizeNwSe)),
            (_, true, true, _) => Some((NorthEast, CursorIcon::ResizeNeSw)),
            (true, _, _, true) => Some((SouthWest, CursorIcon::ResizeNeSw)),
            (_, true, _, true) => Some((SouthEast, CursorIcon::ResizeNwSe)),
            (true, _, _, _) => Some((West, CursorIcon::ResizeHorizontal)),
            (_, true, _, _) => Some((East, CursorIcon::ResizeHorizontal)),
            (_, _, true, _) => Some((North, CursorIcon::ResizeVertical)),
            (_, _, _, true) => Some((South, CursorIcon::ResizeVertical)),
            _ => None,
        };
        if let Some((dir, cursor)) = dir {
            ctx.set_cursor_icon(cursor);
            if ctx.input(|i| i.pointer.primary_pressed()) {
                ctx.send_viewport_cmd(ViewportCommand::BeginResize(dir));
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn headless_screen_smoke() {
        let ctx = Context::default();
        let mut app = App::from_context(&ctx, Library::default(), false);
        app.has_more = false;
        let mock = Media {
            id: 1,
            kind: "movie".into(),
            title: "A test movie".into(),
            year: 2026,
            imdb: 8.2,
            description: "توضیحات فارسی".into(),
            ..Default::default()
        };
        app.home_movies = vec![mock.clone(); 6];
        app.home_series = vec![
            Media {
                kind: "serie".into(),
                ..mock.clone()
            };
            6
        ];
        let input = || RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280., 820.))),
            ..Default::default()
        };
        for page in [
            Page::Home,
            Page::Movies,
            Page::Series,
            Page::Countries,
            Page::Search,
            Page::Favorites,
            Page::History,
            Page::Downloads,
            Page::Settings,
            Page::Detail,
        ] {
            app.page = page;
            app.items = vec![mock.clone()];
            if page == Page::Detail {
                app.detail = Some(Detail {
                    media: mock.clone(),
                    seasons: Vec::new(),
                    season: 0,
                    return_page: Page::Home,
                    loading: false,
                    error: None,
                });
            }
            let output = ctx.run(input(), |ctx| app.draw(ctx));
            assert!(!output.shapes.is_empty(), "{page:?}");
        }
    }
    #[test]
    fn render_catalog_preview() {
        let Ok(root) = std::env::var("CCLOUD_PREVIEW_DATA") else {
            return;
        };
        let root = PathBuf::from(root);
        let ctx = Context::default();
        let mut lib = Library::default();
        lib.preferences.persian = true;
        let mut app = App::from_context(&ctx, lib, false);
        app.home_movies =
            serde_json::from_slice(&std::fs::read(root.join("catalog.json")).unwrap()).unwrap();
        app.home_series =
            serde_json::from_slice(&std::fs::read(root.join("series.json")).unwrap()).unwrap();
        for (i, m) in app.home_movies.iter().take(8).enumerate() {
            app.images
                .seed(&ctx, m.poster(), &root.join(format!("movie-{i}.jpg")));
        }
        for (i, m) in app.home_series.iter().take(7).enumerate() {
            app.images
                .seed(&ctx, m.poster(), &root.join(format!("series-{i}.jpg")));
        }
        app.images
            .seed(&ctx, app.home_movies[0].backdrop(), &root.join("hero.jpg"));
        let mut renderer = crate::qa::Renderer::default();
        let input = || RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1440., 960.))),
            ..Default::default()
        };
        for _ in 0..2 {
            let out = ctx.run(input(), |ctx| app.draw(ctx));
            let img = renderer.render(&ctx, out, 1440, 960);
            img.save(root.join("home-preview.png")).unwrap();
        }
        let smaller = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(860., 640.))),
            ..Default::default()
        };
        let out = ctx.run(smaller, |ctx| app.draw(ctx));
        renderer
            .render(&ctx, out, 860, 640)
            .save(root.join("compact-preview.png"))
            .unwrap();
        app.open_detail(app.home_movies[0].clone(), &ctx);
        let out = ctx.run(input(), |ctx| app.draw(ctx));
        renderer
            .render(&ctx, out, 1440, 960)
            .save(root.join("detail-preview.png"))
            .unwrap();
    }
}
