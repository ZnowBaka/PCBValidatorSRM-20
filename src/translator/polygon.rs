use crate::types::*;
use std::f64::const::TAU;


pub fn item_to_polygons(item: &Item, max_cord_error: i64) -> Vec<Vec<Pt>> {
    let mut polygons = match &item.shape {
        Shape::Polygon(corners) => vec![corners.clone()],
        Shape::Disk { center, diameter } => {
            vec![circle_poly(*center, *diameter, max_cord_error)]
        }
        Shape::Stroke { path, width } => stroke_to_poly(path, *width, max_cord_error),
    };
    for polygon in &mut polygons {
        ensure_counter_clockwise(polygon)?;
    }
    polygons
}


fn circle_poly(center: Pt, diameter: i64, max_cord_error:i64) -> Vec<Pt> {
    let radius = diameter as f64 / 2.0;
    let max_angle_step = 2.0 * (1.0 - max_cord_error as f64 / radius).clamp(-1.0, 1.0).acos();
    let n = ((TAU / max_angle_step).ceil() as usize).max(8);
    (0..n).map(|i| {
        let angle = TAU * i as f64 / n as f64;
        Pt {
            x: center.x + (radius * angle.cos()).round() as i64,
            y: center.y + (radius * angle.sin()).round() as i64,
        }
    })
    .collect()
}

fn segment_rectangle(start: Pt, end: Pt, stroke_width: i64) -> Option<Vec<Pt>> {
    let delta_x = (end.x - start.x) as f64;
    let delta_y = (end.y - start.y) as f64;
    
    let segment_length: f64 = delta_x.hypot(delta_y);
    if segment_length < 1.0 {
        return None;
    }

    let half_width = stroke_width as f64 / 2.0;

    let normal_x = -delta_y / segment_length * half_width;
    let normal_y = delta_x / segment_length * half_width;

    let offset_point = |point: Pt, side: f64| Pt {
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

fn stroke_to_poly(path: &[Pt],stroke_width: i64, max_cord_error: i64) -> Vec<Vec<Pt>> {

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

fn twice_signed_area(polygon: &[Pt]) -> i128 {
    let mut area_sum = 0i128;
    for i in 0..polygon.len() {
        let current = polygon[i];
        let next = polygon[(i + 1) % polygon.len()];
        area_sum += current.x as i128 * next.y as i128 - next.x as i128 * current.y as i128;
    }
    area_sum
}

fn ensure_counter_clockwise(polygon: &mut Vec<Pt>) {
    if twice_signed_area(polygon) < 0 {
        polygon.reverse();
    }
}

