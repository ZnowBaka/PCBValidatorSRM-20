use eframe::egui;

pub struct Camera {
    pub scale: f64,      // pixels per mm
    pub pan: egui::Vec2, // pixel offset of the board origin, Y up
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            scale: 10.0,
            pan: egui::Vec2::ZERO,
        }
    }
}

impl Camera {
    pub fn to_screen(&self, rect: egui::Rect, mm: [f64; 2]) -> egui::Pos2 {
        egui::pos2(
            (rect.min.x as f64 + self.pan.x as f64 + mm[0] * self.scale) as f32,
            (rect.max.y as f64 - self.pan.y as f64 - mm[1] * self.scale) as f32, // Y flip
        )
    }

    pub fn to_board(&self, rect: egui::Rect, pos: egui::Pos2) -> [f64; 2] {
        [
            (pos.x - rect.min.x - self.pan.x) as f64 / self.scale,
            (rect.max.y - pos.y - self.pan.y) as f64 / self.scale,
        ]
    }

    pub fn fit(&mut self, rect: egui::Rect, min: [f64; 2], max: [f64; 2]) {
        let width = (max[0] - min[0]).max(1e-6);
        let height = (max[1] - min[1]).max(1e-6);
        self.scale = (rect.width() as f64 / width).min(rect.height() as f64 / height) * 0.9;
        self.pan = egui::vec2(
            ((rect.width() as f64 - width * self.scale) / 2.0 - min[0] * self.scale) as f32,
            ((rect.height() as f64 - height * self.scale) / 2.0 - min[1] * self.scale) as f32,
        );
    }

    pub fn handle_input(&mut self, ui: &egui::Ui, response: &egui::Response) {
        let rect = response.rect;

        if response.dragged() {
            let delta = response.drag_delta();
            self.pan.x += delta.x;
            self.pan.y -= delta.y; // minus because Y is flipped
        }

        if response.hovered() {
            let scroll = ui.input(|input| input.smooth_scroll_delta.y);
            if scroll != 0.0 {
                if let Some(cursor) = response.hover_pos() {
                    let board_point = self.to_board(rect, cursor);
                    self.scale = (self.scale * (scroll as f64 * 0.005).exp()).clamp(0.5, 5000.0);
                    self.pan.x = (cursor.x - rect.min.x) - (board_point[0] * self.scale) as f32;
                    self.pan.y = (rect.max.y - cursor.y) - (board_point[1] * self.scale) as f32;
                }
            }
        }
    }
}
