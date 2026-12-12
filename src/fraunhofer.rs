//! Far-field diffraction.

use core::f64::consts::PI;

use num_complex::Complex;

use crate::error::{Error, positive};
use crate::fft::Fft2;
use crate::grid::Grid;
use crate::propagator::{carrier, check_buffers, zeros};
use crate::scalar::{Scalar, real};

/// Propagation to the far field, where the pattern is the Fourier transform of the source.
///
/// The output grid differs from the input grid: its pitch is `λz / (n · pitch)`. See
/// [`Fraunhofer::output_grid`].
///
/// The model drops the phase `k(x² + y²)/2z` of the source. This is valid for a source of
/// radius `a` if `z` is much larger than `a²/λ`.
///
/// # Adjoint and inverse
///
/// The propagator conserves energy as an integral over the area. As a map between sample
/// vectors it is a unitary map times the factor `s = √(area of an input sample / area of an
/// output sample)`. Divide the adjoint by `s²`, which is [`Fraunhofer::gain`], to get the
/// inverse.
#[derive(Clone)]
pub struct Fraunhofer<T: Scalar> {
    /// The transform between the planes.
    fft: Fft2<T>,
    /// The sampling of the far field.
    output: Grid,
    /// The phase and amplitude of every output sample.
    factor: Vec<Complex<T>>,
    /// The squared amplitude of `factor`, the same for every sample.
    gain: f64,
}

impl<T: Scalar> Fraunhofer<T> {
    /// Creates a far-field propagator from `grid` over the distance `z`.
    ///
    /// # Errors
    ///
    /// - [`Error::Wavelength`] if the wavelength is not positive and finite.
    /// - [`Error::Distance`] if `z` is not positive and finite.
    /// - [`Error::Pitch`] if the output pitch is out of range of `f64`.
    pub fn new(grid: &Grid, wavelength: f64, z: f64) -> Result<Self, Error> {
        positive(wavelength, Error::Wavelength)?;
        positive(z, Error::Distance)?;

        let (nx, ny) = grid.size();
        let (dx, dy) = grid.pitch();
        let (width, height) = grid.extent();
        let reach = wavelength * z;
        let output = Grid::new(nx, ny, reach / width, reach / height)?;

        // The unitary FFT contributes 1/√N, which the diffraction integral does not contain.
        let amplitude = dx * dy * real(grid.len()).sqrt() / reach;
        let constant = carrier(wavelength, z) * Complex::new(0.0, -amplitude);
        let factor = output.sample(|x, y| constant * Complex::cis(PI * (x * x + y * y) / reach));

        Ok(Self {
            fft: Fft2::new(nx, ny),
            output,
            factor,
            gain: amplitude * amplitude,
        })
    }

    /// Returns the sampling of the far field.
    #[must_use]
    pub fn output_grid(&self) -> &Grid {
        &self.output
    }

    /// Returns the ratio of the sample areas, input over output. The adjoint divided by this
    /// value is the inverse.
    #[must_use]
    pub fn gain(&self) -> f64 {
        self.gain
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
    /// [`Fraunhofer::scratch_len`].
    pub fn apply_with_scratch(&self, field: &mut [Complex<T>], scratch: &mut [Complex<T>]) {
        check_buffers(field, self.factor.len(), scratch, self.scratch_len());

        self.origin_to_front(field);
        self.fft.forward(field, scratch);
        self.origin_to_centre(field);

        for (value, &factor) in field.iter_mut().zip(&self.factor) {
            *value = *value * factor;
        }
    }

    /// Applies the adjoint to a far field in place. Allocates the scratch space.
    ///
    /// # Panics
    ///
    /// Panics if the length of `field` is not that of the grid.
    pub fn apply_adjoint(&self, field: &mut [Complex<T>]) {
        self.apply_adjoint_with_scratch(field, &mut zeros(self.scratch_len()));
    }

    /// Applies the adjoint to a far field in place.
    ///
    /// # Panics
    ///
    /// Panics if the length of `field` is not that of the grid, or `scratch` is shorter than
    /// [`Fraunhofer::scratch_len`].
    pub fn apply_adjoint_with_scratch(&self, field: &mut [Complex<T>], scratch: &mut [Complex<T>]) {
        check_buffers(field, self.factor.len(), scratch, self.scratch_len());

        for (value, factor) in field.iter_mut().zip(&self.factor) {
            *value = *value * factor.conj();
        }

        self.origin_to_front(field);
        self.fft.inverse(field, scratch);
        self.origin_to_centre(field);
    }

    /// Moves the origin from the centre of the grid to the first sample, as the FFT needs it.
    fn origin_to_front(&self, field: &mut [Complex<T>]) {
        let (nx, ny) = self.output.size();

        field.rotate_left(nx * (ny / 2));

        for row in field.chunks_exact_mut(nx) {
            row.rotate_left(nx / 2);
        }
    }

    /// Moves the origin from the first sample to the centre of the grid.
    fn origin_to_centre(&self, field: &mut [Complex<T>]) {
        let (nx, ny) = self.output.size();

        field.rotate_right(nx * (ny / 2));

        for row in field.chunks_exact_mut(nx) {
            row.rotate_right(nx / 2);
        }
    }
}
