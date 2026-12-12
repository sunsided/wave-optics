//! Interactive window into the `wave-optics` crate.

use eframe::egui;
use wave_optics_viewer::Viewer;

/// Opens the window.
fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1440.0, 900.0])
            .with_min_inner_size([960.0, 640.0])
            .with_title("wave-optics"),
        ..Default::default()
    };

    eframe::run_native(
        "wave-optics",
        options,
        Box::new(|cc| Ok(Box::new(Viewer::new(&cc.egui_ctx)))),
    )
}
