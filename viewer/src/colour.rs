//! Colours of light, and colours for phases.

use std::f32::consts::{PI, TAU};

use eframe::egui::Color32;
use num_complex::Complex;

/// Red, green and blue parts of light, proportional to its power.
pub type Light = [f32; 3];

/// A bell curve with different widths on both sides of its peak, for wavelengths in nm.
fn lobe(nm: f32, peak: f32, below: f32, above: f32) -> f32 {
    let width = if nm < peak { below } else { above };
    (-0.5 * ((nm - peak) / width).powi(2)).exp()
}

/// Returns the colour of light with a wavelength in nm.
///
/// The response of the eye follows the fit by Wyman, Sloan and Shirley, "Simple Analytic
/// Approximations to the CIE XYZ Color Matching Functions", 2013. Screens cannot show spectral
/// colours, so negative parts are cut off.
pub fn spectral(nm: f32) -> Light {
    let x = 1.056 * lobe(nm, 599.8, 37.9, 31.0) + 0.362 * lobe(nm, 442.0, 16.0, 26.7)
        - 0.065 * lobe(nm, 501.1, 20.4, 26.2);
    let y = 0.821 * lobe(nm, 568.8, 46.9, 40.5) + 0.286 * lobe(nm, 530.9, 16.3, 31.1);
    let z = 1.217 * lobe(nm, 437.0, 11.8, 36.0) + 0.681 * lobe(nm, 459.0, 26.0, 13.8);

    [
        (3.2406 * x - 1.5372 * y - 0.4986 * z).max(0.0),
        (-0.9689 * x + 1.8758 * y + 0.0415 * z).max(0.0),
        (0.0557 * x - 0.2040 * y + 1.0570 * z).max(0.0),
    ]
}

/// Returns the strongest part of `light`.
pub fn peak(light: Light) -> f32 {
    light.into_iter().fold(0.0, f32::max)
}

/// Encodes a linear value between 0 and 1 for the screen.
fn encode(linear: f32) -> u8 {
    let linear = linear.clamp(0.0, 1.0);
    let value = if linear <= 0.003_130_8 {
        12.92 * linear
    } else {
        1.055 * linear.powf(1.0 / 2.4) - 0.055
    };

    (value * 255.0).round() as u8
}

/// Maps brightness to the range of the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Exposure {
    /// The brightest value in the picture.
    pub brightest: f32,
    /// How much to lift faint light. Values far below `1 / lift` stay proportional to the light,
    /// values far above it are compressed logarithmically.
    pub lift: f32,
}

impl Exposure {
    /// Returns the brightness on the screen, between 0 and 1.
    pub fn brightness(self, value: f32) -> f32 {
        let full = (self.lift * self.brightest).asinh().max(f32::MIN_POSITIVE);
        ((self.lift * value).asinh() / full).min(1.0)
    }

    /// Returns the screen colour of `light`. The hue stays the same, only the very brightest
    /// spots turn slightly white, as on film.
    pub fn develop(self, light: Light) -> Color32 {
        let strongest = peak(light);

        if strongest <= 0.0 {
            return Color32::BLACK;
        }

        let brightness = self.brightness(strongest);
        let white = 0.35 * brightness.powi(8);
        let [r, g, b] = light.map(|part| {
            let pure = part / strongest * brightness;
            encode(pure + (1.0 - pure) * white)
        });

        Color32::from_rgb(r, g, b)
    }

    /// Returns a colour that stands for the phase of `value`, as bright as its intensity.
    pub fn develop_phase(self, value: Complex<f32>) -> Color32 {
        let brightness = self.brightness(value.norm_sqr());
        let dim = |part: u8| (f32::from(part) * brightness).round() as u8;
        let colour = hue(value.arg());

        Color32::from_rgb(dim(colour.r()), dim(colour.g()), dim(colour.b()))
    }
}

/// Returns the colour for a phase. All colours of the circle are equally light (`OKLCH`), so no
/// phase stands out.
pub fn hue(phase: f32) -> Color32 {
    /// Weights of the lightness and of both chroma axes in each cone response.
    const CONES: [[f32; 3]; 3] = [
        [1.0, 0.396_337_78, 0.215_803_76],
        [1.0, -0.105_561_346, -0.063_854_17],
        [1.0, -0.089_484_18, -1.291_485_5],
    ];
    /// Weights of the cone responses in red, green and blue.
    const SCREEN: [[f32; 3]; 3] = [
        [4.076_741_7, -3.307_711_6, 0.230_969_94],
        [-1.268_438, 2.609_757_4, -0.341_319_38],
        [-0.004_196_086_3, -0.703_418_6, 1.707_614_7],
    ];

    let dot = |weights: [f32; 3], values: [f32; 3]| -> f32 {
        weights
            .iter()
            .zip(values)
            .map(|(weight, value)| weight * value)
            .sum()
    };
    let angle = (phase + PI).rem_euclid(TAU);
    let colour = [0.76, 0.125 * angle.cos(), 0.125 * angle.sin()];
    let cones = CONES.map(|weights| dot(weights, colour).powi(3));
    let [red, green, blue] = SCREEN.map(|weights| encode(dot(weights, cones)));

    Color32::from_rgb(red, green, blue)
}
