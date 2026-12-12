//! Fraunhofer patterns of a round hole and of slits.

use wave_optics::{Fraunhofer, Grid, aperture};

use crate::common::C64;

/// Green light, in metres.
const WAVELENGTH: f64 = 500e-9;

/// Distance to the screen in metres.
const DISTANCE: f64 = 10.0;

/// Returns the intensity on the screen behind `source`, and the sampling of the screen.
fn pattern(grid: &Grid, source: impl Fn(f64, f64) -> C64) -> (Vec<f64>, Grid) {
    let far = Fraunhofer::new(grid, WAVELENGTH, DISTANCE).expect("valid");
    let mut field: Vec<C64> = grid.sample(source);
    far.apply(&mut field);

    (
        field.iter().map(C64::norm_sqr).collect(),
        *far.output_grid(),
    )
}

/// Returns the intensity along the row through the centre, from the axis outwards.
fn half_row(intensity: &[f64], grid: &Grid) -> Vec<f64> {
    let (nx, ny) = grid.size();

    intensity[grid.index(nx / 2, ny / 2)..grid.index(0, ny / 2 + 1)].to_vec()
}

/// Returns the index of the first local minimum.
fn first_minimum(row: &[f64]) -> f64 {
    let at = row
        .windows(2)
        .position(|pair| pair[1] > pair[0])
        .expect("a minimum exists");

    f64::from(u32::try_from(at).expect("a small index"))
}

/// The first dark ring of a round hole is at `1.21967 λz/D` and encloses 83.8 % of the light.
#[test]
fn round_hole_makes_an_airy_disc() {
    let grid = Grid::square(1024, 10e-6).expect("valid");
    let diameter = 0.8e-3;
    let (intensity, screen) = pattern(&grid, aperture::circle(diameter / 2.0));
    let ring = 1.219_67 * WAVELENGTH * DISTANCE / diameter;

    let found = first_minimum(&half_row(&intensity, &screen));
    assert!(
        (found - ring / screen.pitch().0).abs() <= 1.0,
        "dark ring at sample {found}"
    );

    let inside: Vec<C64> =
        screen.sample(|x, y| C64::new(f64::from(u8::from(x.hypot(y) < ring)), 0.0));
    let enclosed: f64 = intensity
        .iter()
        .zip(&inside)
        .map(|(i, mask)| i * mask.re)
        .sum();
    let share = enclosed / intensity.iter().sum::<f64>();
    assert!(
        (share - 0.838).abs() < 0.005,
        "share of the central disc: {share}"
    );
}

/// The intensity on the axis is `(area / λz)²` for a unit plane wave.
#[test]
fn axis_intensity_is_absolute() {
    let grid = Grid::square(256, 10e-6).expect("valid");
    let (intensity, screen) = pattern(&grid, aperture::rectangle(0.305e-3, 0.505e-3));
    // 31 × 51 samples are open.
    let area = 0.31e-3 * 0.51e-3;
    let expected = (area / (WAVELENGTH * DISTANCE)).powi(2);

    let actual = half_row(&intensity, &screen)[0];
    assert!((actual / expected - 1.0).abs() < 1e-12);
}

/// The first zero of one slit is at `λz/a`.
#[test]
fn single_slit_has_its_zero() {
    let grid = Grid::square(1024, 10e-6).expect("valid");
    let (intensity, screen) = pattern(&grid, aperture::rectangle(0.405e-3, 1e-3));

    let found = first_minimum(&half_row(&intensity, &screen));
    let expected = WAVELENGTH * DISTANCE / 0.41e-3 / screen.pitch().0;
    assert!(
        (found - expected).abs() <= 1.0,
        "zero at sample {found}, not {expected}"
    );
}

/// The first dark fringe of two slits is at `λz/2d`, and the next bright one at `λz/d`.
#[test]
fn double_slit_has_its_fringes() {
    let grid = Grid::square(1024, 10e-6).expect("valid");
    let separation = 0.64e-3;
    let (intensity, screen) = pattern(&grid, aperture::double_slit(0.05e-3, 1e-3, separation));
    let row = half_row(&intensity, &screen);

    let spacing = WAVELENGTH * DISTANCE / separation / screen.pitch().0;
    assert!(
        (spacing - 16.0).abs() < 1e-9,
        "the fringes must fall on samples"
    );
    assert!((first_minimum(&row) - 8.0).abs() <= 1.0);
    assert!(row[8] < 1e-3 * row[0]);
    assert!(row[16] > 0.9 * row[0]);
}
