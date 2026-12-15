use crate::translator::types::*;

pub struct BoardRings {
    pub rings: Vec<Vec<[f64; 2]>>, // every boundary, in mm
    pub min: [f64; 2],
    pub max: [f64; 2],
}

pub fn islands_to_rings(islands: &[CopperIsland], origin: Position) -> Option<BoardRings> {
    if islands.is_empty() {
        return None;
    }
    let mut board = BoardRings {
        rings: vec![],
        min: [f64::MAX; 2],
        max: [f64::MIN; 2],
    };
    for island in islands {
        for ring in std::iter::once(&island.outer_boundary).chain(island.holes.iter()) {
            let ring_mm: Vec<[f64; 2]> = ring
                .iter()
                .map(|p| [(p.x - origin.x) as f64 / 1e6, (p.y - origin.y) as f64 / 1e6])
                .collect();
            for point in &ring_mm {
                for axis in 0..2 {
                    board.min[axis] = board.min[axis].min(point[axis]);
                    board.max[axis] = board.max[axis].max(point[axis]);
                }
            }
            board.rings.push(ring_mm);
        }
    }
    Some(board)
}

pub fn loops_to_mm(loops: &[Vec<Position>], origin: Position) -> Vec<Vec<[f64; 2]>> {
    loops
        .iter()
        .map(|l| {
            l.iter()
                .map(|p| [(p.x - origin.x) as f64 / 1e6, (p.y - origin.y) as f64 / 1e6])
                .collect()
        })
        .collect()
}
