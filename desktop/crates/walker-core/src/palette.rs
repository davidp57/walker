//! The 64-colour code palette and least-used-first suggestion (BIZ-048).
//! Mirror of `src/walker/services/palette.py`; contract-tested against `tests/fixtures/palette.json`.

pub const PALETTE: [&str; 64] = [
    "#d65151", "#dc756a", "#d66a51", "#dc8a6a", "#d68351", "#dca06a", "#d69c51", "#dcb56a", "#d0ab39", "#d6c251",
    "#d0c739", "#d2d651", "#bed039", "#b9d651", "#a1d039", "#a0d651", "#94d651", "#99dc6a", "#7bd651", "#83dc6a",
    "#62d651", "#6edc6a", "#51d65a", "#6adc7c", "#39d05f", "#51d67f", "#39d07b", "#51d698", "#39d098", "#51d6b1",
    "#39d0b4", "#51d6ca", "#51d6d6", "#6ad1dc", "#51bdd6", "#6abcdc", "#51a5d6", "#6aa7dc", "#518cd6", "#6a91dc",
    "#395fd0", "#5166d6", "#3942d0", "#5651d6", "#4c39d0", "#6f51d6", "#6839d0", "#8751d6", "#9451d6", "#ae6adc",
    "#ad51d6", "#c36adc", "#c651d6", "#d96adc", "#d651ce", "#dc6aca", "#d039ab", "#d651a9", "#d0398e", "#d65190",
    "#d03972", "#d65177", "#d03955", "#d6515e",
];

/// The palette colours with the minimal usage count across `used` (palette-only, case-insensitive).
pub fn least_used_colors<'a>(used: impl IntoIterator<Item = &'a str>) -> Vec<&'static str> {
    let mut counts = [0usize; 64];
    for color in used {
        let normalized = color.trim().to_lowercase();
        if let Some(i) = PALETTE.iter().position(|p| *p == normalized) {
            counts[i] += 1;
        }
    }
    let min = counts.iter().copied().min().unwrap_or(0);
    PALETTE.iter().zip(counts).filter(|(_, n)| *n == min).map(|(c, _)| *c).collect()
}

/// A random colour among the least-used ones.
pub fn suggest_color<'a>(used: impl IntoIterator<Item = &'a str>) -> &'static str {
    let candidates = least_used_colors(used);
    candidates[fastrand::usize(..candidates.len())]
}
