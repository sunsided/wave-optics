# wave-optics

Scalar diffraction of sampled, complex two-dimensional fields in free space, built on the FFT.

![White light behind a hexagonal hole with a lens: a star with six arms in the focus](https://raw.githubusercontent.com/sunsided/wave-optics/main/docs/star.png)

```rust
use num_complex::Complex;
use wave_optics::{Grid, Propagator, aperture};

fn main() -> Result<(), wave_optics::Error> {
    // Light behind a round aperture, one centimetre downstream.
    let grid = Grid::square(256, 4e-6)?;
    let mut field: Vec<Complex<f32>> = grid.sample(aperture::circle(0.2e-3));

    Propagator::angular_spectrum(&grid, 500e-9, 0.01)?.apply(&mut field);

    Ok(())
}
```

## Examples

Run them in a clone of the [repository](https://github.com/sunsided/wave-optics), with `task run` or with `cargo run --release --example <name>`. They print to the terminal.

| Example | Shows |
|---|---|
| `airy_disc` | how small a telescope can focus a star |
| `lens` | how to build a lens, or any other element, from a function |
| `talbot_carpet` | a grating that copies itself through empty space |

## Viewer

`task run:viewer` opens a window in which you move a screen through the light behind holes, slits, a grating or a disc, in white light or a single colour. It is a separate package in `viewer/`, needs Rust 1.95 and is not part of the published crate.

| Talbot effect | Poisson spot | Phase in front of a focus |
|---|---|---|
| ![Light behind a grating](https://raw.githubusercontent.com/sunsided/wave-optics/main/docs/talbot.png) | ![Light behind a disc](https://raw.githubusercontent.com/sunsided/wave-optics/main/docs/poisson.png) | ![Phase of the light behind a lens](https://raw.githubusercontent.com/sunsided/wave-optics/main/docs/phase.png) |

The light in the viewer is simulated, colours and contrast are processed for the screen.

## Propagators

| Propagator | Model | Unitary | Use it when |
|---|---|---|---|
| Angular spectrum | exact scalar | for propagating waves | up to about the critical distance |
| Fresnel transfer function | paraxial | yes | up to the critical distance `n·pitch²/λ` |
| Fresnel impulse response | paraxial | no | from the critical distance on |
| Fraunhofer | far field | up to a factor | far beyond `a²/λ` for an aperture of radius `a` |

Every propagator has an exact adjoint, so it can serve as the measurement model in a reconstruction algorithm. Fields are `f32` or `f64`; the geometry is always `f64`, because the phase `kz` needs it.

All propagators except Fraunhofer treat the grid as periodic. Pad the field with zeros if light reaches the border.

## Accuracy

The tests compare with analytic solutions: Gaussian beams including the Gouy phase, the Talbot effect, the Airy pattern, single and double slits, and the Poisson spot. Adjoints are exact to a relative error of 1e-12 in `f64`.

## Not included

Lenses, transfer functions of optical systems, automatic zero padding, polarization and `no_std`.

## References

- D. Voelz and M. Roggemann, "Digital simulation of scalar optical diffraction: revisiting chirp function sampling criteria and consequences", 2009, [doi:10.1364/AO.48.006132](https://doi.org/10.1364/AO.48.006132)

## Patents

`PATENTS.md` documents the patent screening of every method and what is excluded because of it.

## License

Licensed under any of EUPL-1.2, MIT or Apache-2.0, at your option. The texts are in `LICENSE-EUPL`, `LICENSE-MIT` and `LICENSE-APACHE`.
