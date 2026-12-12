//! Computes the pictures from a scene, on as many cores as there are.

use std::ops::Range;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;

use eframe::egui::Context;
use num_complex::Complex;
use wave_optics::{Error, Grid, Propagator};

use crate::colour::Light;
use crate::scene::{Band, PITCH, SIZE, Scene, furthest, lens};

/// Number of distances in the side view.
pub const STEPS: usize = 240;

/// Number of neighbouring columns that one thread computes in a row. Going on from the previous
/// column is twice as fast as starting from the object.
const CHUNK: usize = 10;

/// Number of wavelengths that make up white light in the side view.
const SIDE_BANDS: u32 = 8;

/// Number of wavelengths that make up white light on the screen.
pub const SCREEN_BANDS: u32 = 12;

/// Returns the distance in metres of a column in the side view.
pub fn distance(step: usize) -> f64 {
    furthest() * step as f64 / (STEPS - 1) as f64
}

/// Light of one wavelength behind the object, ready to travel.
pub struct Source {
    /// The wavelength and its colour.
    band: Band,
    /// Where the samples are.
    grid: Grid,
    /// The field right behind the object.
    field: Vec<Complex<f32>>,
}

impl Source {
    /// Returns the sources for all wavelengths of `scene`, or `bands` of them for white light.
    ///
    /// # Errors
    ///
    /// Fails if the scene has an impossible geometry.
    pub fn all(scene: &Scene, bands: u32) -> Result<Vec<Self>, Error> {
        let grid = Grid::square(SIZE, PITCH)?;
        let mask = scene.mask(&grid);

        Ok(parallel(&scene.bands(bands), |&band| {
            let mut field = mask.clone();

            if scene.has_lens() {
                for (value, delay) in field.iter_mut().zip(lens(&grid, band.wavelength)) {
                    *value *= delay;
                }
            }

            Self { band, grid, field }
        }))
    }

    /// Returns the field after travelling `z` metres.
    fn at(&self, z: f64) -> Result<Vec<Complex<f32>>, Error> {
        let mut field = self.field.clone();
        Propagator::angular_spectrum(&self.grid, self.band.wavelength, z)?.apply(&mut field);

        Ok(field)
    }

    /// Adds the brightness of `field` to a picture.
    fn expose(&self, field: &[Complex<f32>], picture: &mut [Light]) {
        for (pixel, value) in picture.iter_mut().zip(field) {
            for (part, colour) in pixel.iter_mut().zip(self.band.colour) {
                *part += value.norm_sqr() * colour;
            }
        }
    }
}

/// Applies `work` to every item, each in its own thread.
fn parallel<T: Sync, R: Send>(items: &[T], work: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let work = &work;

    thread::scope(|scope| {
        let threads: Vec<_> = items
            .iter()
            .map(|item| scope.spawn(move || work(item)))
            .collect();

        threads
            .into_iter()
            .map(|thread| {
                thread
                    .join()
                    .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
            })
            .collect()
    })
}

/// The light that arrives on a screen.
pub struct Screen {
    /// Colour and brightness of every pixel. The incoming light has brightness 1.
    pub light: Vec<Light>,
    /// The field, if the light has a single wavelength.
    pub field: Option<Vec<Complex<f32>>>,
}

impl Screen {
    /// Returns the light on a screen `z` metres behind the object.
    ///
    /// # Errors
    ///
    /// Fails if the sources have an impossible geometry.
    pub fn new(sources: &[Source], z: f64) -> Result<Self, Error> {
        let mut fields = parallel(sources, |source| source.at(z))
            .into_iter()
            .collect::<Result<Vec<_>, _>>()?;
        let mut light = vec![[0.0; 3]; SIZE * SIZE];

        for (source, field) in sources.iter().zip(&fields) {
            source.expose(field, &mut light);
        }

        let field = if fields.len() == 1 {
            fields.pop()
        } else {
            None
        };

        Ok(Self { light, field })
    }
}

/// One column of the side view.
pub struct Column {
    /// Index of the distance.
    pub step: usize,
    /// The light along the horizontal line through the centre of the screen.
    pub light: Vec<Light>,
}

/// Computes the side view in the background. Stops when dropped.
pub struct SideView {
    /// Finished columns.
    columns: Receiver<Column>,
    /// Tells the threads to stop.
    cancelled: Arc<AtomicBool>,
}

