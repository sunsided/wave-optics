//! Scalar diffraction of sampled, complex two-dimensional fields in free space, built on
//! the FFT.
//!
//! # Choosing a propagator
//!
//! | Constructor | Model | Unitary | Use it when |
//! |---|---|---|---|
//! | [`Propagator::angular_spectrum`] | exact scalar | for propagating waves | `z` is at most about [`critical_distance`] |
//! | [`Propagator::fresnel_transfer`] | paraxial | yes | `z` is at most [`critical_distance`] |
//! | [`Propagator::fresnel_impulse`] | paraxial | no | `z` is at least [`critical_distance`] |
//! | [`Fraunhofer`] | far field | up to a factor | `z` is much larger than `a²/λ` for an aperture of radius `a` |
//!
//! The choice is the caller's. No constructor switches to another model.
//!
//! # Conventions
//!
//! - A wave that travels towards +z has the phase `exp(+ikz)` with `k = 2π/λ`.
//! - Fields are row-major slices. The origin is the sample `n / 2` along each axis.
//! - Lengths are in metres. Geometry is `f64` even for `f32` fields, because `kz` reaches
//!   millions of radians and `f32` cannot resolve its phase.
//! - All propagators except [`Fraunhofer`] treat the grid as periodic: light that leaves
//!   one side enters at the other. Pad the field with zeros to avoid this.
//!
//! # Adjoints
//!
//! Every propagator has an exact adjoint with respect to `⟨x, y⟩ = Σ conj(x) y`, which is
//! what reconstruction algorithms need. The adjoint is the inverse only where the table
//! says "unitary".
//!
//! # Example
//!
//! Light behind a round aperture, one centimetre downstream:
//!
//! ```
//! use num_complex::Complex;
//! use wave_optics::{Grid, Propagator, aperture};
//!
//! let grid = Grid::square(256, 4e-6)?;
//! let mut field: Vec<Complex<f32>> = grid.sample(aperture::circle(0.2e-3));
//!
//! Propagator::angular_spectrum(&grid, 500e-9, 0.01)?.apply(&mut field);
//!
//! let on_axis = field[grid.index(128, 128)].norm_sqr();
//! assert!(on_axis > 0.0);
//! # Ok::<(), wave_optics::Error>(())
//! ```

#![forbid(unsafe_code)]

pub mod aperture;
mod error;
mod fft;
mod fraunhofer;
mod grid;
mod propagator;
mod scalar;

/// Compiles the example in the README.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct Readme;

pub use error::Error;
pub use fraunhofer::Fraunhofer;
pub use grid::Grid;
pub use propagator::{Propagator, critical_distance};
pub use scalar::Scalar;
