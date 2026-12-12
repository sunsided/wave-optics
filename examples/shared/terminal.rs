//! Draws intensities as text.

/// Characters from dark to bright.
const SHADES: &[u8] = b" .:-=+*#%@";

/// Returns the character for `value` between 0 and 1.
fn shade(value: f64) -> char {
    let steps = SHADES.iter().zip(1u8..);
    let level = value.clamp(0.0, 1.0) * 9.0 + 1.0;
    let found = steps
        .take_while(|&(_, step)| f64::from(step) <= level + 1e-9)
        .last();

    found.map_or(' ', |(&shade, _)| char::from(shade))
}

/// Returns a line of text for `values`, with `peak` as the brightest shade. The square root
/// makes faint light visible.
pub fn line(values: impl Iterator<Item = f64>, peak: f64) -> String {
    values.map(|value| shade((value / peak).sqrt())).collect()
}
