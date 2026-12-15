use crate::translator::types::*;

pub struct BitChoice {
    pub bit_index: usize,
    pub cut_width_mm: f64,
}

pub fn pick_bit(
    islands: &[CopperIsland],
    bits: &[offset::Bit],
    depth_mm: f64,
    extra_clearance_mm: f64,
) -> Option<BitChoice> {
    // 1. Upper bound from island-to-island gaps (ignore gaps wider than 2 mm).
    let gaps = island_gaps(islands, 2.0 * NM_PER_MM);
    let narrowest_mm = gaps
        .iter()
        .map(|g| g.width_nm / NM_PER_MM)
        .fold(f64::MAX, f64::min);
    let max_cut_mm = narrowest_mm - 2.0 * extra_clearance_mm;

    // 2. Widest bit that fits is the best: fewer passes, faster.
    let mut candidates: Vec<(usize, f64)> = bits
        .iter()
        .enumerate()
        .map(|(i, b)| (i, b.cut_width_mm(depth_mm)))
        .filter(|(_, w)| *w <= max_cut_mm)
        .collect();
    candidates.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());

    // 3. Confirm with the real check, falling back to narrower bits.
    for (bit_index, cut_width_mm) in candidates {
        let params = offset::IsolationParams {
            cut_width_mm,
            extra_clearance_mm,
            passes: 1,
            stepover_ratio: 0.6,
            max_chord_error_mm: 0.005,
        };
        let (_, warnings) = offset::isolation_passes(islands, &params);
        if warnings.is_empty() {
            return Some(BitChoice {
                bit_index,
                cut_width_mm,
            });
        }
    }
    None // no bit fits: tell the user the narrowest gap
}
