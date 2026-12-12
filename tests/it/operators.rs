//! Algebraic properties: adjoints, energy conservation, round trips and input checks.

use num_complex::Complex;
use wave_optics::{Error, Fraunhofer, Grid, Propagator};

use crate::common::{C64, dot, noise, norm, relative_error};

/// Green light, in metres.
const WAVELENGTH: f64 = 532e-9;

/// A grid with different, partly odd sizes and pitches, to catch swapped axes.
fn lopsided() -> Grid {
    Grid::new(45, 32, 3e-6, 5e-6).expect("the grid is valid")
}

/// A grid fine enough to contain evanescent waves.
fn subwavelength() -> Grid {
    Grid::new(45, 32, 0.2e-6, 0.3e-6).expect("the grid is valid")
}

/// Asserts `⟨Ax, y⟩ = ⟨x, Aᴴy⟩` for random vectors.
fn assert_adjoint(
    name: &str,
    len: usize,
    apply: impl Fn(&mut [C64]),
    adjoint: impl Fn(&mut [C64]),
) {
    let (x, y) = (noise(len, 1), noise(len, 2));
    let (mut ax, mut ahy) = (x.clone(), y.clone());
    apply(&mut ax);
    adjoint(&mut ahy);

    let error = (dot(&ax, &y) - dot(&x, &ahy)).norm() / (norm(&ax) * norm(&y));
    assert!(error < 1e-12, "{name}: the adjoint is off by {error:e}");
}

/// The adjoint of every propagator is exact, forwards and backwards.
#[test]
fn adjoints_are_exact() {
    for (grid, z) in [
        (lopsided(), 1e-3),
        (lopsided(), -2e-2),
        (subwavelength(), 1e-6),
    ] {
        let propagators = [
            (
                "angular spectrum",
                Propagator::angular_spectrum(&grid, WAVELENGTH, z),
            ),
            (
                "Fresnel transfer",
                Propagator::fresnel_transfer(&grid, WAVELENGTH, z),
            ),
            (
                "Fresnel impulse",
                Propagator::fresnel_impulse(&grid, WAVELENGTH, z),
            ),
        ];

        for (name, propagator) in propagators {
            let propagator = propagator.expect("the parameters are valid");
            assert_adjoint(
                name,
                grid.len(),
                |x| propagator.apply(x),
                |y| propagator.apply_adjoint(y),
            );
        }
    }

    let far = Fraunhofer::new(&lopsided(), WAVELENGTH, 0.5).expect("the parameters are valid");
    assert_adjoint(
        "Fraunhofer",
        lopsided().len(),
        |x| far.apply(x),
        |y| far.apply_adjoint(y),
    );
}

/// The unitary propagators conserve energy, and propagating back restores the field.
#[test]
fn unitary_round_trips() {
    let grid = lopsided();
    let z = 4e-3;
    let field = noise(grid.len(), 3);

    for create in [Propagator::fresnel_transfer, Propagator::angular_spectrum] {
        let mut moved = field.clone();
        create(&grid, WAVELENGTH, z)
            .expect("valid")
            .apply(&mut moved);
        assert!((norm(&moved) / norm(&field) - 1.0).abs() < 1e-12);

        create(&grid, WAVELENGTH, -z)
            .expect("valid")
            .apply(&mut moved);
        assert!(relative_error(&moved, &field) < 1e-12);
    }
}

/// Evanescent waves decay in both directions instead of growing backwards.
#[test]
fn evanescent_waves_never_grow() {
    let grid = subwavelength();
    let field = noise(grid.len(), 5);

    for z in [2e-6, -2e-6] {
        let mut moved = field.clone();
        Propagator::angular_spectrum(&grid, WAVELENGTH, z)
            .expect("valid")
            .apply(&mut moved);
        assert!(norm(&moved) < norm(&field));
    }
}

/// The far-field adjoint divided by the gain is the inverse, and energy is conserved as an
/// integral over the area.
#[test]
fn far_field_inverts() {
    let grid = lopsided();
    let far = Fraunhofer::new(&grid, WAVELENGTH, 0.5).expect("valid");
    let area = |grid: &Grid| grid.pitch().0 * grid.pitch().1;
    let field = noise(grid.len(), 6);

    let mut moved = field.clone();
    far.apply(&mut moved);
    let energy = |field: &[C64], grid: &Grid| norm(field).powi(2) * area(grid);
    let ratio = energy(&moved, far.output_grid()) / energy(&field, &grid);
    assert!((ratio - 1.0).abs() < 1e-12);

    far.apply_adjoint(&mut moved);
    let restored: Vec<_> = moved.iter().map(|value| value / far.gain()).collect();
    assert!(relative_error(&restored, &field) < 1e-12);
}

/// Single precision agrees with double precision, although `kz` is about 10⁶ radians.
#[test]
fn single_precision_keeps_the_phase() {
    let grid = lopsided();
    let mut narrow: Vec<Complex<f32>> = grid.sample(|x, y| C64::cis(x * 4e5 - y * 3e5) * x);

    let mut expected: Vec<C64> = narrow
        .iter()
        .map(|v| C64::new(v.re.into(), v.im.into()))
        .collect();
    Propagator::angular_spectrum(&grid, WAVELENGTH, 0.1)
        .expect("valid")
        .apply(&mut narrow);
    Propagator::angular_spectrum(&grid, WAVELENGTH, 0.1)
        .expect("valid")
        .apply(&mut expected);

    let actual: Vec<C64> = narrow
        .iter()
        .map(|v| C64::new(v.re.into(), v.im.into()))
        .collect();
    assert!(relative_error(&actual, &expected) < 1e-6);
}

/// Invalid physical parameters are rejected.
#[test]
fn rejects_invalid_parameters() {
    let grid = lopsided();
    let error = |result: Result<Propagator<f64>, Error>| result.err();

    assert_eq!(
        error(Propagator::angular_spectrum(&grid, 0.0, 1.0)),
        Some(Error::Wavelength)
    );
    assert_eq!(
        error(Propagator::fresnel_transfer(
            &grid,
            WAVELENGTH,
            f64::INFINITY
        )),
        Some(Error::Distance)
    );
    assert_eq!(
        error(Propagator::fresnel_impulse(&grid, WAVELENGTH, 0.0)),
        Some(Error::Distance)
    );
    assert_eq!(
        Fraunhofer::<f64>::new(&grid, WAVELENGTH, -1.0).err(),
        Some(Error::Distance)
    );
}
