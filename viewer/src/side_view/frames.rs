//! Computes the side view in small portions between frames, because a browser has no threads.

use std::sync::Arc;

use eframe::egui::Context;
use num_complex::Complex;
use wave_optics::Propagator;

use super::{Column, STEPS, centre_line, strides};
use crate::scene::SIZE;
use crate::simulation::Source;

/// Fields to propagate in each frame. More finish earlier, but make the window stutter.
const PORTION: usize = 6;

/// Light of one wavelength on its way.
struct Traveller {
    /// The field at the next column.
    field: Vec<Complex<f32>>,
    /// The way to the column after it.
    stride: Propagator<f32>,
}

/// A side view that grows with every frame.
pub struct SideView {
    /// The light behind the object.
    sources: Arc<Vec<Source>>,
    /// The window to repaint.
    ctx: Context,
    /// The next column.
    step: usize,
    /// The light of all wavelengths. Nothing until the second frame: while a slider moves, every frame starts a new side view.
    travelling: Option<Vec<Traveller>>,
    /// Whether the first frame is over.
    settled: bool,
}

impl SideView {
    /// Starts to compute the side view of `sources`. Repaints `ctx` until it is complete.
    pub fn start(sources: Arc<Vec<Source>>, ctx: Context) -> Self {
        Self {
            sources,
            ctx,
            step: 0,
            travelling: None,
            settled: false,
        }
    }

    /// Computes and returns the columns for this frame.
    pub fn finished(&mut self) -> Vec<Column> {
        if self.step >= STEPS || self.sources.is_empty() {
            return Vec::new();
        }

        self.ctx.request_repaint();

        if !std::mem::replace(&mut self.settled, true) {
            return Vec::new();
        }

        let count = (PORTION / self.sources.len()).max(1).min(STEPS - self.step);
        (0..count).filter_map(|_| self.column()).collect()
    }

    /// Returns the next column, or nothing if the geometry is impossible. `Screen` reports that.
    fn column(&mut self) -> Option<Column> {
        if self.travelling.is_none() {
            let strides = strides(&self.sources).ok()?;
            let fields = self.sources.iter().map(Source::field);
            self.travelling = Some(
                fields
                    .zip(strides)
                    .map(|(field, stride)| Traveller { field, stride })
                    .collect(),
            );
        }

        let mut light = vec![[0.0; 3]; SIZE];
        for (source, traveller) in self.sources.iter().zip(self.travelling.as_mut()?) {
            source.expose(&traveller.field[centre_line()], &mut light);
            traveller.stride.apply(&mut traveller.field);
        }

        let step = self.step;
        self.step += 1;
        Some(Column { step, light })
    }
}
