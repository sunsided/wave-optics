//! Computes the side view: the light along the centre line of the screen at many distances.

use wave_optics::{Error, Propagator};

use crate::colour::Light;
use crate::scene::{SIZE, furthest};
use crate::simulation::{Source, parallel};

#[cfg(any(target_arch = "wasm32", test))]
mod frames;
#[cfg(not(target_arch = "wasm32"))]
mod threads;

#[cfg(target_arch = "wasm32")]
pub use frames::SideView;
#[cfg(not(target_arch = "wasm32"))]
pub use threads::SideView;

/// Number of distances in the side view. A browser has only one core for them.
pub const STEPS: usize = if cfg!(target_arch = "wasm32") {
    120
} else {
    240
};

/// One column of the side view.
pub struct Column {
    /// Index of the distance.
    pub step: usize,
    /// The light along the horizontal line through the centre of the screen.
    pub light: Vec<Light>,
}

/// Returns the distance in metres of a column.
pub fn distance(step: usize) -> f64 {
    furthest() * step as f64 / (STEPS - 1) as f64
}

/// Returns the step from one column to the next for every source. Going on from the previous
/// column is twice as fast as starting from the object.
fn strides(sources: &[Source]) -> Result<Vec<Propagator<f32>>, Error> {
    parallel(sources, |source| source.stride(distance(1)))
        .into_iter()
        .collect()
}

/// Returns the samples on the centre line of the screen.
fn centre_line() -> std::ops::Range<usize> {
    SIZE / 2 * SIZE..(SIZE / 2 + 1) * SIZE
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use eframe::egui::Context;

    use super::*;
    use crate::colour::peak;
    use crate::scene::Scene;
    use crate::simulation::Screen;

    /// Asserts that the columns are complete and show the same light as the screen.
    fn assert_matches_the_screen(sources: &[Source], mut columns: Vec<Column>) {
        columns.sort_by_key(|column| column.step);
        assert!(columns.iter().map(|column| column.step).eq(0..STEPS));

        for step in [0, STEPS / 2, STEPS - 1] {
            let screen = Screen::new(sources, distance(step)).expect("valid");
            let row = &screen.light[centre_line()];
            let brightest = row.iter().copied().map(peak).fold(0.0, f32::max);

            for (a, b) in columns[step].light.iter().zip(row) {
                assert!(
                    (peak(*a) - peak(*b)).abs() < 2e-3 * brightest,
                    "{step}: {a:?} {b:?}"
                );
            }
        }
    }

    /// Returns light of a single wavelength.
    fn sources() -> Arc<Vec<Source>> {
        let scene = Scene {
            white: false,
            ..Scene::default()
        };
        Arc::new(Source::all(&scene).expect("valid"))
    }

    /// The computation on many cores is right.
    #[test]
    fn threads_match_the_screen() {
        let sources = sources();
        let mut view = threads::SideView::start(Arc::clone(&sources), Context::default());
        let mut columns = Vec::new();

        while columns.len() < STEPS {
            columns.extend(view.finished());
            std::thread::yield_now();
        }

        assert_matches_the_screen(&sources, columns);
    }

    /// The computation between frames, as in the browser, is right.
    #[test]
    fn frames_match_the_screen() {
        let sources = sources();
        let mut view = frames::SideView::start(Arc::clone(&sources), Context::default());
        let columns = (0..STEPS + 2).flat_map(|_| view.finished()).collect();

        assert_matches_the_screen(&sources, columns);
    }
}
