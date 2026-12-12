//! Focuses light with a lens. The crate has no lens type: any element is a function that the
//! field is multiplied with.
//!
//! Run with `cargo run --release --example lens`.

use std::f64::consts::PI;

use num_complex::Complex;
use wave_optics::{Grid, Propagator, aperture, critical_distance};

#[path = "shared/terminal.rs"]
mod terminal;

/// Samples along each side of the grid.
const SIZE: usize = 1024;

fn main() -> Result<(), wave_optics::Error> {
    let (wavelength, focal_length, radius, pitch) = (500e-9, 0.1, 0.5e-3, 10e-6);
    let grid = Grid::square(SIZE, pitch)?;

    // The grid resolves the propagation only up to this distance.
    assert!(2.0 * focal_length <= critical_distance(SIZE, pitch, wavelength));

    // A thin lens delays the light by a phase that grows with the square of the radius.
    let opening = aperture::circle(radius);
    let lens = |x: f64, y: f64| {
        opening(x, y) * Complex::cis(-PI * (x * x + y * y) / (wavelength * focal_length))
    };
    let source: Vec<Complex<f64>> = grid.sample(lens);

    println!(
        "Light behind a lens with a focal length of {:.0} mm:\n",
        focal_length * 1e3
    );

    let centre = SIZE / 2;
    let mut best = (0.0, 0.0);

    for step in 0..=20 {
        let z = focal_length * f64::from(step) / 10.0;
        let mut field = source.clone();
        Propagator::angular_spectrum(&grid, wavelength, z)?.apply(&mut field);

        let intensity = |x: usize| field[grid.index(x, centre)].norm_sqr();
        let row = (centre - 64..=centre + 64).step_by(2).map(intensity);
        println!("{:6.0} mm  {}", z * 1e3, terminal::line(row, 60.0));

        if intensity(centre) > best.1 {
            best = (z, intensity(centre));
        }
    }

    // All light from the opening arrives in phase at the focus.
    let theory = (PI * radius * radius / (wavelength * focal_length)).powi(2);
    println!(
        "\nBrightest at {:.0} mm: {:.0} times the incoming light",
        best.0 * 1e3,
        best.1
    );
    println!("Theory at the focus: {theory:.0} times");
    assert!((best.1 / theory - 1.0).abs() < 0.02);

    Ok(())
}
