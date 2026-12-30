#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod api;
mod app;
mod cinema;
mod downloads;
mod film;
mod images;
mod keep_awake;
mod model;
mod playback_window;
mod player;
#[cfg(test)]
mod qa;
mod rtl;
mod toast;
mod ui;
mod window_frame;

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
    let result = eframe::run_native(
        "CCloud GUI",
        opts,
        Box::new(|cc| Ok(Box::new(app::App::new(cc)))),
    );
    if let Err(error) = &result {
        let log = std::env::temp_dir().join("ccloud-error.log");
        let _ = std::fs::write(
            &log,
            format!(
                "CCloud {} failed to start: {error}\n",
                env!("CARGO_PKG_VERSION")
            ),
        );
    }
    result
}
