//! Propagation between parallel planes with the same sampling.

use core::f64::consts::{PI, TAU};

use num_complex::Complex;

use crate::error::{Error, positive};
use crate::fft::Fft2;
use crate::grid::Grid;
use crate::scalar::{Scalar, real};

/// Free-space propagation over a fixed distance, as a filter in the frequency domain.
///
/// A negative distance propagates backwards. For the two angular spectrum models and the
/// Fresnel transfer function, the propagator over `-z` is the adjoint of the one over `z`.
#[derive(Clone)]
pub struct Propagator<T: Scalar> {
    /// The transform between space and frequency.
    fft: Fft2<T>,
    /// The transfer function in FFT order.
    transfer: Vec<Complex<T>>,
}

impl<T: Scalar> Propagator<T> {
    /// Creates an angular spectrum propagator, the exact solution of the scalar wave
    /// equation: `H(u, v) = exp(2πi z √(λ⁻² − u² − v²))`.
    ///
    /// Spatial frequencies above `1/λ` are evanescent. They decay with `|z|` in both
    /// directions, so propagating back does not restore them, and does not blow them up.
    /// They exist only on grids with a pitch below `λ/√2`.
    ///
    /// The grid undersamples the transfer function beyond about [`critical_distance`]. Pad the
    /// field with zeros to reach farther, or use [`Propagator::fresnel_impulse`].
    ///
    /// # Errors
    ///
    /// [`Error::Wavelength`] or [`Error::Distance`] if the value is not valid.
    pub fn angular_spectrum(grid: &Grid, wavelength: f64, z: f64) -> Result<Self, Error> {
        check(wavelength, z)?;

        Ok(Self::from_transfer(
            grid,
            grid.sample_frequencies(|u, v| plane_wave(wavelength, z, u, v)),
        ))
    }

    /// Creates a Fresnel propagator from its transfer function,
    /// `H(u, v) = exp(ikz) exp(−iπλz (u² + v²))`.
    ///
    /// The transfer function is adequately sampled up to [`critical_distance`].
    ///
    /// # Errors
    ///
    /// [`Error::Wavelength`] or [`Error::Distance`] if the value is not valid.
    pub fn fresnel_transfer(grid: &Grid, wavelength: f64, z: f64) -> Result<Self, Error> {
        check(wavelength, z)?;

        let carrier = carrier(wavelength, z);

        Ok(Self::from_transfer(
            grid,
            grid.sample_frequencies(|u, v| {
                carrier * Complex::cis(-PI * wavelength * z * (u * u + v * v))
            }),
        ))
    }

    /// Creates a Fresnel propagator from its sampled impulse response,
    /// `h(x, y) = exp(ikz)/(iλz) · exp(ik(x² + y²)/2z)`.
    ///
    /// The impulse response is adequately sampled from [`critical_distance`] on.
    ///
    /// The sampled response reaches half the extent of the grid in each direction. The result
    /// is accurate where no light arrives from farther away, and wrong near the border: keep
    /// the source small compared with the grid, or pad it with zeros.
    ///
    /// # Errors
    ///
    /// - [`Error::Wavelength`] if the wavelength is not valid.
    /// - [`Error::Distance`] if `z` is zero or not finite.
    pub fn fresnel_impulse(grid: &Grid, wavelength: f64, z: f64) -> Result<Self, Error> {
        check(wavelength, z)?;

        if z == 0.0 {
            return Err(Error::Distance);
        }

        let (dx, dy) = grid.pitch();
        // The unitary FFT contributes 1/√N, which a transfer function must not contain.
        let weight = dx * dy * real(grid.len()).sqrt();
        let amplitude = carrier(wavelength, z) * weight / Complex::new(0.0, wavelength * z);
        let response =
            |x: f64, y: f64| amplitude * Complex::cis(PI * (x * x + y * y) / (wavelength * z));

        let (nx, ny) = grid.size();
        let fft = Fft2::new(nx, ny);
        let mut transfer = grid.sample_wrapped(response);
        fft.forward(&mut transfer, &mut zeros(fft.scratch_len()));

        Ok(Self { fft, transfer })
    }

    /// Creates a propagator from a transfer function in FFT order.
    fn from_transfer(grid: &Grid, transfer: Vec<Complex<T>>) -> Self {
        let (nx, ny) = grid.size();

        Self {
            fft: Fft2::new(nx, ny),
            transfer,
        }
    }

    /// Returns the scratch length that the `_with_scratch` methods need.
    #[must_use]
    pub fn scratch_len(&self) -> usize {
        self.fft.scratch_len()
    }

