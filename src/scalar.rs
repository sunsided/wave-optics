//! The float types of field samples.

use num_traits::Float;
use rustfft::FftNum;

/// Float types that a field can have: `f32` and `f64`.
pub trait Scalar: Float + FftNum {
    /// Rounds `value` to this type.
    #[must_use]
    fn round_from(value: f64) -> Self;
}

impl Scalar for f32 {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "rounding to the field precision is the purpose"
    )]
    fn round_from(value: f64) -> Self {
        value as Self
    }
}

impl Scalar for f64 {
    fn round_from(value: f64) -> Self {
        value
    }
}

/// Converts a sample count or index to `f64`. Exact below 2⁵³, more than memory can hold.
#[expect(
    clippy::cast_precision_loss,
    reason = "a grid axis never has 2^53 samples"
)]
pub(crate) fn real(count: usize) -> f64 {
    count as f64
}
