
use eframe::egui;
use egui_file_dialog::FileDialog;
use gerber_parser::GerberDoc;

use crate::board::layer::LoadedLayer;
use crate::board::loader::{grb_parse};
use crate::tools::bit::Bit;
use crate::translator::copper;
use crate::translator::interpret;
use crate::translator::types::*;

#[derive(PartialEq, Clone, Copy)]
pub(crate) enum ViewMode {
    Gerber,
    Toolpath,
}

pub struct PcbApp {
    pub(crate) path_text: String,
    pub(crate) expert_mode: bool,
    pub(crate) bits: Vec<Bit>,
    pub(crate) selected_bit: usize,
    pub(crate) view_mode: ViewMode,
    pub(crate) log: Vec<String>,
    pub(crate) layers: Vec<Shape>,
    pub(crate) fit_requested: bool,
    pub(crate) file_dialog: FileDialog,
    pub(crate) file_docs: Vec<GerberDoc>,
}

impl Default for PcbApp {
    fn default() -> Self {
        Self {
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

    fn shapes_to_draw(&mut self) {
        for doc in &self.file_docs {
            let item = interpret::interpret(&doc).unwrap();
            self.layers.push(item[1].shape.clone())
        }
    }

    pub(crate) fn generate(&mut self) {
        let bit = &self.bits[self.selected_bit];
        self.log.push(format!(
            "Generate: bit '{}', {:.2} mm/s, {:.3} mm/pass",
            bit.name, bit.feedrate_mm_s, bit.depth_per_pass_mm
        ));

        let docs = grb_parse(self.path_text.clone()).unwrap();
        self.log.push(format!("{} docs", docs.len()));
        let items = match interpret::interpret(&docs[2]) {
            Ok(items) => items,
            Err(error) => {
                self.log.push(format!("Interpret failed: {error}"));
                return;
            }
        };
        self.log.push(format!("{} items", items.len()));

        let islands = copper::build_copper(&items, 5_000);
        self.log.push(format!("{} islands", islands.len()));

        self.view_mode = ViewMode::Toolpath;
    }
}

impl eframe::App for PcbApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.handle_dropped_files(ui);
        crate::ui::show(self, ui);

        self.file_dialog.update(ui.ctx());
        if let Some(path) = self.file_dialog.take_picked() {
            self.path_text = path.display().to_string();
        }
    }
}
