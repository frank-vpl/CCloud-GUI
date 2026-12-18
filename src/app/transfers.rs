use super::*;
use crate::downloads::{Job, Problem};
use std::path::Path;

#[derive(Clone, Copy, PartialEq, Default)]
enum Filter {
    #[default]
    All,
    Active,
    Paused,
    Done,
    Failed,
}
#[derive(Default)]
pub(super) struct Manager {
    filter: Filter,
    search: String,
    confirm: Option<Removal>,
}
impl Manager {
    pub(super) fn reset(&mut self) {
        *self = Self::default();
    }
}
#[derive(Clone)]
enum Removal {
    Partial(u64, String),
    Finished(DownloadRecord),
}
enum Action {
    Pause(u64),
    Resume(u64),
    Play(PathBuf),
    Folder(PathBuf),
    Ask(Removal),
}
fn size(bytes: u64) -> String {
    let mut value = bytes as f64;
    let mut unit = "B";
    for next in ["KB", "MB", "GB", "TB"] {
        if value < 1024. {
            break;
        }
        value /= 1024.;
        unit = next;
    }
    if unit == "B" {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {unit}")
    }
}
fn forget(
    records: &mut Vec<DownloadRecord>,
    item: &DownloadRecord,
    delete: bool,
) -> Result<(), Problem> {
    if !records.iter().any(|r| r.path == item.path) {
        return Ok(());
    }
    if delete {
        match std::fs::symlink_metadata(&item.path) {
            Ok(m) if m.is_file() && m.len() == item.size => std::fs::remove_file(&item.path)?,
            Ok(_) => return Err(Problem::Exists),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.into()),
        }
    }
    records.retain(|r| r.path != item.path);
    Ok(())
}
impl App {
    pub(super) fn poll_transfers(&mut self, ctx: &Context) {
        let changes = self.downloads.tick(ctx);
        if !changes.changed {
            return;
        }
        if let Some(title) = changes.paused {
            self.toast = Some(Toast::action(
                self.tr("دانلود متوقف شد", "Download paused"),
                &title,
                Icon::Pause,
            ));
        }
        if let Some(title) = changes.removed {
            self.toast = Some(Toast::action(
                self.tr("دانلود حذف شد", "Download removed"),
                &title,
                Icon::Trash,
            ));
        }
        for item in changes.completed {
            self.toast = Some(Toast::action(
                self.tr("دانلود کامل شد", "Download complete"),
                &item.title,
                Icon::Check,
            ));
            self.lib.downloads.retain(|r| r.path != item.path);
            self.lib.downloads.push(item);
        }
        if let Some(title) = changes.failed {
            self.toast = Some(Toast::error(format!(
                "{} · {title}",
                self.tr("دانلود ناموفق بود", "Download failed")
            )));
        }
        self.save();
    }
    pub(super) fn transfer_toolbar(&mut self, ui: &mut Ui, p: Palette) {
        let fa = self.lib.preferences.persian;
        ui.with_layout(opposite(fa), |ui| {
            let hint = self.tr("جست‌وجو در دانلودها", "Search downloads");
            search_box(
                ui,
                &mut self.transfers.search,
                hint,
                ui.available_width().min(320.),
                fa,
                p,
            );
        });
    }
}

