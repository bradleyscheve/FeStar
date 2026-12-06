// Hide the console window on Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod app_icon;
mod external;
mod finder_ui;
mod light_curve;
mod loader;
mod observers_ui;
mod phase_ui;
mod prefs;
mod search_ui;
mod spectra_ui;
mod startup;
mod task;
mod theme;
mod tools_ui;
mod updater;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("FeStar")
            .with_icon(std::sync::Arc::new(app_icon::icon(256)))
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([800.0, 500.0]),
        ..Default::default()
    };
    // A file given on the command line (or via Windows "Open with") is loaded at startup.
    let open_file = std::env::args_os().nth(1).map(std::path::PathBuf::from);
    // Tries DirectX 12 / Vulkan first and falls back to OpenGL if the graphics
    // driver fails, instead of closing without a word.
    startup::run(options, open_file)
}
