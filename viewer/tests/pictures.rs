//! Renders the window without a display.

use std::time::Duration;

use eframe::egui::{Event, pos2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use wave_optics_viewer::Viewer;

/// Clicks on the named controls, drags the screen to a position in the window, waits for the side view and saves a picture in `docs/`.
fn picture(name: &str, clicks: &[&str], screen: Option<f32>) {
    let mut harness = Harness::builder()
        .with_size([1440.0, 900.0])
        .wgpu()
        .build_eframe(|cc| Viewer::new(&cc.egui_ctx));
    harness.run_steps(2);

    for &label in clicks {
        harness.get_by_label(label).click();
        harness.run_steps(2);
    }

    if let Some(x) = screen {
        harness.drag_at(pos2(x, 700.0));
        harness.step();
        harness.drop_at(pos2(x, 700.0));
        harness.step();
    }

    harness.event(Event::PointerGone);

    // The side view arrives from other threads.
    for _ in 0..100 {
        std::thread::sleep(Duration::from_millis(50));
        harness.step();
    }

    let image = harness.render().expect("needs a graphics adapter");
    let path = format!("{}/../docs/{name}.png", env!("CARGO_MANIFEST_DIR"));
    image.save(path).expect("docs/ is writable");
}

/// Writes the pictures for the README. Run with `task viewer:pictures`.
#[test]
#[ignore = "needs a graphics adapter and writes to docs/"]
fn writes_the_pictures() {
    picture("star", &[], None);
    picture("talbot", &["Grating", "One colour"], None);
    picture("poisson", &["Disc"], None);
    picture("phase", &["Round hole", "One colour", "Phase"], Some(560.0));
}
