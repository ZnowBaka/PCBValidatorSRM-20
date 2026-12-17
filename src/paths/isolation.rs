use crate::translator::{
    polygon::{ensure_counter_clockwise, stroke_to_poly},
    types::*,
};
use i_overlay::{
    core::{fill_rule::FillRule, overlay_rule::OverlayRule},
    float::single::SingleFloatOverlay,
    mesh::float::{
        outline::offset::OutlineOffset,
        style::{LineJoin, OutlineStyle},
    },
};

type Ring = Vec<[f64; 2]>;
type PolygonWithHoles = Vec<Ring>; // [0] = outer boundary, rest = holes
type PolygonSet = Vec<PolygonWithHoles>;

// parameters

pub struct IsolationParams {
    pub cut_width_mm: f64,       // from Bit::cut_width_mm at the chosen depth
    pub extra_clearance_mm: f64, // 0.0 .. 0.05: keeps the cut edge slightly off the copper
    pub passes: u32,             // number of parallel loops per copper edge (>= 1)
    pub stepover_ratio: f64,     // fraction of cut width between passes, e.g. 0.6
    pub max_chord_error_mm: f64, // arc flattening tolerance, e.g. 0.005
}

/// How far the tool CENTER sits from the copper edge on each pass, in nm.
/// Pass 0 puts the cut edge on the copper edge (plus clearance); each next pass moves outward.
pub fn pass_offsets_nm(p: &IsolationParams) -> Vec<f64> {
    let r = p.cut_width_mm / 2.0 + p.extra_clearance_mm;
    let step = p.cut_width_mm * p.stepover_ratio;
    (0..p.passes.max(1))
        .map(|i| (r + i as f64 * step) * NM_PER_MM)
        .collect()
}

// ---------------------------------------------------------------------------------------------
// Output
// ---------------------------------------------------------------------------------------------

pub struct IsolationPass {
    pub offset_mm: f64,
    /// Closed loops. The last point connects back to the first (it is NOT repeated).
    pub loops: Vec<Vec<Position>>,
}

// ---------------------------------------------------------------------------------------------
// Conversions between your island types and i_overlay's nested Vecs
// ---------------------------------------------------------------------------------------------

fn to_ring(points: &[Position]) -> Ring {
    points.iter().map(|p| [p.x as f64, p.y as f64]).collect()
}

fn from_ring(ring: &Ring) -> Vec<Position> {
    ring.iter()
        .map(|p| Position {
            x: p[0].round() as i64,
            y: p[1].round() as i64,
        })
        .collect()
}

pub fn islands_to_set(islands: &[CopperIsland]) -> PolygonSet {
    islands
        .iter()
        .map(|isl| {
            let mut poly = vec![to_ring(&isl.outer_boundary)];
            poly.extend(isl.holes.iter().map(|h| to_ring(h)));
            poly
        })
        .collect()
}

// ---------------------------------------------------------------------------------------------
// Geometry
// ---------------------------------------------------------------------------------------------

fn ring_area(ring: &Ring) -> f64 {
    let mut sum = 0.0;
    for i in 0..ring.len() {
        let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
        sum += a[0] * b[1] - b[0] * a[1];
    }
    (sum / 2.0).abs()
}

fn union(a: &PolygonSet, b: &PolygonSet) -> PolygonSet {
    a.overlay(b, OverlayRule::Union, FillRule::NonZero)
}

/// Grow the copper outward by `offset_nm`: outer edges move out, hole edges move into the hole.
///
/// `outline()` returns a band around the boundary, so we union that band with the original copper.
/// The result is the grown copper, and it stays correct whichever side of the boundary the band
/// covers (inside parts are already copper).
fn grow(copper: &PolygonSet, offset_nm: f64, max_chord_error_nm: f64) -> PolygonSet {
    // Round joins: a round tool sweeps a circular arc around every convex corner.
    // LineJoin::Round takes (max segment length / radius), which equals the angle per segment, and
    // the chord-error formula from the arc flattening step gives that angle directly.
    let theta = 2.0
        * (1.0 - max_chord_error_nm / offset_nm)
            .clamp(-1.0, 1.0)
            .acos();
    let style = OutlineStyle::new(offset_nm).line_join(LineJoin::Round(theta));
    let band: PolygonSet = copper.outline(&style);
    union(copper, &band)
}

/// Every ring of every polygon is one tool-center loop (outer boundaries and hole boundaries).
fn set_to_loops(set: &PolygonSet) -> Vec<Vec<Position>> {
    set.iter()
        .flat_map(|poly| poly.iter())
        .map(from_ring)
        .filter(|l| l.len() >= 3)
        .collect()
}

// ---------------------------------------------------------------------------------------------
// The step 4 entry point
// ---------------------------------------------------------------------------------------------

pub fn isolation_passes(
    islands: &[CopperIsland],
    p: &IsolationParams,
) -> (Vec<IsolationPass>, Vec<String>) {
    let copper = islands_to_set(islands);
    let tol_nm = p.max_chord_error_mm * NM_PER_MM;
    let mut passes = Vec::new();
    let mut warnings = Vec::new();

    for (i, offset_nm) in pass_offsets_nm(p).into_iter().enumerate() {
        let grown = grow(&copper, offset_nm, tol_nm);
        let loops = set_to_loops(&grown);
        let overlap_nm2 =
            cut_overlap_area_nm2(&loops, (p.cut_width_mm * NM_PER_MM) as i64, &copper);
        if overlap_nm2 > 25_000_000.0 {
            // (0.005 mm)^2: ignores rounding noise, catches real cuts into copper
            warnings.push(format!(
        "Pass {} would cut into copper (about {:.4} mm² overlap). A gap is narrower than the {:.3} mm bit.",
        i + 1,
        overlap_nm2 / 1e12,
        p.cut_width_mm
    ));
        }
        passes.push(IsolationPass {
            offset_mm: offset_nm / NM_PER_MM,
            loops: set_to_loops(&grown),
        });
    }
    (passes, warnings)
}
fn cut_overlap_area_nm2(loops: &[Vec<Position>], cut_width_nm: i64, copper: &PolygonSet) -> f64 {
    let mut cut_polys: Vec<Vec<Position>> = Vec::new();
    for l in loops {
        let mut path = l.clone();
        path.push(l[0]); // close the loop
        cut_polys.extend(stroke_to_poly(&path, cut_width_nm, 5_000));
        for p in &mut cut_polys {
            ensure_counter_clockwise(p)
        }
    }
    let cut: PolygonSet = cut_polys.iter().map(|p| vec![to_ring(p)]).collect();
    let overlap = cut.overlay(copper, OverlayRule::Intersect, FillRule::NonZero);
    overlap
        .iter()
        .map(|poly| ring_area(&poly[0]) - poly[1..].iter().map(ring_area).sum::<f64>())
        .sum()
}
