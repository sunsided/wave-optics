//! How small can a telescope focus a star? Far-field diffraction by a round aperture.
//!
//! Run with `cargo run --release --example airy_disc`.

use num_complex::Complex;
use wave_optics::{Fraunhofer, Grid, aperture};

#[path = "shared/terminal.rs"]
mod terminal;

/// Samples along each side of the grid.
const SIZE: usize = 1024;

fn main() -> Result<(), wave_optics::Error> {
    let (wavelength, distance, diameter) = (550e-9, 10.0, 0.5e-3);

    // The field right behind the aperture: 1 inside, 0 outside.
    let grid = Grid::square(SIZE, 10e-6)?;
    let mut field: Vec<Complex<f64>> = grid.sample(aperture::circle(diameter / 2.0));

    // The far field has its own sampling.
    let far = Fraunhofer::new(&grid, wavelength, distance)?;
    far.apply(&mut field);
    let screen = far.output_grid();

    let centre = SIZE / 2;
    let intensity = |x, y| field[screen.index(x, y)].norm_sqr();
    let peak = intensity(centre, centre);

    println!(
        "Airy pattern of a {:.1} mm hole, {distance} m away:\n",
        diameter * 1e3
    );

    for y in (centre - 48..=centre + 48).step_by(4) {
        println!(
            "  {}",
            terminal::line(
                (centre - 48..=centre + 48)
                    .step_by(2)
                    .map(|x| intensity(x, y)),
                peak
            )
        );
    }

    // Walk outwards until the light gets brighter again.
    let ring = (centre..SIZE - 1)
        .find(|&x| intensity(x + 1, centre) > intensity(x, centre))
        .map_or(f64::NAN, |x| screen.x(x));

    let theory = 1.21967 * wavelength * distance / diameter;
    let pixel = screen.pitch().0;

    println!(
        "\nFirst dark ring: {:.1} mm, pixel size {:.1} mm",
        ring * 1e3,
        pixel * 1e3
    );
    println!("Theory, 1.22 λz/D: {:.1} mm", theory * 1e3);
    assert!((ring - theory).abs() < pixel);

    Ok(())
}
