use std::f32::consts::TAU;

use crate::translator::types::*;

pub fn item_to_polygons(item: &Item, max_cord_error: i64) -> Vec<Vec<Position>> {
    let mut polygons = match &item.shape {
        Shape::Polygon(corners) => vec![corners.clone()],
        Shape::Disk { center, diameter } => {
            vec![circle_poly(*center, *diameter, max_cord_error)]
        }
        Shape::Stroke { path, width } => stroke_to_poly(path, *width, max_cord_error),
    };
    for polygon in &mut polygons {
        ensure_counter_clockwise(polygon);
    }
    polygons
}

fn circle_poly(center: Position, diameter: i64, max_cord_error: i64) -> Vec<Position> {
    let radius = diameter as f64 / 2.0;
    let max_angle_step = 2.0
        * (1.0 - max_cord_error as f64 / radius)
            .clamp(-1.0, 1.0)
            .acos();
    let n = ((TAU as f64 / max_angle_step).ceil() as usize).max(8);
    (0..n)
        .map(|i| {
            let angle = TAU as f64 * i as f64 / n as f64;
            Position {
                x: center.x + (radius * angle.cos()).round() as i64,
                y: center.y + (radius * angle.sin()).round() as i64,
            }
        })
        .collect()
}

fn segment_rectangle(start: Position, end: Position, stroke_width: i64) -> Option<Vec<Position>> {
    let delta_x = (end.x - start.x) as f64;
    let delta_y = (end.y - start.y) as f64;

    let segment_length: f64 = delta_x.hypot(delta_y);
    if segment_length < 1.0 {
        return None;
    }

    let half_width = stroke_width as f64 / 2.0;

    let normal_x = -delta_y / segment_length * half_width;
    let normal_y = delta_x / segment_length * half_width;

    let offset_point = |point: Position, side: f64| Position {
        x: point.x + (normal_x * side).round() as i64,
        y: point.y + (normal_y * side).round() as i64,
    };

    Some(vec![
        offset_point(start, 1.0),
        offset_point(end, 1.0),
        offset_point(end, -1.0),
        offset_point(start, -1.0),
    ])
}

pub fn stroke_to_poly(
    path: &[Position],
    stroke_width: i64,
    max_cord_error: i64,
) -> Vec<Vec<Position>> {
    let mut polygons = Vec::new();

    for &vertex in path {
        polygons.push(circle_poly(vertex, stroke_width, max_cord_error));
    }
    for segment in path.windows(2) {
        if let Some(rectangle) = segment_rectangle(segment[0], segment[1], stroke_width) {
            polygons.push(rectangle);
        }
    }
    polygons
}

fn twice_signed_area(polygon: &[Position]) -> i128 {
    let mut area_sum = 0i128;
    for i in 0..polygon.len() {
        let current = polygon[i];
        let next = polygon[(i + 1) % polygon.len()];
        area_sum += current.x as i128 * next.y as i128 - next.x as i128 * current.y as i128;
    }
    area_sum
}

pub fn ensure_counter_clockwise(polygon: &mut Vec<Position>) {
    if twice_signed_area(polygon) < 0 {
        polygon.reverse();
    }
}
