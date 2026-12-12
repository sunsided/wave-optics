//! Helpers for complex vectors.

use num_complex::Complex;

/// A complex sample in double precision.
pub type C64 = Complex<f64>;

/// Returns `⟨a, b⟩ = Σ conj(a) b`.
pub fn dot(a: &[C64], b: &[C64]) -> C64 {
    a.iter().zip(b).map(|(a, b)| a.conj() * b).sum()
}

/// Returns the Euclidean norm.
pub fn norm(a: &[C64]) -> f64 {
    a.iter().map(C64::norm_sqr).sum::<f64>().sqrt()
}

/// Returns `‖a − b‖ / ‖b‖`.
pub fn relative_error(a: &[C64], b: &[C64]) -> f64 {
    let difference: Vec<_> = a.iter().zip(b).map(|(a, b)| a - b).collect();

    norm(&difference) / norm(b)
}

/// Returns `len` samples in the unit square around zero from a fixed pseudorandom sequence
/// (`SplitMix64`).
pub fn noise(len: usize, seed: u64) -> Vec<C64> {
    let mut state = seed;
    let mut next = || {
        state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);

        f64::from(u32::try_from((z ^ (z >> 31)) >> 32).expect("32 bits remain")) / 2f64.powi(32)
            - 0.5
    };

    (0..len).map(|_| C64::new(next(), next())).collect()
}
