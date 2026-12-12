//! Fresnel diffraction behind opaque objects.

use wave_optics::{Grid, Propagator, aperture};

use crate::common::C64;

/// A bright spot as intense as the undisturbed wave is in the centre of a disc's shadow.
#[test]
fn disc_has_a_poisson_spot() {
    let grid = Grid::square(1024, 5e-6).expect("valid");
    let mut field: Vec<C64> = grid.sample(aperture::disc(0.5e-3));
    Propagator::fresnel_transfer(&grid, 500e-9, 0.05)
        .expect("valid")
        .apply(&mut field);

    let spot = field[grid.index(512, 512)].norm_sqr();
    assert!((spot - 1.0).abs() < 0.02, "intensity of the spot: {spot}");

    let shadow = field[grid.index(512 + 40, 512)].norm_sqr();
    assert!(shadow < 0.1, "intensity in the shadow: {shadow}");
}
