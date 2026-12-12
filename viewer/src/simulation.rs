//! Computes how light travels from a scene to a screen.

use num_complex::Complex;
use wave_optics::{Error, Grid, Propagator};

use crate::colour::Light;
use crate::scene::{Band, PITCH, SIZE, Scene, lens};

/// Number of wavelengths that make up white light. A browser has only one core for them.
pub const BANDS: u32 = if cfg!(target_arch = "wasm32") { 6 } else { 10 };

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
    /// Returns the sources for all wavelengths of `scene`.
    ///
    /// # Errors
    ///
    /// Fails if the scene has an impossible geometry.
    pub fn all(scene: &Scene) -> Result<Vec<Self>, Error> {
        let grid = Grid::square(SIZE, PITCH)?;
        let mask = scene.mask(&grid);

        Ok(parallel(&scene.bands(BANDS), |&band| {
            let mut field = mask.clone();

            if scene.has_lens() {
                for (value, delay) in field.iter_mut().zip(lens(&grid, band.wavelength)) {
                    *value *= delay;
                }
            }

            Self { band, grid, field }
        }))
    }

    /// Returns the field right behind the object.
    #[cfg(any(target_arch = "wasm32", test))]
    pub fn field(&self) -> Vec<Complex<f32>> {
        self.field.clone()
    }

    /// Returns the field after travelling `z` metres.
    ///
    /// # Errors
    ///
    /// Fails if the source has an impossible geometry.
    pub fn at(&self, z: f64) -> Result<Vec<Complex<f32>>, Error> {
        let mut field = self.field.clone();
        self.stride(z)?.apply(&mut field);

        Ok(field)
    }

    /// Returns the propagator over `z` metres for this wavelength.
    ///
    /// # Errors
    ///
    /// Fails if the source has an impossible geometry.
    pub fn stride(&self, z: f64) -> Result<Propagator<f32>, Error> {
        Propagator::angular_spectrum(&self.grid, self.band.wavelength, z)
    }

    /// Adds the brightness of `field` to a picture.
    pub fn expose(&self, field: &[Complex<f32>], picture: &mut [Light]) {
        for (pixel, value) in picture.iter_mut().zip(field) {
            for (part, colour) in pixel.iter_mut().zip(self.band.colour) {
                *part += value.norm_sqr() * colour;
            }
        }
    }
}

/// Applies `work` to every item, each in its own thread.
#[cfg(not(target_arch = "wasm32"))]
pub fn parallel<T: Sync, R: Send>(items: &[T], work: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let work = &work;

    std::thread::scope(|scope| {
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

/// Applies `work` to every item. A browser has no threads to share the work.
#[cfg(target_arch = "wasm32")]
pub fn parallel<T, R>(items: &[T], work: impl Fn(&T) -> R) -> Vec<R> {
    items.iter().map(work).collect()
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::colour::peak;
    use crate::scene::{Shape, focal_length};

    /// White light through nothing but open space stays white.
    #[test]
    fn bands_add_up_to_white() {
        for count in [6, BANDS] {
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
        let sources = Source::all(&scene).expect("valid");
        let screen = Screen::new(&sources, focal_length()).expect("valid");
        let centre = peak(screen.light[SIZE / 2 * SIZE + SIZE / 2]);

        let area = std::f64::consts::PI * scene.radius.powi(2);
        let theory = (area / (scene.nm * 1e-9 * focal_length())).powi(2) as f32;

        assert!(
            (centre / theory - 1.0).abs() < 0.03,
            "{centre} instead of {theory}"
        );
    }
}
