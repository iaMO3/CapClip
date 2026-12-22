#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod locale;
mod marks;
mod media;
mod model;
mod preview;
mod ui;

fn main() -> eframe::Result {
    let icon = image::load_from_memory(include_bytes!(
        "../../src/Filee.App/Assets/Icons/capclip.png"
    ))
    .expect("embedded app icon")
    .into_rgba8();
    let (width, height) = icon.dimensions();
    let viewport = eframe::egui::ViewportBuilder::default()
        .with_title("CapClip")
        .with_inner_size([720.0, 495.0])
        .with_decorations(false)
        .with_min_inner_size([560.0, 420.0])
        .with_icon(eframe::egui::IconData {
            rgba: icon.into_raw(),
            width,
            height,
        });
    eframe::run_native(
        "CapClip",
        eframe::NativeOptions {
            viewport,
            ..Default::default()
        },
        Box::new(|cc| Ok(Box::new(ui::CapClip::new(cc)))),
    )
}
