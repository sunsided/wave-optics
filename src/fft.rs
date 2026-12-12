//! Unitary two-dimensional FFT.

use std::sync::Arc;

use num_complex::Complex;
use rustfft::{Fft, FftDirection, FftPlanner};

use crate::scalar::{Scalar, real};

/// A planned two-dimensional FFT. It scales by `1/√N` in both directions, so the inverse
/// is the adjoint.
#[derive(Clone)]
pub(crate) struct Fft2<T: Scalar> {
    /// Samples per row.
    nx: usize,
    /// Number of rows.
    ny: usize,
    /// Forward plans for rows and columns.
    forward: [Arc<dyn Fft<T>>; 2],
    /// Inverse plans for rows and columns.
    inverse: [Arc<dyn Fft<T>>; 2],
    /// The unitary scale, `1/√(nx ny)`.
    scale: T,
}

impl<T: Scalar> Fft2<T> {
    /// Plans transforms of `ny` rows with `nx` samples.
    pub(crate) fn new(nx: usize, ny: usize) -> Self {
        let mut planner = FftPlanner::new();
        let mut plan = |direction| [nx, ny].map(|n| planner.plan_fft(n, direction));

        Self {
            nx,
            ny,
            forward: plan(FftDirection::Forward),
            inverse: plan(FftDirection::Inverse),
            scale: T::round_from(real(nx * ny).sqrt().recip()),
        }
    }

    /// Returns the scratch length that the transforms need.
    pub(crate) fn scratch_len(&self) -> usize {
        let plans = self.forward.iter().chain(&self.inverse);
        let line = plans.map(|plan| plan.get_inplace_scratch_len()).max();

        self.nx * self.ny + line.unwrap_or(0)
    }

    /// Transforms `data` in place with the kernel `exp(-2πi jk/n)`.
    pub(crate) fn forward(&self, data: &mut [Complex<T>], scratch: &mut [Complex<T>]) {
        self.run(&self.forward, data, scratch);
    }

    /// Transforms `data` in place with the kernel `exp(+2πi jk/n)`, the inverse of
    /// [`Fft2::forward`].
    pub(crate) fn inverse(&self, data: &mut [Complex<T>], scratch: &mut [Complex<T>]) {
        self.run(&self.inverse, data, scratch);
    }

    /// Transforms all rows, then all columns, and applies the scale.
    fn run(
        &self,
        [rows, columns]: &[Arc<dyn Fft<T>>; 2],
        data: &mut [Complex<T>],
        scratch: &mut [Complex<T>],
    ) {
        let (transposed, line) = scratch.split_at_mut(self.nx * self.ny);

        rows.process_with_scratch(data, line);
        transpose(data, transposed, self.nx);
        columns.process_with_scratch(transposed, line);
        transpose(transposed, data, self.ny);

        for value in data {
            *value = value.scale(self.scale);
        }
    }
}

/// Writes the transpose of `from`, which has rows of `width` samples, to `to`.
fn transpose<T: Scalar>(from: &[Complex<T>], to: &mut [Complex<T>], width: usize) {
    let height = from.len() / width;

    for (y, row) in from.chunks_exact(width).enumerate() {
        for (x, &value) in row.iter().enumerate() {
            to[x * height + y] = value;
        }
    }
}
