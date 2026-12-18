use crate::app::{PcbApp, ViewMode};
use eframe::egui;

pub fn show(app: &mut PcbApp, ui: &mut egui::Ui) {
    let (response, painter) =
        ui.allocate_painter(ui.available_size(), egui::Sense::click_and_drag());
    let rect = response.rect;
    painter.rect_filled(rect, 0.0, egui::Color32::BLACK);

    if app.fit_requested {
        let mut min = [f64::MAX; 2];
        let mut max = [f64::MIN; 2];
        let mut any = false;
        for board in app
            .layers
            .iter()
            .filter(|l| l.visible)
            .filter_map(|l| l.board.as_ref())
        {
            for axis in 0..2 {
                min[axis] = min[axis].min(board.min[axis]);
                max[axis] = max[axis].max(board.max[axis]);
            }
            any = true;
        }
        if any {
            app.camera.fit(rect, min, max);
            app.fit_requested = false;
        }
    }
    app.camera.handle_input(ui, &response);

    for layer in app.layers.iter().filter(|l| l.visible) {
        let Some(board) = &layer.board else { continue };
        let stroke = egui::Stroke::new(1.5, layer.color);
        for ring in &board.rings {
    let points: Vec<egui::Pos2> = ring
        .iter()
        .map(|&p| app.camera.to_screen(rect, p))
        .collect();

    if points.len() >= 3 {
        painter.add(egui::Shape::convex_polygon(
            points.clone(),
            layer.color,
            stroke,
        ));
    }
}
    }
    if app.view_mode == ViewMode::Toolpath {
        for (name, passes) in &app.differing_paths {
            let color = match name.as_str() {
                "top" => egui::Color32::from_rgb(255, 220, 0),
                "bottom" => egui::Color32::from_rgb(0, 200, 255),
                "outline" => egui::Color32::from_rgb(255, 80, 80),
                _ => egui::Color32::WHITE,
            };
            let stroke = egui::Stroke::new(1.5, color);
            for pass in passes {
                for path in pass {
                    let points: Vec<egui::Pos2> = path
                        .iter()
                        .map(|&p| app.camera.to_screen(rect, p))
                        .collect();
                    painter.add(egui::Shape::closed_line(points, stroke));
                }
            }
        }
    }
}
