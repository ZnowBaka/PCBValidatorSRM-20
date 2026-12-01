
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Position {
    pub x: i64,
    pub y: i64,
}

pub enum Shape {
    Polygon(Vec<Position>),
    Stroke { path: Vec<Position>, width: i64 },
    Disk { center: Position, diameter: i64 },
}

pub struct Item {
    pub dark: bool,
    pub shape: Shape,
}

struct CopperIsland {
    outer_boundary: Vec<Pt>,
    holes: Vec<Vec<Pt>>,
}
