//! Apertures and sources as functions of position, for [`Grid::sample`](crate::Grid::sample).
//!
//! Lengths are in metres. Edges are hard: a sample is either open or blocked.

use core::f64::consts::PI;

use num_complex::Complex;

use crate::propagator::carrier;

/// Turns an open/blocked decision into a transmission.
fn transmission(open: bool) -> Complex<f64> {
    Complex::new(f64::from(u8::from(open)), 0.0)
}

/// A round hole with the given `radius`.
pub fn circle(radius: f64) -> impl Fn(f64, f64) -> Complex<f64> {
    move |x, y| transmission(x.hypot(y) <= radius)
}

/// An opaque disc with the given `radius`, the complement of [`circle`].
pub fn disc(radius: f64) -> impl Fn(f64, f64) -> Complex<f64> {
    move |x, y| transmission(x.hypot(y) > radius)
}

/// A hole with the full size `width` × `height`.
pub fn rectangle(width: f64, height: f64) -> impl Fn(f64, f64) -> Complex<f64> {
    move |x, y| transmission(x.abs() <= width / 2.0 && y.abs() <= height / 2.0)
}

/// Two vertical slits, each `width` × `height`, with their centres `separation` apart.
pub fn double_slit(width: f64, height: f64, separation: f64) -> impl Fn(f64, f64) -> Complex<f64> {
    let slit = rectangle(width, height);

    move |x, y| slit(x.abs() - separation / 2.0, y)
}

/// Vertical lines with the given `period`, open over the first half of every period.
///
/// If samples fall exactly on the edges of the lines, rounding decides whether they are open.
/// Shift `x` by a fraction of the pitch to avoid this.
pub fn grating(period: f64) -> impl Fn(f64, f64) -> Complex<f64> {
    move |x, _| transmission((x / period).rem_euclid(1.0) < 0.5)
}

/// A Gaussian beam with the radius `waist` at its focus, seen at the distance `z` behind the
/// focus. The amplitude is 1 at the centre of the focus.
///
/// This is the exact solution of the paraxial wave equation, so it is both a source and the
/// ground truth for the Fresnel propagators.
pub fn gaussian_beam(waist: f64, wavelength: f64, z: f64) -> impl Fn(f64, f64) -> Complex<f64> {
    let rayleigh = PI * waist * waist / wavelength;
    let carrier = carrier(wavelength, z);
    // 1/(1 + iz/z_R) holds the beam radius, the wavefront curvature and the Gouy phase.
    let q = Complex::new(1.0, z / rayleigh).inv();

    move |x, y| carrier * q * (q * (-(x * x + y * y) / (waist * waist))).exp()
}
