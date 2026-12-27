#![windows_subsystem = "windows"]

use eframe::egui;

mod config;
mod glyphs;
mod inject;
mod lan;
mod pages;
mod theme;
mod ui;
mod view;

const LOGO_BYTES: &[u8] = include_bytes!("../assets/logo.png");

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Ghost of Tsushima - Co-op Story")
            .with_inner_size([1228.0, 820.0])
            .with_min_inner_size([960.0, 640.0])
            .with_icon(load_icon())
            .with_decorations(false)
            .with_transparent(false),
        ..Default::default()
    };
    eframe::run_native(
        "Ghost of Tsushima - Co-op Story",
        options,
        Box::new(|cc| {
            theme::install_fonts(&cc.egui_ctx);
            Ok(Box::new(ui::LauncherApp::new(cc)))
        }),
    )
}

fn load_icon() -> egui::IconData {
    let img = image::load_from_memory(LOGO_BYTES).expect("failed to decode logo.png");
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    let raw = rgba.into_raw();
    egui::IconData { rgba: raw, width: w, height: h }
}
