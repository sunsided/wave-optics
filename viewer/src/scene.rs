//! What the light passes, and which light it is.

use std::f64::consts::PI;

use num_complex::Complex;
use wave_optics::{Grid, aperture, critical_distance};

use crate::colour::{Light, spectral};

/// Samples along each side of the simulated field.
pub const SIZE: usize = 512;

/// Distance between two samples in metres.
pub const PITCH: f64 = 5e-6;

/// Shortest and longest wavelength in nm that can be chosen.
pub const WAVELENGTHS: std::ops::RangeInclusive<f64> = 420.0..=700.0;

/// Period of the grating in metres. It divides the width of the field, so the periodic
/// simulation continues the grating without a seam.
const PERIOD: f64 = 80e-6;

/// Returns the longest distance in metres that the grid resolves for all wavelengths.
pub fn furthest() -> f64 {
    critical_distance(SIZE, PITCH, *WAVELENGTHS.end() * 1e-9)
}

/// Returns the focal length of the lens in metres.
pub fn focal_length() -> f64 {
    0.8 * furthest()
}

/// The object in the light.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// A round hole.
    Round,
    /// A hexagonal hole, as in a camera lens.
    Hexagon,
    /// Two slits side by side.
    DoubleSlit,
    /// Many slits side by side.
    Grating,
    /// A round obstacle.
    Disc,
}

impl Shape {
    /// All shapes in the order of the menu.
    pub const ALL: [Self; 5] = [
        Self::Round,
        Self::Hexagon,
        Self::DoubleSlit,
        Self::Grating,
        Self::Disc,
    ];

    /// Returns the name for the menu.
    pub fn name(self) -> &'static str {
        match self {
            Self::Round => "Round hole",
            Self::Hexagon => "Hexagon",
            Self::DoubleSlit => "Double slit",
            Self::Grating => "Grating",
            Self::Disc => "Disc",
        }
    }

    /// Returns what to look for.
    pub fn hint(self, lens: bool) -> &'static str {
        match (self, lens) {
            (Self::Round, true) => {
                "The lens draws the light to a point. Diffraction keeps it from getting smaller, and puts rings around it."
            }
            (Self::Hexagon, true) => {
                "In the focus, every edge of the opening throws a ray of light to both sides: a star with six arms."
            }
            (Self::DoubleSlit, true) => {
                "In the focus, the light of both slits overlaps. It adds up to bright and dark stripes."
            }
            (Self::Round, false) => {
                "The centre turns bright and dark several times before the light spreads out."
            }
            (Self::Hexagon, false) => "Ripples from all six edges overlap and form a pattern.",
            (Self::DoubleSlit, false) => {
                "Each slit spreads its light. Stripes appear where both meet."
            }
            (Self::Grating, _) => {
                "The grating copies itself through empty space: the Talbot effect. In between, finer copies appear."
            }
            (Self::Disc, _) => {
                "A bright spot sits in the centre of the shadow. Around 1818 it helped to prove that light is a wave."
            }
        }
    }

    /// Returns whether a lens fits behind the shape.
    pub fn takes_lens(self) -> bool {
        !matches!(self, Self::Grating | Self::Disc)
    }

    /// Returns whether the radius changes the shape.
    pub fn has_radius(self) -> bool {
        self != Self::Grating
    }

    /// Returns how much light passes at a position in metres.
    fn transmission(self, radius: f64) -> Box<dyn Fn(f64, f64) -> Complex<f64>> {
        match self {
            Self::Round => Box::new(aperture::circle(radius)),
            Self::Hexagon => Box::new(hexagon(radius)),
            Self::DoubleSlit => Box::new(aperture::double_slit(radius / 4.0, 1.6 * radius, radius)),
            Self::Grating => Box::new(aperture::grating(PERIOD)),
            Self::Disc => Box::new(aperture::disc(radius)),
        }
    }
}

/// Returns a hexagonal hole with the given distance from the centre to its corners.
fn hexagon(radius: f64) -> impl Fn(f64, f64) -> Complex<f64> {
    let normals = [0.0, PI / 3.0, 2.0 * PI / 3.0].map(|angle: f64| (angle.cos(), angle.sin()));
    let reach = radius * (PI / 6.0).cos();

    move |x, y| {
        let inside = normals
            .iter()
            .all(|(nx, ny)| (x * nx + y * ny).abs() <= reach);

        Complex::from(f64::from(u8::from(inside)))
    }
}

/// One wavelength of the light.
#[derive(Clone, Copy, Debug)]
pub struct Band {
    /// Wavelength in metres.
    pub wavelength: f64,
    /// Colour on the screen. The strongest part of all bands together is 1.
    pub colour: Light,
}

/// Everything that determines the light field.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scene {
    /// The object in the light.
    pub shape: Shape,
    /// Radius of the object in metres.
    pub radius: f64,
    /// Whether a lens sits behind the object.
    pub lens: bool,
    /// Whether the light contains all wavelengths.
    pub white: bool,
    /// The wavelength in nm of light that is not white.
    pub nm: f64,
}

impl Default for Scene {
    fn default() -> Self {
        Self {
            shape: Shape::Hexagon,
            radius: 0.35e-3,
            lens: true,
            white: true,
            nm: 532.0,
        }
    }
}

impl Scene {
    /// Returns whether the scene contains a lens.
    pub fn has_lens(&self) -> bool {
        self.lens && self.shape.takes_lens()
    }

    /// Returns the wavelengths of the light, or `count` of them for white light.
    pub fn bands(&self, count: u32) -> Vec<Band> {
        if !self.white {
            let colour = spectral(self.nm as f32);
            let strongest = crate::colour::peak(colour);

            return vec![Band {
                wavelength: self.nm * 1e-9,
                colour: colour.map(|part| part / strongest),
            }];
        }

        let (start, end) = (*WAVELENGTHS.start(), *WAVELENGTHS.end());
        let step = (end - start) / f64::from(count);
        let wavelengths: Vec<f64> = (0..count)
            .map(|i| start + step * (f64::from(i) + 0.5))
            .collect();

        // All bands together are neutral white.
        let mut total = [0.0; 3];
        for &nm in &wavelengths {
            for (sum, part) in total.iter_mut().zip(spectral(nm as f32)) {
                *sum += part;
            }
        }

        wavelengths
            .into_iter()
            .map(|nm| {
                let colour = spectral(nm as f32);
                Band {
                    wavelength: nm * 1e-9,
                    colour: std::array::from_fn(|i| colour[i] / total[i]),
                }
            })
            .collect()
    }

    /// Returns how much light passes at every sample of `grid`.
    pub fn mask(&self, grid: &Grid) -> Vec<Complex<f32>> {
        const OFFSETS: [f64; 4] = [-0.375, -0.125, 0.125, 0.375];

        let transmission = self.shape.transmission(self.radius);

        // Averaging over each pixel keeps slanted edges smooth.
        grid.sample(|x, y| {
            let parts = OFFSETS
                .iter()
                .flat_map(|dy| OFFSETS.iter().map(move |dx| (dx, dy)));
            let sum: Complex<f64> = parts
                .map(|(dx, dy)| transmission(x + dx * PITCH, y + dy * PITCH))
                .sum();

            sum / 16.0
        })
    }
}

/// Returns how a lens changes light with a wavelength in metres at every sample of `grid`.
pub fn lens(grid: &Grid, wavelength: f64) -> Vec<Complex<f32>> {
    grid.sample(|x, y| Complex::cis(-PI * (x * x + y * y) / (wavelength * focal_length())))
}
