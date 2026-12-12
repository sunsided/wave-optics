//! A grating copies itself through empty space: the Talbot effect.
//!
//! Every printed line is the light at one distance. The grating reappears at the bottom, and
//! shifted by half a period in the middle.
//!
//! Run with `cargo run --release --example talbot_carpet`.

use num_complex::Complex;
use wave_optics::{Grid, Propagator, aperture};

#[path = "shared/terminal.rs"]
mod terminal;

/// Number of printed lines, minus one.
const STEPS: u32 = 32;

fn main() -> Result<(), wave_optics::Error> {
    let (wavelength, period) = (633e-9, 160e-6);
    let talbot = 2.0 * period * period / wavelength;

    // The light does not change along the lines of the grating, so a few rows are enough. The
    // quarter pitch keeps the samples off the edges of the lines.
    let grid = Grid::new(128, 2, 5e-6, 5e-6)?;
    let lines = aperture::grating(period);
    let source: Vec<Complex<f64>> = grid.sample(|x, y| lines(x + 1.25e-6, y));

    println!("Talbot carpet, {:.1} cm long:\n", talbot * 100.0);

    for step in 0..=STEPS {
        let z = talbot * f64::from(step) / f64::from(STEPS);

        let mut field = source.clone();
        Propagator::fresnel_transfer(&grid, wavelength, z)?.apply(&mut field);

        let intensity = field[..grid.size().0].iter().map(Complex::norm_sqr);
        println!("{:6.1} mm  {}", z * 1e3, terminal::line(intensity, 2.0));
    }

    // After the full length, the light is as bright as behind the grating.
    let mut copy = source.clone();
    Propagator::fresnel_transfer(&grid, wavelength, talbot)?.apply(&mut copy);
    assert!(
        copy.iter()
            .zip(&source)
            .all(|(a, b)| (a.norm_sqr() - b.norm_sqr()).abs() < 1e-9)
    );

    Ok(())
}
