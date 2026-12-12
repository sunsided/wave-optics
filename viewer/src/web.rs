//! Runs the viewer in `<canvas id="viewer">` of `index.html`.

use eframe::wasm_bindgen::JsCast as _;
use eframe::web_sys::{self, HtmlCanvasElement};
use wave_optics_viewer::Viewer;

/// Starts the viewer. The page shows `#status` until then, or the error.
pub fn start() {
    wasm_bindgen_futures::spawn_local(async {
        let result = run().await;
        let document = web_sys::window().and_then(|window| window.document());
        let Some(status) = document.and_then(|page| page.get_element_by_id("status")) else {
            return;
        };

        match result {
            Ok(()) => status.remove(),
            Err(error) => status.set_text_content(Some(&format!("The viewer failed: {error}"))),
        }
    });
}

/// Hands the canvas to the viewer.
async fn run() -> Result<(), String> {
    let canvas = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|page| page.get_element_by_id("viewer"))
        .and_then(|element| element.dyn_into::<HtmlCanvasElement>().ok())
        .ok_or("the page has no canvas")?;

    eframe::WebRunner::new()
        .start(
            canvas,
            options(),
            Box::new(|cc| Ok(Box::new(Viewer::new(&cc.egui_ctx)))),
        )
        .await
        .map_err(|error| format!("{error:?}"))
}

/// Returns options that draw with `WebGL2` only. `WebGPU` in Chrome on Linux can fail when it
/// creates the device and leave a black canvas.
fn options() -> eframe::WebOptions {
    let mut setup = eframe::egui_wgpu::WgpuSetupCreateNew::without_display_handle();
    setup.instance_descriptor.backends = eframe::wgpu::Backends::GL;

    eframe::WebOptions {
        wgpu_options: eframe::egui_wgpu::WgpuConfiguration {
            wgpu_setup: eframe::egui_wgpu::WgpuSetup::CreateNew(setup),
            ..Default::default()
        },
        ..Default::default()
    }
}
