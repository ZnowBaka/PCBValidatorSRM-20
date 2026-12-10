use crate::translator::types::*;
use i_overlay::core::overlay_rule::OverlayRule;
use i_overlay::float::single::SingleFloatOverlay;
use i_overlay::mesh::outline::offset::OutlineOffset;
use i_overlay::mesh::style::{LineJoin, OutlineStyle};

type Ring = Vec<[f64; 2]>;
type PolygonWithHoles = Vec<Ring>; // [0] = outer boundary, rest = holes
type PolygonSet = Vec<PolygonWithHoles>;

pub const NM_PER_MM: f64 = 1_000_000.0;

// ---------------------------------------------------------------------------------------------
// Bits and parameters
// ---------------------------------------------------------------------------------------------

pub enum BitKind {
    Flat { diameter_mm: f64 },
    V { tip_mm: f64, angle_deg: f64 }, // angle_deg = full included angle, e.g. 30
}

pub struct Bit {
    pub kind: BitKind,
}

impl Bit {
    /// Width of the groove this bit cuts at `depth_mm` (positive number).
    /// A flat end mill always cuts its diameter. A V-bit widens with depth.
    pub fn cut_width_mm(&self, depth_mm: f64) -> f64 {
        match self.kind {
            BitKind::Flat { diameter_mm } => diameter_mm,
            BitKind::V { tip_mm, angle_deg } => tip_mm + 2.0 * depth_mm * (angle_deg.to_radians() / 2.0).tan(),
        }
    }
}

pub struct IsolationParams {
    pub cut_width_mm: f64,        // from Bit::cut_width_mm at the chosen depth
    pub extra_clearance_mm: f64,  // 0.0 .. 0.05: keeps the cut edge slightly off the copper
    pub passes: u32,              // number of parallel loops per copper edge (>= 1)
    pub stepover_ratio: f64,      // fraction of cut width between passes, e.g. 0.6
    pub max_chord_error_mm: f64,  // arc flattening tolerance, e.g. 0.005
}