// Keep the file name, transfer metrics and controls on separate lines.
// No long path can expand a card or squeeze the action buttons.
struct Row<'a> {
    title: &'a str,
    path: &'a Path,
    quality: &'a str,
    bytes: u64,
    total: Option<u64>,
    speed: f64,
    job: Option<&'a Job>,
    record: Option<&'a DownloadRecord>,
}
impl<'a> Row<'a> {
    fn job(job: &'a Job) -> Self {
        Self {
            title: &job.item.title,
            path: &job.item.path,
            quality: &job.item.quality,
            bytes: job.bytes,
            total: job.item.total,
            speed: job.speed,
            job: Some(job),
            record: None,
        }
    }
    fn done(r: &'a DownloadRecord) -> Self {
        Self {
            title: &r.title,
            path: &r.path,
            quality: &r.quality,
            bytes: r.size,
            total: Some(r.size),
            speed: 0.,
            job: None,
            record: Some(r),
        }
    }
    fn show(&self, ui: &mut Ui, p: Palette, fa: bool) -> Option<Action> {
        let t = |a, b| if fa { a } else { b };
        let w = ui.available_width();
        let narrow = w < 740.;
        let (r, _) = ui.allocate_exact_size(vec2(w, 134.), Sense::hover());
        if !ui.is_rect_visible(r) {
            return None;
        }
        let paint = ui.painter();
        let light = !ui.visuals().dark_mode;
        let amber = if light {
            Color32::from_rgb(148, 85, 11)
        } else {
            Color32::from_rgb(255, 195, 104)
        };
        let red = if light {
            Color32::from_rgb(184, 40, 58)
        } else {
            Color32::from_rgb(255, 127, 138)
        };
        let status = self.job.map(|j| &j.status);
        let (state, tint, glyph) = match status {
            Some(Status::Running) => (t("در حال دانلود", "Downloading"), p.accent, Icon::Download),
            Some(Status::Queued) => (t("در صف", "Queued"), p.muted, Icon::Timer),
            Some(Status::Paused) => (t("متوقف شده", "Paused"), amber, Icon::Pause),
            Some(Status::Pausing) => (t("توقف…", "Pausing…"), amber, Icon::Pause),
            Some(Status::Removing) => (t("حذف…", "Removing…"), red, Icon::Trash),
            Some(Status::Failed(_)) => (t("ناموفق", "Failed"), red, Icon::Alert),
            None => (t("تکمیل شده", "Complete"), p.accent, Icon::Check),
        };
        let box_at = |x, y, w, h| Rect::from_min_size(r.min + vec2(x, y), vec2(w, h));
        let running = matches!(status, Some(Status::Running));
        paint.rect_filled(r, 18, p.surface);
        paint.rect_stroke(
            r,
            18,
            Stroke::new(
                1_f32,
                if running {
                    p.line.lerp_to_gamma(tint, 0.42)
                } else {
                    p.line
                },
            ),
            StrokeKind::Inside,
        );
        let badge = box_at(w - 67., 15., 49., 49.);
        paint.rect_filled(badge, 15, p.surface.lerp_to_gamma(tint, 0.11));
        icon(paint, badge.center(), 25., tint, glyph);
        let controls = if narrow { 169. } else { 234. };
        let text_w = w - 81. - controls;
        paint_line(
            paint,
            box_at(controls, 11., text_w, 30.),
            self.title,
            18.,
            true,
            p.text,
            Align2::RIGHT_CENTER,
        );
        let filename = self.path.file_name().unwrap_or_default().to_string_lossy();
        let caption = match status {
            Some(Status::Failed(reason)) => reason.message(fa),
            _ if self.quality.is_empty() => filename.into_owned(),
            _ => format!(
                "{}   ·   {filename}",
                self.quality
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ")
            ),
        };
        let meta = box_at(controls, 41., text_w, 24.);
        text_fit(
            paint,
            meta,
            &caption,
            13.,
            if matches!(status, Some(Status::Failed(_))) {
                red
            } else {
                p.muted
            },
            Align2::RIGHT_CENTER,
        );
        ui.interact(meta, ui.id().with("path"), Sense::hover())
            .on_hover_text(visual(&self.path.to_string_lossy()));

        let mut action = None;
        let control =
            |x: f32, width: f32, symbol: Icon, name: &str, primary: bool, ink: Color32| {
                let rect = box_at(x, 19., width, 40.);
                let hit = ui
                    .interact(
                        rect,
                        ui.id().with(("transfer-control", x as i32)),
                        Sense::click(),
                    )
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .on_hover_text(visual(name));
                let fg = if primary { p.on_accent } else { ink };
                let bg = if primary { p.accent } else { p.raised };
                paint.rect_filled(
                    rect,
                    12,
                    if hit.hovered() {
                        bg.lerp_to_gamma(fg, 0.12)
                    } else {
                        bg
                    },
                );
                if !primary {
                    paint.rect_stroke(rect, 12, Stroke::new(1_f32, p.line), StrokeKind::Inside);
                }
                let has_text = width > 64.;
                let c = if !has_text {
                    rect.center()
                } else {
                    pos2(rect.right() - 21., rect.center().y)
                };
                icon(paint, c, 19., fg, symbol);
                if has_text {
                    paint_line(
                        paint,
                        rect.with_max_x(c.x - 10.).with_min_x(rect.left() + 6.),
                        name,
                        14.,
                        true,
                        fg,
                        Align2::CENTER_CENTER,
                    );
                }
                hit.clicked()
            };
        if !matches!(status, Some(Status::Removing)) {
            if control(17., 40., Icon::Trash, t("حذف", "Delete"), false, red) {
                action = Some(Action::Ask(if let Some(j) = self.job {
                    Removal::Partial(j.item.id, self.title.into())
                } else {
                    Removal::Finished(self.record.unwrap().clone())
                }));
            }
            let wide = if narrow { 48. } else { 120. };
            if let Some(job) = self.job {
                let id = job.item.id;
                if job.status.can_pause()
                    && control(66., wide, Icon::Pause, t("توقف", "Pause"), false, p.text)
                {
                    action = Some(Action::Pause(id));
                }
                if job.status.can_resume() {
                    let retry = matches!(job.status, Status::Failed(_));
                    let name = if retry {
                        t("تلاش دوباره", "Retry")
                    } else {
                        t("ادامه", "Resume")
                    };
                    if control(
                        66.,
                        wide,
                        if retry { Icon::Retry } else { Icon::Play },
                        name,
                        true,
                        p.text,
                    ) {
                        action = Some(Action::Resume(id));
                    }
                }
            } else {
                if control(
                    66.,
                    40.,
                    Icon::Folder,
                    t("نمایش پوشه", "Open folder"),
                    false,
                    p.text,
                ) {
                    action = Some(Action::Folder(self.path.to_owned()));
                }
                if control(
                    115.,
                    if narrow { 40. } else { 94. },
                    Icon::Play,
                    t("پخش", "Play"),
                    true,
                    p.text,
                ) {
                    action = Some(Action::Play(self.path.to_owned()));
                }
            }
        }
        let track = box_at(19., 79., w - 38., 6.);
        paint.rect_filled(track, 3, p.line);
        let ratio = self
            .total
            .filter(|&n| n > 0)
            .map(|total| (self.bytes as f64 / total as f64).clamp(0., 1.) as f32);
        if let Some(v) = ratio {
            if v > 0. {
                paint.rect_filled(track.with_min_x(track.right() - track.width() * v), 3, tint);
            }
        } else if running {
            let frac = ui.input(|i| (i.time * 2.7).sin() as f32 * 0.39 + 0.5);
            let block = Rect::from_center_size(
                pos2(track.left() + track.width() * frac, track.center().y),
                vec2(track.width() * 0.22, 6.),
            );
            paint.rect_filled(block, 3, tint);
            ui.ctx().request_repaint_after(Duration::from_millis(32));
        }
        let pc = ratio
            .map(|v| format!("{:.0}%", 100. * v))
            .unwrap_or_else(|| "—".into());
        paint_line(
            paint,
            box_at(18., 94., 60., 26.),
            &pc,
            15.,
            true,
            tint,
            Align2::LEFT_CENTER,
        );
        let state_width = if narrow { 106. } else { 124. };
        let chip = box_at(w - 18. - state_width, 94., state_width, 26.);
        paint.rect_filled(chip, 9, p.surface.lerp_to_gamma(tint, 0.09));
        paint_line(paint, chip, state, 13., true, tint, Align2::CENTER_CENTER);
        let amount = if self.job.is_none() {
            size(self.bytes)
        } else if let Some(total) = self.total {
            format!("{} / {}", size(self.bytes), size(total))
        } else {
            size(self.bytes)
        };
        let mut details = amount;
        let mut stats = box_at(82., 94., w - state_width - 132., 26.);
        let metrics = stats;
        let font_size = if narrow { 12. } else { 14. };
        if running && self.speed >= 1. {
            details.push_str(&format!("    ·    {}/s", size(self.speed as u64)));
            if let Some(n) = self.total {
                let eta = clock((n.saturating_sub(self.bytes) as f64 / self.speed).ceil());
                let width = paint
                    .layout_no_wrap(eta.clone(), font(font_size, false), p.muted)
                    .size()
                    .x;
                text_fit(paint, stats, &eta, font_size, p.muted, Align2::RIGHT_CENTER);
                let at = stats.right_center() - vec2(width + 14., 0.);
                icon(paint, at, font_size + 2., p.muted, Icon::Timer);
                stats.max.x = at.x - 26.;
            }
        }
        text_fit(
            paint,
            stats,
            &details,
            font_size,
            p.muted,
            Align2::RIGHT_CENTER,
        );
        if running && self.speed >= 1. && self.total.is_some() {
            ui.interact(metrics, ui.id().with("metrics"), Sense::hover())
                .on_hover_text(visual(t(
                    "حجم دریافتی، سرعت و زمان باقی‌مانده",
                    "Transferred, speed and time remaining",
                )));
        }
        action
    }
}

