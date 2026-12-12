//! Errors of the constructors.

use core::fmt;

/// An invalid physical or geometric parameter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// A grid has no samples along one axis, or more samples than `usize` can count.
    GridSize,
    /// The sample pitch is not positive and finite.
    Pitch,
    /// The wavelength is not positive and finite.
    Wavelength,
    /// The distance is not finite, or the model does not allow its value.
    Distance,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::GridSize => "the grid is empty or too large",
            Self::Pitch => "the sample pitch must be positive and finite",
            Self::Wavelength => "the wavelength must be positive and finite",
            Self::Distance => "the distance is not valid for this propagator",
        })
    }
}

impl core::error::Error for Error {}

/// Returns `value` if it is positive and finite, `error` otherwise.
pub(crate) fn positive(value: f64, error: Error) -> Result<f64, Error> {
    if value.is_finite() && value > 0.0 {
        Ok(value)
    } else {
        Err(error)
    }
}