/// How far the tool CENTER sits from the copper edge on each pass, in nm.
/// Pass 0 puts the cut edge on the copper edge (plus clearance); each next pass moves outward.
pub fn pass_offsets_nm(p: &IsolationParams) -> Vec<f64> {
    let r = p.cut_width_mm / 2.0 + p.extra_clearance_mm;
    let step = p.cut_width_mm * p.stepover_ratio;
    (0..p.passes.max(1)).map(|i| (r + i as f64 * step) * NM_PER_MM).collect()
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
    ring.iter().map(|p| Position { x: p[0].round() as i64, y: p[1].round() as i64 }).collect()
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
    let theta = 2.0 * (1.0 - max_chord_error_nm / offset_nm).clamp(-1.0, 1.0).acos();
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

/// Make a ring counter-clockwise (positive shoelace area, Y up).
/// Call this on EVERY polygon before it goes into a NonZero overlay (see the note in the reply).
pub fn ensure_ccw(ring: &mut Vec<Position>) {
    let n = ring.len();
    if n < 3 {
        return;
    }
    let mut area2: i128 = 0;
    for i in 0..n {
        let j = (i + 1) % n;
        area2 += ring[i].x as i128 * ring[j].y as i128 - ring[j].x as i128 * ring[i].y as i128;
    }
    if area2 < 0 {
        ring.reverse();
    }
}

// ---------------------------------------------------------------------------------------------
// The step 4 entry point
// ---------------------------------------------------------------------------------------------

pub fn isolation_passes(islands: &[CopperIsland], p: &IsolationParams) -> (Vec<IsolationPass>, Vec<String>) {
    let copper = islands_to_set(islands);
    let tol_nm = p.max_chord_error_mm * NM_PER_MM;
    let mut passes = Vec::new();
    let mut warnings = Vec::new();

    for (i, offset_nm) in pass_offsets_nm(p).into_iter().enumerate() {
        let grown = grow(&copper, offset_nm, tol_nm);

        // Growing can only merge copper, never split it. If the number of separate copper
        // regions dropped, some gap was narrower than the tool and cannot be isolated.
        // Only pass 0 is an error: later passes merging just means "no room out there",
        // and the loops simply stop where the gap is used up.
        if i == 0 && grown.len() < copper.len() {
            warnings.push(format!(
                "{} copper regions merge when offset by {:.3} mm: a gap is narrower than the bit ({:.3} mm cut width). \
                 Use a narrower bit or less depth.",
                copper.len() - grown.len(),
                offset_nm / NM_PER_MM,
                p.cut_width_mm
            ));
        }

        passes.push(IsolationPass { offset_mm: offset_nm / NM_PER_MM, loops: set_to_loops(&grown) });
    }
    (passes, warnings)
}

/// Debug view: draw the loops as strokes so your existing SVG export can show them.
/// Adjust the Item/Shape names if yours differ.
pub fn passes_to_items(passes: &[IsolationPass], stroke_width_nm: i64) -> Vec<Item> {
    passes
        .iter()
        .flat_map(|pass| pass.loops.iter())
        .map(|l| {
            let mut path = l.clone();
            path.push(Position { x: l[0].x, y: l[0].y }); // close the loop for drawing
            Item { dark: true, shape: Shape::Stroke { path, width: stroke_width_nm } }
        })
        .collect()
}

// ---------------------------------------------------------------------------------------------
// Tests: run with `cargo test`. They need no Gerber file.
// ---------------------------------------------------------------------------------------------
#[cfg(test)]
mod tests {
    use super::*;

    fn circle(cx_mm: f64, cy_mm: f64, r_mm: f64, ccw: bool) -> Vec<Position> {
        let n = 64;
        (0..n)
            .map(|i| {
                let a = std::f64::consts::TAU * i as f64 / n as f64 * if ccw { 1.0 } else { -1.0 };
                Position {
                    x: ((cx_mm + r_mm * a.cos()) * NM_PER_MM).round() as i64,
                    y: ((cy_mm + r_mm * a.sin()) * NM_PER_MM).round() as i64,
                }
            })
            .collect()
    }

    fn square(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<Position> {
        let p = |x: f64, y: f64| Position { x: (x * NM_PER_MM) as i64, y: (y * NM_PER_MM) as i64 };
        vec![p(x0, y0), p(x1, y0), p(x1, y1), p(x0, y1)]
    }

    // Same shape as your copper layer: a pour with two round clearances, each holding a pad.
    fn test_board() -> Vec<CopperIsland> {
        let pour = CopperIsland {
            outer_boundary: square(1.0, 1.0, 40.5, 52.3),
            holes: vec![circle(7.62, 44.45, 0.9906, false), circle(34.29, 44.45, 0.9906, false)],
        };
        let pad = |cx| CopperIsland { outer_boundary: circle(cx, 44.45, 0.8382, true), holes: vec![] };
        vec![pour, pad(7.62), pad(34.29)]
    }

    fn params(width: f64) -> IsolationParams {
        IsolationParams { cut_width_mm: width, extra_clearance_mm: 0.0, passes: 1, stepover_ratio: 0.6, max_chord_error_mm: 0.005 }
    }

    #[test]
    fn square_grows_by_offset() {
        let sq = vec![CopperIsland { outer_boundary: square(0.0, 0.0, 10.0, 10.0), holes: vec![] }];
        let (passes, warnings) = isolation_passes(&sq, &params(2.0)); // radius 1 mm
        assert!(warnings.is_empty());
        let l = &passes[0].loops;
        assert_eq!(l.len(), 1);
        let (min_x, max_x) = (l[0].iter().map(|p| p.x).min().unwrap(), l[0].iter().map(|p| p.x).max().unwrap());
        assert!((min_x + 1_000_000).abs() < 10_000, "min_x = {min_x}");
        assert!((max_x - 11_000_000).abs() < 10_000, "max_x = {max_x}");
    }

    #[test]
    fn narrow_bit_isolates_pads() {
        // gap pad-to-pour is 0.1524 mm; a 0.127 mm bit fits.
        let (passes, warnings) = isolation_passes(&test_board(), &params(0.127));
        assert!(warnings.is_empty(), "{warnings:?}");
        // pour outer edge + 2 hole edges + 2 pad edges
        assert_eq!(passes[0].loops.len(), 5);
    }

    #[test]
    fn wide_bit_warns_and_merges() {
        let (passes, warnings) = isolation_passes(&test_board(), &params(0.2));
        assert_eq!(warnings.len(), 1);
        // pad and pour merged: only the pour's outer edge is left
        assert_eq!(passes[0].loops.len(), 1);
    }

    #[test]
    fn ccw_normalisation() {
        let mut cw = circle(0.0, 0.0, 1.0, false);
        ensure_ccw(&mut cw);
        let mut ccw = circle(0.0, 0.0, 1.0, true);
        let before = ccw.clone();
        ensure_ccw(&mut ccw);
        assert!(ccw.iter().zip(&before).all(|(a, b)| a.x == b.x && a.y == b.y));
        assert!(cw[0].y == 0 || cw[1].y > 0); // now runs counter-clockwise
    }
}