impl SideView {
    /// Starts to compute the side view of `scene`. Repaints `ctx` whenever columns are finished.
    pub fn start(scene: Scene, ctx: Context) -> Self {
        let cancelled = Arc::new(AtomicBool::new(false));
        let (sender, columns) = channel();
        let side_view = Self {
            columns,
            cancelled: Arc::clone(&cancelled),
        };

        thread::spawn(move || {
            // `Screen` reports an impossible geometry, so the side view just stays empty.
            let Ok(work) = Work::new(&scene, &cancelled, &ctx) else {
                return;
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
    pub fn finished(&self) -> impl Iterator<Item = Column> {
        self.columns.try_iter()
    }
}

impl Drop for SideView {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }
}

/// What the threads of the side view share.
struct Work<'a> {
    /// The light behind the object.
    sources: Vec<Source>,
    /// The step from one column to the next for every source.
    strides: Vec<Propagator<f32>>,
    /// The first column that no thread computes yet.
    next: AtomicUsize,
    /// Set when nobody needs the result any more.
    cancelled: &'a AtomicBool,
    /// The window to repaint.
    ctx: &'a Context,
}

impl<'a> Work<'a> {
    /// Prepares the side view of `scene`.
    fn new(scene: &Scene, cancelled: &'a AtomicBool, ctx: &'a Context) -> Result<Self, Error> {
        let sources = Source::all(scene, SIDE_BANDS)?;
        let strides = parallel(&sources, |source| {
            Propagator::angular_spectrum(&source.grid, source.band.wavelength, distance(1))
        });

        Ok(Self {
            strides: strides.into_iter().collect::<Result<_, _>>()?,
            sources,
            next: AtomicUsize::new(0),
            cancelled,
            ctx,
        })
    }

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
        let centre = SIZE / 2 * SIZE..(SIZE / 2 + 1) * SIZE;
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

                source.expose(&field[centre.clone()], column);
            }
        }

        for (step, light) in steps.zip(columns) {
            sender.send(Column { step, light }).ok()?;
        }

        self.ctx.request_repaint();
        Some(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::colour::peak;
    use crate::scene::{Shape, focal_length};

    /// Returns the light on a screen for a scene with a single wavelength.
    fn screen(scene: &Scene, z: f64) -> Screen {
        let sources = Source::all(scene, 1).expect("valid");
        Screen::new(&sources, z).expect("valid")
    }

    /// White light through nothing but open space stays white.
    #[test]
    fn bands_add_up_to_white() {
        for count in [SIDE_BANDS, SCREEN_BANDS] {
            let total = Scene::default()
                .bands(count)
                .iter()
                .fold([0.0; 3], |sum: Light, band| {
                    std::array::from_fn(|i| sum[i] + band.colour[i])
                });

            assert!(
                total.iter().all(|part| (part - 1.0).abs() < 1e-5),
                "{total:?}"
            );
        }
    }

    /// The brightness in the focus of the lens follows from the area of the hole.
    #[test]
    fn lens_focuses_at_its_focal_length() {
        let scene = Scene {
            shape: Shape::Round,
            white: false,
            ..Scene::default()
        };
        let centre = peak(screen(&scene, focal_length()).light[SIZE / 2 * SIZE + SIZE / 2]);

        let area = std::f64::consts::PI * scene.radius.powi(2);
        let theory = (area / (scene.nm * 1e-9 * focal_length())).powi(2) as f32;

        assert!(
            (centre / theory - 1.0).abs() < 0.03,
            "{centre} instead of {theory}"
        );
    }

    /// The side view is complete and shows the same light as the screen.
    #[test]
    fn side_view_matches_the_screen() {
        let scene = Scene {
            white: false,
            ..Scene::default()
        };
        let view = SideView::start(scene, Context::default());
        let mut columns: Vec<_> = view.columns.iter().take(STEPS).collect();
        columns.sort_by_key(|column| column.step);
        assert!(columns.iter().map(|column| column.step).eq(0..STEPS));

        // The last column of a chunk has the largest rounding error.
        let step = 2 * STEPS / 3 - 1;
        let light = screen(&scene, distance(step)).light;
        let row = &light[SIZE / 2 * SIZE..(SIZE / 2 + 1) * SIZE];
        let brightest = row.iter().copied().map(peak).fold(0.0, f32::max);

        for (a, b) in columns[step].light.iter().zip(row) {
            assert!(
                (peak(*a) - peak(*b)).abs() < 1e-3 * brightest,
                "{a:?} {b:?}"
            );
        }
    }
}
