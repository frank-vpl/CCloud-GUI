#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod api;
mod app;
mod cinema;
mod downloads;
mod film;
mod images;
mod model;
mod playback_window;
mod player;
#[cfg(test)]
mod qa;
mod rtl;
mod toast;
mod ui;

fn main() -> eframe::Result<()> {
    let icon = image::load_from_memory(include_bytes!("../assets/logo.png"))
        .expect("app icon")
        .thumbnail(128, 128)
        .into_rgba8();
    let opts = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("CCloud GUI")
            .with_inner_size([1280., 820.])
            .with_min_inner_size([820., 560.])
            .with_decorations(false)
            .with_icon(eframe::egui::IconData {
                width: icon.width(),
                height: icon.height(),
                rgba: icon.into_raw(),
            }),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    eframe::run_native(
        "CCloud GUI",
        opts,
        Box::new(|cc| Ok(Box::new(app::App::new(cc)))),
    )
}