impl App {
    fn download_summary(&mut self, ui: &mut Ui) {
        let fa = self.lib.preferences.persian;
        let t = |a, b| if fa { a } else { b };
        let p = self.p();
        let jobs = &self.downloads.jobs;
        let speed = jobs.iter().map(|j| j.speed).sum::<f64>() as u64;
        let running = jobs.iter().filter(|j| j.status == Status::Running).count();
        let finished = self.lib.downloads.len();
        let gap = 12.;
        let cw = (ui.available_width() - 2. * gap) / 3.;
        let small = cw < 260.;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (name, value, symbol) in [
                (
                    t("سرعت دانلود", "Total speed"),
                    format!("{}/s", size(speed)),
                    Icon::Download,
                ),
                (
                    t("در حال دانلود", "Downloading"),
                    format!("{running} / 2"),
                    Icon::Timer,
                ),
                (
                    t("تکمیل شده", "Completed"),
                    finished.to_string(),
                    Icon::File,
                ),
            ] {
                let (r, _) = ui.allocate_exact_size(vec2(cw, 86.), Sense::hover());
                let painter = ui.painter();
                painter.rect_filled(r, 16, p.surface);
                painter.rect_stroke(r, 16, Stroke::new(1_f32, p.line), StrokeKind::Inside);
                let center = pos2(
                    if fa { r.right() - 31. } else { r.left() + 31. },
                    r.center().y,
                );
                painter.circle_filled(center, 20., p.surface.lerp_to_gamma(p.accent, 0.11));
                icon(painter, center, 21., p.accent, symbol);
                let rect = if fa {
                    r.with_max_x(center.x - 31.).with_min_x(r.left() + 6.)
                } else {
                    r.with_min_x(center.x + 31.).with_max_x(r.right() - 6.)
                };
                text_fit(
                    painter,
                    rect.with_min_y(r.top() + 9.).with_max_y(r.center().y - 2.),
                    name,
                    if small { 13. } else { 15. },
                    p.muted,
                    edge(fa),
                );
                paint_line(
                    painter,
                    rect.with_min_y(r.center().y - 5.)
                        .with_max_y(r.bottom() - 8.),
                    &value,
                    if small { 18. } else { 23. },
                    true,
                    p.text,
                    edge(fa),
                );
            }
        });
        let busy = jobs
            .iter()
            .filter(|j| j.status.active() || j.status == Status::Queued)
            .count();
        let paused = jobs.iter().filter(|j| j.status == Status::Paused).count();
        let failed = jobs.len() - busy - paused;
        let can_pause = jobs.iter().any(|j| j.status.can_pause());
        let can_resume = jobs.iter().any(|j| j.status.can_resume());
        let mut pause_all = false;
        let mut resume_all = false;
        let mut bulk_controls = |ui: &mut Ui| {
            if can_pause {
                pause_all = button(ui, t("توقف همه", "Pause all"), p, false).clicked();
            }
            if can_resume {
                resume_all = button(ui, t("ادامهٔ همه", "Resume all"), p, false).clicked();
            }
        };
        ui.add_space(6.);
        ui.horizontal_wrapped(|ui| {
            for (key, name, count) in [
                (Filter::All, t("همه", "All"), finished + jobs.len()),
                (Filter::Active, t("فعال", "Active"), busy),
                (Filter::Paused, t("متوقف", "Paused"), paused),
                (Filter::Done, t("کامل", "Complete"), finished),
                (Filter::Failed, t("ناموفق", "Failed"), failed),
            ] {
                let selected = self.transfers.filter == key;
                let label = format!("{name}  {count}");
                let foreground = if selected { p.accent } else { p.muted };
                let fill = if selected {
                    p.bg.lerp_to_gamma(p.accent, 0.14)
                } else {
                    p.bg
                };
                if ui
                    .add(
                        Button::new(display(&label, 14., foreground))
                            .fill(fill)
                            .stroke(Stroke::NONE)
                            .corner_radius(12),
                    )
                    .clicked()
                {
                    self.transfers.filter = key;
                }
            }
            if !small && (can_pause || can_resume) {
                ui.with_layout(opposite(fa), &mut bulk_controls);
            }
        });
        if small && (can_pause || can_resume) {
            ui.horizontal(bulk_controls);
        }
        if pause_all {
            self.downloads.pause(None);
            self.transfers.filter = Filter::All;
        }
        if resume_all {
            self.downloads.resume(None);
            self.transfers.filter = Filter::All;
        }
        ui.add_space(5.);
    }
    pub(super) fn downloads_view(&mut self, ui: &mut Ui, ctx: &Context) {
        let p = self.p();
        let fa = self.lib.preferences.persian;
        let t = |a, b| if fa { a } else { b };
        self.download_summary(ui);
        let filter = self.transfers.filter;
        let search = self.transfers.search.trim().to_lowercase();
        let mut action = None;
        let mut shown = 0;
        let matches = |title: &str, path: &Path| {
            search.is_empty()
                || title.to_lowercase().contains(&search)
                || path
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_lowercase()
                    .contains(&search)
        };
        for j in &self.downloads.jobs {
            let category = match j.status {
                Status::Paused => Filter::Paused,
                Status::Failed(_) => Filter::Failed,
                _ => Filter::Active,
            };
            if (filter != Filter::All && filter != category)
                || !matches(&j.item.title, &j.item.path)
            {
                continue;
            }
            if let Some(a) = ui
                .push_id(("job", j.item.id), |ui| Row::job(j).show(ui, p, fa))
                .inner
            {
                action = Some(a);
            }
            shown += 1;
        }
        if matches!(filter, Filter::Done | Filter::All) {
            for item in self.lib.downloads.iter().rev() {
                if !matches(&item.title, &item.path) {
                    continue;
                }
                if let Some(a) = ui
                    .push_id(("complete", &item.path), |ui| {
                        Row::done(item).show(ui, p, fa)
                    })
                    .inner
                {
                    action = Some(a);
                }
                shown += 1;
            }
        }
        if shown == 0 {
            if self.lib.downloads.is_empty() && self.downloads.jobs.is_empty() {
                self.empty(
                    ui,
                    Icon::Download,
                    t("فهرست دانلود خالی است", "No downloads yet"),
                    t(
                        "در صفحهٔ فیلم یا قسمت، کیفیت را انتخاب کنید و دانلود را بزنید.",
                        "Choose Download beside a movie or episode quality.",
                    ),
                );
            } else {
                self.empty(
                    ui,
                    Icon::Search,
                    t("نتیجه‌ای پیدا نشد", "No matching downloads"),
                    t(
                        "جست‌وجو یا فیلتر را تغییر دهید.",
                        "Try another search or filter.",
                    ),
                );
                if button(ui, t("نمایش همه", "Show all"), p, false).clicked() {
                    self.transfers.reset();
                }
            }
        }
        match action {
            Some(Action::Pause(id)) => {
                self.downloads.pause(Some(id));
                self.transfers.filter = Filter::All;
            }
            Some(Action::Resume(id)) => {
                self.downloads.resume(Some(id));
                self.transfers.filter = Filter::All;
                self.toast = Some(Toast::new(t("دانلود به صف برگشت", "Download queued")));
            }
            Some(Action::Play(path)) => self.open_local(path, ctx),
            Some(Action::Folder(path)) => {
                if path.parent().is_none_or(|dir| open::that(dir).is_err()) {
                    self.toast = Some(Toast::error(t("پوشه باز نشد", "Could not open folder")));
                }
            }
            Some(Action::Ask(request)) => self.transfers.confirm = Some(request),
            _ => {}
        }
        self.confirm_removal(ctx);
    }

    fn confirm_removal(&mut self, ctx: &Context) {
        let Some(removal) = self.transfers.confirm.clone() else {
            return;
        };
        let p = self.p();
        let fa = self.lib.preferences.persian;
        let t = |a, b| if fa { a } else { b };
        let (finished, title) = match &removal {
            Removal::Partial(id, title) => {
                if !self.downloads.jobs.iter().any(|j| j.item.id == *id) {
                    self.transfers.confirm = None;
                    return;
                }
                (false, title.as_str())
            }
            Removal::Finished(r) => (true, r.title.as_str()),
        };
        let mut delete = false;
        let mut hide = false;
        let mut cancel = false;
        let message = if finished {
            t(
                "حذف از فهرست، فایل را نگه می‌دارد. پاک کردن فایل از دیسک دائمی است.",
                "Removing this entry keeps the file. Deleting the file permanently removes it from disk.",
            )
        } else {
            t(
                "دانلود متوقف و فایل نیمه‌کاره پاک می‌شود. برای حفظ پیشرفت دانلود، انصراف را بزنید و دانلود را متوقف کنید.",
                "This removes the partial file. To keep your progress, cancel this dialog and pause the download.",
            )
        };
        let danger = if finished {
            t("پاک کردن فایل", "Delete file")
        } else {
            t("حذف دانلود", "Delete download")
        };
        let modal = Modal::new(Id::new("remove-download"))
            .frame(panel(p).inner_margin(22))
            .backdrop_color(Color32::from_black_alpha(165))
            .show(ctx, |ui| {
                ui.set_width(448.);
                ui.with_layout(direction(fa), |ui| {
                    ui.label(display(t("حذف دانلود؟", "Remove download?"), 22., p.text));
                    let (r, _) = ui.allocate_exact_size(vec2(448., 28.), Sense::hover());
                    paint_line(
                        ui.painter(),
                        r,
                        title,
                        16.,
                        true,
                        p.accent,
                        Align2::RIGHT_CENTER,
                    );
                    if let Removal::Finished(record) = &removal {
                        let (r, response) = ui.allocate_exact_size(vec2(448., 24.), Sense::hover());
                        let path = record.path.to_string_lossy();
                        text_fit(ui.painter(), r, &path, 13., p.muted, Align2::LEFT_CENTER);
                        response.on_hover_text(visual(&path));
                    }
                    paragraph(ui, message, 15., p.muted, fa);
                    ui.add_space(8.);
                    ui.horizontal_wrapped(|ui| {
                        delete = ui
                            .add(
                                Button::new(display(danger, 15., Color32::WHITE))
                                    .fill(Color32::from_rgb(185, 46, 68))
                                    .stroke(Stroke::NONE)
                                    .corner_radius(11),
                            )
                            .clicked();
                        if finished {
                            hide = button(ui, t("حذف از فهرست", "Remove from list"), p, false)
                                .clicked();
                        }
                        cancel = button(ui, t("انصراف", "Cancel"), p, false).clicked();
                    });
                });
            });
        if delete || hide {
            let result = match &removal {
                Removal::Partial(id, _) => self.downloads.remove(*id),
                Removal::Finished(r) => {
                    forget(&mut self.lib.downloads, r, delete).map(|_| Some(r.title.clone()))
                }
            };
            match result {
                Ok(Some(title)) => {
                    let text = if hide {
                        t("از فهرست حذف شد", "Removed from list")
                    } else {
                        t("دانلود حذف شد", "Download deleted")
                    };
                    self.toast = Some(Toast::action(text, &title, Icon::Trash));
                    self.save();
                }
                Ok(None) => {}
                Err(e) => self.toast = Some(Toast::error(e.message(fa))),
            }
            self.transfers.confirm = None;
        } else if cancel || modal.should_close() {
            self.transfers.confirm = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::downloads::Pending;

    #[test]
    fn card_clicks_target_the_correct_transfer() {
        let click = |width: f32, x, status| {
            let ctx = Context::default();
            install_fonts(&ctx);
            let pos = pos2(x, 38.);
            let job = Job::new(
                Pending {
                    id: 44,
                    title: "Frisco King · قسمت ۱".into(),
                    path: "S01E01.mkv".into(),
                    ..Default::default()
                },
                status,
            );
            let mut action = None;
            for pressed in [None, Some(true), Some(false)] {
                let mut events = vec![Event::PointerMoved(pos)];
                if let Some(pressed) = pressed {
                    events.push(Event::PointerButton {
                        pos,
                        pressed,
                        button: PointerButton::Primary,
                        modifiers: Modifiers::NONE,
                    });
                }
                let input = RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 420.))),
                    events,
                    ..Default::default()
                };
                let _ = ctx.run(input, |ctx| {
                    CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
                        action = Row::job(&job).show(ui, palette(false), true);
                    });
                });
            }
            action
        };
        for width in [590., 1130.] {
            assert!(matches!(
                click(width, 90., Status::Running),
                Some(Action::Pause(44))
            ));
            assert!(matches!(
                click(width, 90., Status::Paused),
                Some(Action::Resume(44))
            ));
            assert!(matches!(
                click(width, 37., Status::Paused),
                Some(Action::Ask(Removal::Partial(44, _)))
            ));
        }
    }

    #[test]
    fn list_removal_and_permanent_delete_are_separate() {
        let path = std::env::current_dir()
            .unwrap()
            .join(format!("download-test-{}-complete.mp4", std::process::id()));
        let mut f = std::fs::File::create_new(&path).unwrap();
        std::io::Write::write_all(&mut f, b"test").unwrap();
        drop(f);
        let item = DownloadRecord {
            path: path.clone(),
            size: 4,
            ..Default::default()
        };
        let mut list = vec![item.clone()];
        forget(&mut list, &item, false).unwrap();
        assert!(path.exists() && list.is_empty());
        list.push(item.clone());
        std::fs::write(&path, b"changed").unwrap();
        assert!(forget(&mut list, &item, true).is_err());
        assert!(path.exists() && list.len() == 1);
        std::fs::write(&path, b"test").unwrap();
        forget(&mut list, &item, true).unwrap();
        assert!(!path.exists() && list.is_empty());
    }
    #[test]
    fn download_screens() {
        let root = std::env::var_os("CCLOUD_PREVIEW_DATA").map(PathBuf::from);
        let ctx = Context::default();
        let mut app = App::from_context(&ctx, Library::default(), false);
        app.page = Page::Downloads;
        let mut renderer = crate::qa::Renderer::default();
        for (i, (title, file, state, bytes, total)) in [
            (
                "فریسکو کینگ · قسمت ۱",
                "Frisco King S01E01.mkv",
                Status::Running,
                837,
                1420,
            ),
            (
                "مأموریت در شب",
                "Night Mission.mp4",
                Status::Paused,
                267,
                876,
            ),
            (
                "سفر به شمال · قسمت ۳",
                "North S02E03.mkv",
                Status::Failed(Problem::Network),
                42,
                641,
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let pending = Pending {
                id: i as u64 + 1,
                title: title.into(),
                quality: if i == 0 {
                    "1080p MKV".into()
                } else {
                    "720p".into()
                },
                path: PathBuf::from(file),
                total: Some(total * 1024 * 1024),
                ..Default::default()
            };
            let mut j = Job::new(pending, state);
            j.bytes = bytes * 1024 * 1024;
            if i == 0 {
                j.speed = 5.8 * 1024. * 1024.;
            }
            app.downloads.jobs.push(j);
        }
        let item = DownloadRecord {
            title: "گشت روح".into(),
            path: PathBuf::from("Downloads/Soul Patrol.mkv"),
            size: 1722 * 1024 * 1024,
            quality: "1080p".into(),
        };
        app.lib.downloads.push(item.clone());
        for (w, h, fa, name) in [
            (1440, 970, true, "downloads"),
            (820, 680, true, "compact-transfers"),
            (860, 740, false, "english-transfers"),
            (1180, 800, false, "remove-download"),
        ] {
            app.lib.preferences.persian = fa;
            app.lib.preferences.theme = if fa { Theme::Dark } else { Theme::Light };
            if name == "remove-download" {
                app.transfers.confirm = Some(Removal::Finished(item.clone()));
            }
            let input = || RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(w as f32, h as f32))),
                ..Default::default()
            };
            for i in 0..3 {
                let out = ctx.run(input(), |ctx| app.draw(ctx));
                assert!(!out.shapes.is_empty());
                if let Some(dir) = &root {
                    let image = renderer.render(&ctx, out, w, h);
                    if i == 2 {
                        image.save(dir.join(format!("{name}.png"))).unwrap();
                    }
                }
            }
        }
        assert_eq!(app.downloads.jobs.len(), 3);
        assert!(app.lib.downloads.len() == 1);
    }
}