    /// Propagates `field` in place. Allocates the scratch space.
    ///
    /// # Panics
    ///
    /// Panics if the length of `field` is not that of the grid.
    pub fn apply(&self, field: &mut [Complex<T>]) {
        self.apply_with_scratch(field, &mut zeros(self.scratch_len()));
    }

    /// Propagates `field` in place.
    ///
    /// # Panics
    ///
    /// Panics if the length of `field` is not that of the grid, or `scratch` is shorter than
    /// [`Propagator::scratch_len`].
    pub fn apply_with_scratch(&self, field: &mut [Complex<T>], scratch: &mut [Complex<T>]) {
        self.filter(field, scratch, |transfer| transfer);
    }

    /// Applies the adjoint to `field` in place. Allocates the scratch space.
    ///
    /// # Panics
    ///
    /// Panics if the length of `field` is not that of the grid.
    pub fn apply_adjoint(&self, field: &mut [Complex<T>]) {
        self.apply_adjoint_with_scratch(field, &mut zeros(self.scratch_len()));
    }

    /// Applies the adjoint to `field` in place.
    ///
    /// # Panics
    ///
    /// Panics if the length of `field` is not that of the grid, or `scratch` is shorter than
    /// [`Propagator::scratch_len`].
    pub fn apply_adjoint_with_scratch(&self, field: &mut [Complex<T>], scratch: &mut [Complex<T>]) {
        self.filter(field, scratch, |transfer| transfer.conj());
    }

    /// Multiplies the spectrum of `field` by the transfer function after `adjust`.
    fn filter(
        &self,
        field: &mut [Complex<T>],
        scratch: &mut [Complex<T>],
        adjust: impl Fn(Complex<T>) -> Complex<T>,
    ) {
        check_buffers(field, self.transfer.len(), scratch, self.scratch_len());

        self.fft.forward(field, scratch);

        for (value, &transfer) in field.iter_mut().zip(&self.transfer) {
            *value = *value * adjust(transfer);
        }

        self.fft.inverse(field, scratch);
    }
}

/// Returns the distance `n · pitch² / λ` at which both sampled Fresnel kernels are critically
/// sampled, in metres.
///
/// The transfer function is adequately sampled up to this distance, the impulse response
/// from this distance on. With different sampling along the axes there are two such
/// distances: this function returns the one for `n` samples with the given `pitch`.
///
/// Both conditions follow from the Nyquist theorem. The local frequency of the transfer
/// function peaks at `λz/(2·pitch)` and must not exceed `n·pitch/2`. The local frequency of
/// the impulse response peaks at `n·pitch/(2λz)` and must not exceed `1/(2·pitch)`.
#[must_use]
pub fn critical_distance(n: usize, pitch: f64, wavelength: f64) -> f64 {
    real(n) * pitch * pitch / wavelength
}

/// Checks the physical parameters that all models share.
fn check(wavelength: f64, z: f64) -> Result<(), Error> {
    positive(wavelength, Error::Wavelength)?;

    if z.is_finite() {
        Ok(())
    } else {
        Err(Error::Distance)
    }
}

/// Panics if `field` does not have `len` samples or `scratch` is too short.
pub(crate) fn check_buffers<T>(
    field: &[Complex<T>],
    len: usize,
    scratch: &[Complex<T>],
    scratch_len: usize,
) {
    assert_eq!(field.len(), len, "the field does not match the grid");
    assert!(
        scratch.len() >= scratch_len,
        "the scratch space is too short"
    );
}

/// Allocates `len` zeros.
pub(crate) fn zeros<T: Scalar>(len: usize) -> Vec<Complex<T>> {
    vec![Complex::new(T::zero(), T::zero()); len]
}

/// Returns `exp(ikz)`, computed from the fraction of a wavelength to keep its precision.
pub(crate) fn carrier(wavelength: f64, z: f64) -> Complex<f64> {
    Complex::cis(TAU * (z / wavelength).fract())
}

/// Returns the factor that a plane wave with the spatial frequencies `u` and `v` gains over
/// the distance `z`. Evanescent waves decay with `|z|`.
fn plane_wave(wavelength: f64, z: f64, u: f64, v: f64) -> Complex<f64> {
    let axial_squared = wavelength.powi(-2) - u * u - v * v;

    if axial_squared >= 0.0 {
        Complex::cis(TAU * (z * axial_squared.sqrt()).fract())
    } else {
        Complex::new((-TAU * z.abs() * (-axial_squared).sqrt()).exp(), 0.0)
    }
}
