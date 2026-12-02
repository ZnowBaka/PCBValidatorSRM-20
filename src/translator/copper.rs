use i_overlay::core::{ fill_rule::FillRule, overlay_rule::OverlayRule };
use i_overlay::float::single::SingleFloatOverlay;
use crate::translator::polygon::item_to_polygons;
use crate::translator::types::*;


type Ring = Vec<[f64; 2]>;
type PolygonWithHoles = Vec<Ring>;
type PolygonSet = Vec<PolygonWithHoles>;

fn polygons_to_rings(polygons: &[Vec<Position>]) -> Vec<Ring> {
    polygons
        .iter()
        .map(|polygon| polygon.iter().map(|p| [p.x as f64, p.y as f64]).collect())
        .collect()
}
fn apply_bool(
    current_copper: &PolygonSet,
    operand_rings: &[Ring],
    rule: OverlayRule
    ) -> PolygonSet {
    current_copper.overlay(&operand_rings.to_vec(), rule, FillRule::NonZero)
}

pub fn build_copper(items: &[Item], max_chord_error: i64) -> Vec<CopperIsland> {
    let mut copper: PolygonSet = Vec::new();

    for same_polarity_run in items.chunk_by(|a,b| a.dark == b.dark) {
        let run_polygons: Vec<Vec<Position>> = same_polarity_run
            .iter()
            .flat_map(|item| item_to_polygons(item, max_chord_error))
            .collect();
        let operand_rings = polygons_to_rings(&run_polygons);

        let rule = if same_polarity_run[0].dark {
            OverlayRule::Union
        } else {
            OverlayRule::Difference
        };
        copper = apply_bool(&copper, &operand_rings, rule);
    }
    copper_to_islands(&copper)
}

fn copper_to_islands(copper: &PolygonSet) -> Vec<CopperIsland> {
    let ring_to_points = |ring: &Ring| -> Vec<Position> {
        ring.iter()
            .map(|p| Position {
                x: p[0].round() as i64,
                y: p[1].round() as i64,
            })
        .collect()
    };
    copper
        .iter()
        .filter(|polygon| !polygon.is_empty())
        .map(|polygon| CopperIsland {
            outer_boundary: ring_to_points(&polygon[0]),
            holes: polygon[1..]
                .iter()
                .map(ring_to_points)
                .collect(),
        })
    .collect()
}
