use eframe::egui::{Color32};
use egui_file_dialog::FileDialog;
use gerber_parser::GerberDoc;

use crate::board::{
    layer::{LayerKind, LoadedLayer, guess_layer_kind},
    loader::grb_parse,
};
use crate::tools::bit::Bit;
use crate::translator::{copper, geometry::islands_to_rings, interpret, types::*};
use crate::ui::canvas::camera::Camera;

#[derive(PartialEq, Clone, Copy)]
pub(crate) enum ViewMode {
    Gerber,
    Toolpath,
}

pub struct PcbApp {
    pub(crate) camera: Camera,
    pub(crate) path_text: String,
    pub(crate) expert_mode: bool,
    pub(crate) bits: Vec<Bit>,
    pub(crate) selected_bit: usize,
    pub(crate) view_mode: ViewMode,
    pub(crate) log: Vec<String>,
    pub(crate) layers: Vec<LoadedLayer>,
    pub(crate) fit_requested: bool,
    pub(crate) file_dialog: FileDialog,
    pub(crate) file_docs: Vec<(String, GerberDoc)>,
}

impl Default for PcbApp {
    fn default() -> Self {
        Self {
            camera: Camera::default(),
            path_text: String::new(),
            expert_mode: false,
            bits: vec![Bit::new("V-bit 30°", 0.1), Bit::new("End mill 0.8", 0.8)],
            selected_bit: 0,
            view_mode: ViewMode::Gerber,
            log: vec!["Ready. Drop a Gerber file on the window.".into()],
            layers: Vec::new(),
            fit_requested: false,
            file_dialog: FileDialog::new().add_file_filter_extensions(
                "Gerber and ZIP files",
                vec![
                    "gbr", "gtl", "gbl", "gts", "gbs", "gto", "gbo", "gm1", "gko", "gml", "zip",
                ],
            ),
            file_docs: Vec::new(),
        }
    }
}

impl PcbApp {
    fn handle_dropped_files(&mut self, ui: &egui::Ui) {
        let dropped = ui.input(|input| input.raw.dropped_files.clone());
        for file in dropped {
            let path = file.path();
            if path.is_file() {
                self.path_text = path.display().to_string();
                self.file_docs = grb_parse(self.path_text.clone()).unwrap();
            } else {
                self.log.push(format!("some shit gone wrong"));
            }
        }
    }

    pub(crate) fn open_file_browser(&mut self) {
        self.file_dialog.pick_file();
    }
    fn load_layers(&mut self) {
        self.layers.clear();
        let mut origin = Position {
            x: i64::MAX,
            y: i64::MAX,
        };
        let mut built: Vec<(String, LayerKind, Vec<CopperIsland>)> = Vec::new();

        for (name, doc) in &self.file_docs {
            let Some(kind) = guess_layer_kind(name) else {
                self.log
                    .push(format!("{name}: unknown layer type, skipped"));
                continue;
            };
            let items = match interpret::interpret(doc) {
                Ok(items) => items,
                Err(error) => {
                    self.log.push(format!("{name}: {error}"));
                    continue;
                }
            };
            let islands = copper::build_copper(&items, 5_000);
            for island in &islands {
                for p in &island.outer_boundary {
                    origin.x = origin.x.min(p.x);
                    origin.y = origin.y.min(p.y);
                }
            }
            built.push((name.clone(), kind, islands));
        }

        for (name, kind, islands) in built {
            let board = islands_to_rings(&islands, origin);
            self.layers.push(LoadedLayer {
                name,
                kind,
                islands,
                board,
                visible: matches!(kind, LayerKind::Copper | LayerKind::Outline),
                color: match kind {
                    LayerKind::Copper => Color32::from_rgb(200, 150, 50),
                    LayerKind::Outline => Color32::from_rgb(230, 220, 90),
                    LayerKind::Silkscreen => Color32::from_gray(200),
                    LayerKind::Mask => Color32::from_rgb(60, 140, 80),
                },
            });
        }
        self.fit_requested = true;
    }
fn load_from_path(&mut self, path: String) {
    self.path_text = path.clone();
    match grb_parse(path) {
        Ok(docs) => {
            self.file_docs = docs;
            self.load_layers();
        }
        Err(error) => self.log.push(format!("Load failed: {error}")),
    }
}
    pub(crate) fn generate(&mut self) {
        let (name, feedrate, depth) = {
            let bit = &self.bits[self.selected_bit];
            (bit.name.clone(), bit.feedrate_mm_s, bit.depth_per_pass_mm)
        };
        self.log.push(format!(
            "Generate: bit '{name}', {feedrate:.2} mm/s, {depth:.3} mm/pass"
        ));

        let copper_islands: usize = self
            .layers
            .iter()
            .filter(|layer| layer.kind == LayerKind::Copper)
            .map(|layer| layer.islands.len())
            .sum();
        self.log.push(format!("{copper_islands} copper islands"));

        self.view_mode = ViewMode::Toolpath;
    }
}
impl eframe::App for PcbApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.handle_dropped_files(ui);
        crate::ui::show(self, ui);

        self.file_dialog.update(ui.ctx());
        if let Some(path) = self.file_dialog.take_picked() {
            self.load_from_path(path.display().to_string()); // was: only set path_text
        }
    }
}
