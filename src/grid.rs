//! Sampling grids.

use num_complex::Complex;

use crate::error::{Error, positive};
use crate::scalar::{Scalar, real};

/// A regular grid of `nx` × `ny` samples, stored row by row with `x` varying fastest.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Grid {
    /// Samples per row. Never zero.
    nx: usize,
    /// Number of rows. Never zero.
    ny: usize,
    /// Distance between columns in metres. Positive and finite.
    dx: f64,
    /// Distance between rows in metres. Positive and finite.
    dy: f64,
}

impl Grid {
    /// Creates a grid of `nx` × `ny` samples with the pitch `dx` × `dy` in metres.
    ///
    /// # Errors
    ///
    /// - [`Error::GridSize`] if an axis has no samples or `nx * ny` overflows.
    /// - [`Error::Pitch`] if a pitch is not positive and finite.
    pub fn new(nx: usize, ny: usize, dx: f64, dy: f64) -> Result<Self, Error> {
        if nx.checked_mul(ny).is_none_or(|len| len == 0) {
            return Err(Error::GridSize);
        }

        Ok(Self {
            nx,
            ny,
            dx: positive(dx, Error::Pitch)?,
            dy: positive(dy, Error::Pitch)?,
        })
    }

    /// Creates a grid of `n` × `n` samples with the same pitch along both axes.
    ///
    /// # Errors
    ///
    /// The same as [`Grid::new`].
    pub fn square(n: usize, pitch: f64) -> Result<Self, Error> {
        Self::new(n, n, pitch, pitch)
    }

    /// Returns the samples per row and the number of rows.
    #[must_use]
    pub fn size(&self) -> (usize, usize) {
        (self.nx, self.ny)
    }

    /// Returns the pitch along `x` and `y` in metres.
    #[must_use]
    pub fn pitch(&self) -> (f64, f64) {
        (self.dx, self.dy)
    }

    /// Returns the extent along `x` and `y` in metres, `n` times the pitch.
    #[must_use]
    pub fn extent(&self) -> (f64, f64) {
        (real(self.nx) * self.dx, real(self.ny) * self.dy)
    }

    /// Returns the number of samples, the required length of a field.
    #[must_use]
    #[expect(clippy::len_without_is_empty, reason = "a grid is never empty")]
    pub fn len(&self) -> usize {
        self.nx * self.ny
    }

    /// Returns the position of column `ix` and row `iy` in a field.
    #[must_use]
    pub fn index(&self, ix: usize, iy: usize) -> usize {
        iy * self.nx + ix
    }

    /// Returns the coordinate of column `ix` in metres. Column `nx / 2` is at zero.
    #[must_use]
    pub fn x(&self, ix: usize) -> f64 {
        (real(ix) - real(self.nx / 2)) * self.dx
    }

    /// Returns the coordinate of row `iy` in metres. Row `ny / 2` is at zero.
    #[must_use]
    pub fn y(&self, iy: usize) -> f64 {
        (real(iy) - real(self.ny / 2)) * self.dy
    }

    /// Samples the function `f(x, y)` of coordinates in metres.
    pub fn sample<T: Scalar>(&self, f: impl Fn(f64, f64) -> Complex<f64>) -> Vec<Complex<T>> {
        self.build(|ix, iy| f(self.x(ix), self.y(iy)))
    }

    /// Samples `f(x, y)` with the origin at the first sample and negative coordinates in
    /// the second half of each axis, the order of an FFT input.
    pub(crate) fn sample_wrapped<T: Scalar>(
        &self,
        f: impl Fn(f64, f64) -> Complex<f64>,
    ) -> Vec<Complex<T>> {
        self.build(|ix, iy| {
            f(
                wrapped(ix, self.nx) * self.dx,
                wrapped(iy, self.ny) * self.dy,
            )
        })
    }

    /// Samples `f(u, v)` at the spatial frequencies of the FFT, in cycles per metre and in
    /// FFT order.
    pub(crate) fn sample_frequencies<T: Scalar>(
        &self,
        f: impl Fn(f64, f64) -> Complex<f64>,
    ) -> Vec<Complex<T>> {
        let (width, height) = self.extent();

        self.build(|ix, iy| f(wrapped(ix, self.nx) / width, wrapped(iy, self.ny) / height))
    }

    /// Builds a field from a function of the column and row index.
    fn build<T: Scalar>(&self, f: impl Fn(usize, usize) -> Complex<f64>) -> Vec<Complex<T>> {
        let mut field = Vec::with_capacity(self.len());

        for iy in 0..self.ny {
            field.extend((0..self.nx).map(|ix| {
                let value = f(ix, iy);
                Complex::new(T::round_from(value.re), T::round_from(value.im))
            }));
        }

        field
    }
}

/// Maps the FFT index `i` of an axis with `n` samples to its signed index in `-n/2..n/2`.
fn wrapped(i: usize, n: usize) -> f64 {
    if i < n.div_ceil(2) {
        real(i)
    } else {
        -real(n - i)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The signed FFT index is right for even and odd lengths.
    #[test]
    fn wraps_indices() {
        let order = |n| (0..n).map(|i| wrapped(i, n)).collect::<Vec<_>>();

        assert_eq!(order(4), [0.0, 1.0, -2.0, -1.0]);
        assert_eq!(order(5), [0.0, 1.0, 2.0, -2.0, -1.0]);
    }

    /// Invalid sizes and pitches are rejected.
    #[test]
    fn rejects_invalid_grids() {
        assert_eq!(Grid::new(0, 4, 1.0, 1.0), Err(Error::GridSize));
        assert_eq!(Grid::new(usize::MAX, 2, 1.0, 1.0), Err(Error::GridSize));
        assert_eq!(Grid::new(4, 4, 1.0, 0.0), Err(Error::Pitch));
        assert_eq!(Grid::square(4, f64::NAN), Err(Error::Pitch));
    }
}
