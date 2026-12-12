//! Fresnel diffraction: Gaussian beams and the Talbot effect.

use core::f64::consts::PI;

use wave_optics::{Grid, Propagator, aperture, critical_distance};

use crate::common::{C64, relative_error};

/// Wavelength of a helium-neon laser in metres.
const WAVELENGTH: f64 = 633e-9;

/// A beam that leaves its focus gets the analytic radius, curvature and phase, the Gouy
/// phase included, because the complex fields must agree.
#[test]
fn gaussian_beam_spreads() {
    let grid = Grid::square(512, 10e-6).expect("valid");
    let waist = 0.3e-3;
    let z = 0.07;
    assert!(z < critical_distance(512, 10e-6, WAVELENGTH));

    let source: Vec<C64> = grid.sample(aperture::gaussian_beam(waist, WAVELENGTH, 0.0));
    let expected: Vec<C64> = grid.sample(aperture::gaussian_beam(waist, WAVELENGTH, z));

    let mut fresnel = source.clone();
    Propagator::fresnel_transfer(&grid, WAVELENGTH, z)
        .expect("valid")
        .apply(&mut fresnel);
    let error = relative_error(&fresnel, &expected);
    assert!(error < 1e-9, "Fresnel transfer function: {error:e}");

    // The angular spectrum is not paraxial, so it differs by a small, real effect.
    let mut exact = source;
    Propagator::angular_spectrum(&grid, WAVELENGTH, z)
        .expect("valid")
        .apply(&mut exact);
    let error = relative_error(&exact, &expected);
    assert!(error < 1e-3, "angular spectrum: {error:e}");
}

/// Beyond the critical distance the impulse response is the accurate kernel.
#[test]
fn impulse_response_works_far_away() {
    let grid = Grid::square(512, 10e-6).expect("valid");
    let waist = 0.4e-3;
    let z = 2.0 * critical_distance(512, 10e-6, WAVELENGTH);

    let mut field: Vec<C64> = grid.sample(aperture::gaussian_beam(waist, WAVELENGTH, 0.0));
    Propagator::fresnel_impulse(&grid, WAVELENGTH, z)
        .expect("valid")
        .apply(&mut field);

    // Near the border, light would need an offset that the sampled kernel does not cover.
    let inner = |x: f64, y: f64| {
        let half = grid.extent().0 / 8.0;
        C64::new(f64::from(u8::from(x.abs() < half && y.abs() < half)), 0.0)
    };
    let beam = aperture::gaussian_beam(waist, WAVELENGTH, z);
    let expected: Vec<C64> = grid.sample(|x, y| beam(x, y) * inner(x, y));
    let mask: Vec<C64> = grid.sample(inner);
    let actual: Vec<C64> = field
        .iter()
        .zip(&mask)
        .map(|(value, mask)| value * mask)
        .collect();

    let error = relative_error(&actual, &expected);
    assert!(error < 1e-9, "Fresnel impulse response: {error:e}");
}

/// The analytic beam has the textbook Gouy phase and 1/e radius.
#[test]
fn gaussian_beam_matches_textbook() {
    let waist = 0.1e-3;
    let rayleigh = PI * waist * waist / WAVELENGTH;
    // A whole number of wavelengths, so that exp(ikz) is 1.
    let z = (rayleigh / WAVELENGTH).round() * WAVELENGTH;
    let beam = aperture::gaussian_beam(waist, WAVELENGTH, z);

    let axis = beam(0.0, 0.0);
    assert!((axis.arg() + (z / rayleigh).atan()).abs() < 1e-6);

    let radius = waist * (1.0 + (z / rayleigh).powi(2)).sqrt();
    let edge = beam(radius, 0.0);
    assert!((edge.norm() / axis.norm() - (-1.0f64).exp()).abs() < 1e-12);

    let curvature = z * (1.0 + (rayleigh / z).powi(2));
    let phase = PI * radius * radius / (WAVELENGTH * curvature);
    assert!((edge.arg() - axis.arg() - phase).abs() < 1e-12);
}

/// A grating reappears at the Talbot distance, and shifted by half a period halfway there.
#[test]
fn grating_images_itself() {
    let grid = Grid::new(256, 4, 5e-6, 5e-6).expect("valid");
    let period = 16.0 * 5e-6;
    let talbot = 2.0 * period * period / WAVELENGTH;
    // Samples a quarter pitch off the line edges, where rounding would decide.
    let lines = |shift: f64| -> Vec<C64> {
        grid.sample(|x, y| aperture::grating(period)(x + shift + 1.25e-6, y))
    };
    let source = lines(0.0);
    let propagate = |z: f64| {
        let mut field = source.clone();
        Propagator::fresnel_transfer(&grid, WAVELENGTH, z)
            .expect("valid")
            .apply(&mut field);
        // The carrier exp(ikz) is not part of the self-image.
        let carrier = C64::cis(-2.0 * PI * (z / WAVELENGTH).fract());
        field
            .iter()
            .map(|value| value * carrier)
            .collect::<Vec<_>>()
    };

    assert!(relative_error(&propagate(talbot), &source) < 1e-9);

    let shifted = lines(period / 2.0);
    assert!(relative_error(&propagate(talbot / 2.0), &shifted) < 1e-9);
    assert!(relative_error(&propagate(talbot / 4.0), &source) > 0.1);
}
