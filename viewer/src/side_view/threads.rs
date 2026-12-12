//! Computes the side view in the background, on as many cores as there are.

use std::ops::Range;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;

use eframe::egui::Context;
use num_complex::Complex;
use wave_optics::Propagator;

use super::{Column, STEPS, centre_line, distance, strides};
use crate::scene::SIZE;
use crate::simulation::Source;

/// Number of neighbouring columns that one thread computes in a row.
const CHUNK: usize = 10;

/// A side view that grows in the background. Stops when dropped.
pub struct SideView {
    /// Finished columns.
    columns: Receiver<Column>,
    /// Tells the threads to stop.
    cancelled: Arc<AtomicBool>,
}

impl SideView {
    /// Starts to compute the side view of `sources`. Repaints `ctx` whenever columns are
    /// finished.
    pub fn start(sources: Arc<Vec<Source>>, ctx: Context) -> Self {
        let cancelled = Arc::new(AtomicBool::new(false));
        let (sender, columns) = channel();
        let side_view = Self {
            columns,
            cancelled: Arc::clone(&cancelled),
        };

        thread::spawn(move || {
            // `Screen` reports an impossible geometry, so the side view just stays empty.
            let Ok(strides) = strides(&sources) else {
                return;
            };
            let next = AtomicUsize::new(0);
            let work = Work {
                sources: &sources,
                strides,
                next,
                cancelled: &cancelled,
                ctx: &ctx,
            };

            // Two cores stay free for the window.
            let cores = thread::available_parallelism().map_or(1, usize::from);

            thread::scope(|scope| {
                for _ in 0..cores.saturating_sub(2).max(1) {
                    let sender = sender.clone();
                    let work = &work;
                    scope.spawn(move || work.run(&sender));
                }
            });
        });

        side_view
    }

    /// Returns the columns that were finished since the last call.
    pub fn finished(&mut self) -> Vec<Column> {
        self.columns.try_iter().collect()
    }
}

impl Drop for SideView {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }
}

/// What the threads share.
struct Work<'a> {
    /// The light behind the object.
    sources: &'a [Source],
    /// The step from one column to the next for every source.
    strides: Vec<Propagator<f32>>,
    /// The first column that no thread computes yet.
    next: AtomicUsize,
    /// Set when nobody needs the result any more.
    cancelled: &'a AtomicBool,
    /// The window to repaint.
    ctx: &'a Context,
}

impl Work<'_> {
    /// Computes columns until none are left or nobody needs them any more.
    fn run(&self, sender: &Sender<Column>) {
        loop {
            let start = self.next.fetch_add(CHUNK, Ordering::Relaxed);

            if start >= STEPS
                || self
                    .chunk(start..(start + CHUNK).min(STEPS), sender)
                    .is_none()
            {
                return;
            }
        }
    }

    /// Computes neighbouring columns. Returns nothing if the side view is not needed any more.
    fn chunk(&self, steps: Range<usize>, sender: &Sender<Column>) -> Option<()> {
        let mut columns = vec![vec![[0.0; 3]; SIZE]; steps.len()];

        for (source, stride) in self.sources.iter().zip(&self.strides) {
            let mut field = source.at(distance(steps.start)).ok()?;
            let mut scratch = vec![Complex::ZERO; stride.scratch_len()];

            for (index, column) in columns.iter_mut().enumerate() {
                if self.cancelled.load(Ordering::Relaxed) {
                    return None;
                }
                if index > 0 {
                    stride.apply_with_scratch(&mut field, &mut scratch);
                }

                source.expose(&field[centre_line()], column);
            }
        }

        for (step, light) in steps.zip(columns) {
            sender.send(Column { step, light }).ok()?;
        }

        self.ctx.request_repaint();
        Some(())
    }
}
