use crate::paths::isolation::{self, IsolationParams};
use crate::tools::bit::{Bit, BitKind, BitRole};
use crate::translator::types::*;

pub struct BitChoice {
    pub bit_index: usize,
    pub cut_width_mm: f64,
    pub depth_mm: f64,
}

pub fn pick_isolation_bit(
    islands: &[CopperIsland],
    bits: &[Bit],
    extra_clearance_mm: f64,
) -> Result<BitChoice, String> {
    let gaps = island_gaps(islands, 10.0 * NM_PER_MM);
    let narrowest_mm = gaps
        .iter()
        .map(|g| g.width_nm / NM_PER_MM)
        .fold(f64::MAX, f64::min);
    let max_cut_mm = narrowest_mm - 2.0 * extra_clearance_mm;

    let mut candidates: Vec<(usize, f64, f64)> = Vec::new();
    for (i, bit) in bits
        .iter()
        .enumerate()
        .filter(|(_, b)| b.role == BitRole::Isolation)
    {
        match bit.kind {
            BitKind::Flat { diameter_mm } => {
                if diameter_mm <= max_cut_mm {
                    candidates.push((i, diameter_mm, bit.depth_per_pass_mm as f64));
                }
            }
            BitKind::V { tip_mm, angle_deg } => {
                let slope = 2.0 * (angle_deg.to_radians() / 2.0).tan();
                let depth = ((max_cut_mm - tip_mm) / slope)
                    .clamp(bit.min_depth_mm as f64, bit.max_depth_mm as f64);
                let width = bit.cut_width_mm(depth);
                if width <= max_cut_mm {
                    candidates.push((i, width, depth));
                }
            }
        }
     }

    // Flat bits first, then widest first.
    let is_flat = |i: usize| matches!(bits[i].kind, BitKind::Flat { .. });
    candidates.sort_by(|a, b| {
        is_flat(b.0)
            .cmp(&is_flat(a.0))
            .then(b.1.partial_cmp(&a.1).unwrap())
    });

    for (bit_index, cut_width_mm, depth_mm) in candidates {
        let params = IsolationParams {
            cut_width_mm,
            extra_clearance_mm,
            passes: 1,
            stepover_ratio: 0.6,
            max_chord_error_mm: 0.005,
        };
        let (_, warnings) = isolation::isolation_passes(islands, &params);
        if warnings.is_empty() {
            return Ok(BitChoice {
                bit_index,
                cut_width_mm,
                depth_mm,
            });
        }
    }

    Err(format!(
        "No isolation bit fits: narrowest gap is {:.3} mm, so the maximum cut is {:.3} mm.",
        narrowest_mm, max_cut_mm
    ))
}

/// Smallest edge-to-edge distance between two separate islands.
pub struct IslandGap {
    pub island_a: usize,
    pub island_b: usize,
    pub width_nm: f64,
}

struct Bounds {
    min_x: i64,
    min_y: i64,
    max_x: i64,
    max_y: i64,
}

fn island_rings(island: &CopperIsland) -> impl Iterator<Item = &Vec<Position>> {
    std::iter::once(&island.outer_boundary).chain(island.holes.iter())
}

fn island_bounds(island: &CopperIsland) -> Option<Bounds> {
    // Holes lie inside the outer boundary, so the outer boundary is enough.
    let mut points = island.outer_boundary.iter();
    let first = points.next()?;
    let mut bounds = Bounds {
        min_x: first.x,
        min_y: first.y,
        max_x: first.x,
        max_y: first.y,
    };
    for p in points {
        bounds.min_x = bounds.min_x.min(p.x);
        bounds.min_y = bounds.min_y.min(p.y);
        bounds.max_x = bounds.max_x.max(p.x);
        bounds.max_y = bounds.max_y.max(p.y);
    }
    Some(bounds)
}

/// Distance between two boxes (0 if they overlap).
fn bounds_distance(a: &Bounds, b: &Bounds) -> f64 {
    let dx = (a.min_x - b.max_x).max(b.min_x - a.max_x).max(0) as f64;
    let dy = (a.min_y - b.max_y).max(b.min_y - a.max_y).max(0) as f64;
    dx.hypot(dy)
}

fn point_segment_distance(p: Position, a: Position, b: Position) -> f64 {
    let (px, py) = (p.x as f64, p.y as f64);
    let (ax, ay) = (a.x as f64, a.y as f64);
    let (dx, dy) = (b.x as f64 - ax, b.y as f64 - ay);
    let length_squared = dx * dx + dy * dy;
    let t = if length_squared == 0.0 {
        0.0
    } else {
        (((px - ax) * dx + (py - ay) * dy) / length_squared).clamp(0.0, 1.0)
    };
    (px - (ax + t * dx)).hypot(py - (ay + t * dy))
}

/// Valid only for segments that do not cross, which holds for separate islands.
fn segment_distance(a0: Position, a1: Position, b0: Position, b1: Position) -> f64 {
    point_segment_distance(a0, b0, b1)
        .min(point_segment_distance(a1, b0, b1))
        .min(point_segment_distance(b0, a0, a1))
        .min(point_segment_distance(b1, a0, a1))
}

fn closest_distance(a: &CopperIsland, b: &CopperIsland) -> f64 {
    let mut closest = f64::MAX;
    for ring_a in island_rings(a) {
        for ring_b in island_rings(b) {
            for i in 0..ring_a.len() {
                let (a0, a1) = (ring_a[i], ring_a[(i + 1) % ring_a.len()]);
                for j in 0..ring_b.len() {
                    let (b0, b1) = (ring_b[j], ring_b[(j + 1) % ring_b.len()]);
                    closest = closest.min(segment_distance(a0, a1, b0, b1));
                }
            }
        }
    }
    closest
}

/// One entry per pair of islands closer than `search_limit_nm`.
/// Pairs whose bounding boxes are already farther apart than the limit are skipped.
pub fn island_gaps(islands: &[CopperIsland], search_limit_nm: f64) -> Vec<IslandGap> {
    let bounds: Vec<Option<Bounds>> = islands.iter().map(island_bounds).collect();
    let mut gaps = Vec::new();

    for a in 0..islands.len() {
        let Some(bounds_a) = &bounds[a] else { continue };
        for b in (a + 1)..islands.len() {
            let Some(bounds_b) = &bounds[b] else { continue };
            if bounds_distance(bounds_a, bounds_b) > search_limit_nm {
                continue;
            }
            let width_nm = closest_distance(&islands[a], &islands[b]);
            if width_nm <= search_limit_nm {
                gaps.push(IslandGap {
                    island_a: a,
                    island_b: b,
                    width_nm,
                });
            }
        }
    }
    gaps
}
