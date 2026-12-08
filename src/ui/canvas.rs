use eframe::egui::{self, Align2, Color32, FontId, Pos2, Sense, Stroke, Vec2};

use crate::app::{PcbApp};
use crate::board::layer::unit_label;

pub(super) fn show(app: &mut PcbApp, root: &mut egui::Ui) {
    egui::CentralPanel::default().show(root, |ui| {
        let (response, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
        let rect = response.rect;

        let fit_key = response.hovered() && ui.input(|input| input.key_pressed(egui::Key::F));
        if app.fit_requested || response.double_clicked() || fit_key {
            app.fit_requested = false;
        }

          //let unit = app
           // .layers
            //.iter()
            //.find(|layer| layer.visible)
            //.map(|layer| unit_label(layer.unit))
            //.unwrap_or("mm");

        if app.layers.is_empty() {
            painter.text(
                rect.center(),
                Align2::CENTER_CENTER,
                "Drop a Gerber file or .zip here\nor type its path above and press Enter",
                FontId::proportional(16.0),
                ui.visuals().weak_text_color(),
            );
        } else {
            
       }

    });
}
