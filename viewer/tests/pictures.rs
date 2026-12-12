//! Renders the window without a display.

use std::process::Command;
use std::time::Duration;

use eframe::egui::{Color32, Event, Frame, RichText, TextWrapMode, pos2};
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

/// Runs an example and saves a picture of its output in `docs/`.
fn terminal(example: &str) {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/..");
    let output = Command::new("cargo")
        .args(["run", "--quiet", "--release", "--example", example])
        .current_dir(root)
        .output()
        .expect("cargo is installed");
    assert!(output.status.success(), "{example} failed");

    let command = format!("$ task run:{example}");
    let text = String::from_utf8(output.stdout).expect("is text");
    let mut harness = Harness::builder()
        .with_pixels_per_point(1.5)
        .wgpu()
        .build_ui(move |ui| {
            let line =
                |text: &str, colour| RichText::new(text).monospace().size(11.0).color(colour);

            Frame::new()
                .fill(Color32::from_rgb(11, 12, 17))
                .inner_margin(18.0)
                .show(ui, |ui| {
                    ui.style_mut().wrap_mode = Some(TextWrapMode::Extend);
                    ui.label(line(&command, Color32::from_rgb(238, 196, 122)));
                    ui.label(line(text.trim_end(), Color32::from_rgb(210, 214, 224)));
                });
        });
    harness.fit_contents();

    let image = harness.render().expect("needs a graphics adapter");
    // The harness adds an empty border of 8 points.
    let (width, height) = (image.width() - 24, image.height() - 24);
    image::imageops::crop_imm(&image, 12, 12, width, height)
        .to_image()
        .save(format!("{root}/docs/{example}.png"))
        .expect("docs/ is writable");
}

/// Writes the pictures for the README. Run with `task viewer:pictures`.
#[test]
#[ignore = "needs a graphics adapter and writes to docs/"]
fn writes_the_pictures() {
    picture("star", &[], None);
    picture("talbot", &["Grating", "One colour"], None);
    picture("poisson", &["Disc"], None);
    picture("phase", &["Round hole", "One colour", "Phase"], Some(560.0));
    terminal("airy_disc");
    terminal("lens");
    terminal("talbot_carpet");
}
