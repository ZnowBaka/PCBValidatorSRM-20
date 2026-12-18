use eframe::egui;
use eframe::egui::Color32;
use egui_file_dialog::FileDialog;
use gerber_parser::GerberDoc;
use std::collections::HashMap;

use crate::board::{
    layer::{LayerKind, LoadedLayer, guess_layer_kind},
    loader::grb_parse,
};

use crate::paths::{
    gaps::pick_isolation_bit,
    isolation::{self, IsolationParams, isolation_passes},
};
use crate::tools::bit::*;
use crate::translator::{
    copper,
    geometry::{islands_to_rings, loops_to_mm},
    interpret,
    pos_converter::*,
    types::*,
};
use crate::ui::canvas::camera::Camera;

#[derive(PartialEq, Clone, Copy)]
pub(crate) enum ViewMode {
    Gerber,
    Toolpath,
}

pub struct PcbApp {
    pub(crate) origin: Position,
    pub(crate) camera: Camera,
    pub(crate) path_text: String,
    pub(crate) expert_mode: bool,
    pub(crate) bits: Vec<Bit>,
    pub(crate) selected_bit: usize,
    pub(crate) view_mode: ViewMode,
    pub(crate) log: Vec<String>,
    pub(crate) layers: Vec<LoadedLayer>,
    pub(crate) toolpath: Vec<Vec<Vec<[f64; 2]>>>,
    pub(crate) differing_paths: HashMap<String, Vec<Vec<Vec<[f64; 2]>>>>,
    pub(crate) fit_requested: bool,
    pub(crate) file_dialog: FileDialog,
    pub(crate) file_docs: Vec<(String, GerberDoc)>,
}

impl Default for PcbApp {
    fn default() -> Self {
        Self {
            origin: Position { x: 0, y: 0 },
            camera: Camera::default(),
            path_text: String::new(),
            expert_mode: false,
            bits: vec![
                Bit::v_bit("V-bit 30°", 0.1, 30.0),
                Bit::flat("End mill 0.8", 0.8),
            ],
            selected_bit: 0,
            view_mode: ViewMode::Gerber,
            log: vec!["Ready. Drop a Gerber file on the window.".into()],
            layers: Vec::new(),
            toolpath: Vec::new(),
            differing_paths: HashMap::new(),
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
                self.load_from_path(path.display().to_string());
            } else {
                self.log.push("Could not read the dropped file.".into());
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
                visible: matches!(
                    kind,
                    LayerKind::CopperTop | LayerKind::CopperBottom | LayerKind::Outline
                ),
                color: match kind {
                    LayerKind::CopperTop => Color32::from_rgb(200, 150, 50),
                    LayerKind::CopperBottom => Color32::from_rgb(150, 200, 50),
                    LayerKind::Outline => Color32::from_rgb(230, 220, 90),
                    LayerKind::Silkscreen => Color32::from_gray(200),
                    LayerKind::Mask => Color32::from_rgb(60, 140, 80),
                },
            });
        }
        self.origin = origin;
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
        let Some(layer_top) = self.layers.iter().find(|l| l.kind == LayerKind::CopperTop) else {
            self.log.push("No CopperTop layer loaded.".into());
            return;
        };
        let Some(layer_outline) = self.layers.iter().find(|l| l.kind == LayerKind::Outline) else {
            self.log.push("No Outline.".into());
            return;
        };
        let Some(layer_bottom) = self
            .layers
            .iter()
            .find(|l| l.kind == LayerKind::CopperBottom)
        else {
            self.log.push("No CopperBottom layer loaded.".into());
            return;
        };

        let bit = pick_isolation_bit(&layer_top.islands, &self.bits, 0.02).unwrap();
        self.log.push(format!("bit choice {}", bit.bit_index));
        let depth_mm = bit.depth_mm as f64;

        let top_params = IsolationParams {
            cut_width_mm: bit.cut_width_mm,
            extra_clearance_mm: 0.02,
            passes: 1,
            stepover_ratio: 0.6,
            max_chord_error_mm: 0.005,
        };
        let outine_params = IsolationParams {
            cut_width_mm: bit.cut_width_mm,
            extra_clearance_mm: 0.02,
            passes: 1,
            stepover_ratio: 0.6,
            max_chord_error_mm: 0.005,
        };

        let bottom_params = IsolationParams {
            cut_width_mm: bit.cut_width_mm,
            extra_clearance_mm: 0.02,
            passes: 1,
            stepover_ratio: 0.6,
            max_chord_error_mm: 0.005,
        };

        let (passes_top, warnings_top) = isolation_passes(&layer_top.islands, &top_params);
        let (passes_outline, warnings_outline) =
            isolation_passes(&layer_outline.islands, &outine_params);
        let (passes_bottom, warnings_bottom) =
            isolation_passes(&layer_bottom.islands, &bottom_params);

        self.toolpath = passes_top
            .iter()
            .map(|pass| loops_to_mm(&pass.loops, self.origin))
            .collect();
        self.differing_paths
            .insert("top".to_string(), self.toolpath.clone());

        self.toolpath = passes_outline
            .iter()
            .map(|pass| loops_to_mm(&pass.loops, self.origin))
            .collect();
        self.differing_paths
            .insert("outline".to_string(), self.toolpath.clone());

        self.toolpath = passes_bottom
            .iter()
            .map(|pass| loops_to_mm(&pass.loops, self.origin))
            .collect();
        self.differing_paths
            .insert("bottom".to_string(), self.toolpath.clone());

        self.log.extend(warnings_top);
        self.log.extend(warnings_outline);
        self.log.extend(warnings_bottom);
        self.log.push(format!(
            "{}top pass(es), {} loops in top pass
            {}outline pass(es), {} loops in ouline pass 
            {} bottom pass(es), {} loops in bottom pass ",
            passes_top.len(),
            passes_top.first().map_or(0, |p| p.loops.len()),
            passes_outline.len(),
            passes_outline.first().map_or(0, |p| p.loops.len()),
            passes_bottom.len(),
            passes_bottom.first().map_or(0, |p| p.loops.len()),
        ));
        let mut double_pos_vec = Vec::new();
        //let mut loops = Vec::new();
        for i in self.toolpath[0].iter().enumerate() {
            println!("this is I len{:?}", i.1.len());
            // .push to array tuple [STring, vec!] string = loop name IE traces
            for j in i.1.iter().enumerate() {
                double_pos_vec.push(DoublePos::new(&j.1));
            }
            //double_pos_vec.push()
            //println!("{:?}", self.toolpath);

            // for j in i.1.iter().enumerate() {
            //  println!("p9oop")
            //}
        }

        //for i in new tuple array, double_pos_vec(DoublePos::new())
        //for each steos convert to rml
        //write to file.
        for i in 0..double_pos_vec.len() {
            // println!("{:?}", double_pos_vec[i]);
        }
        self.view_mode = ViewMode::Toolpath;

        let bit_name = self.bits[bit.bit_index].name.clone();

        // HashMap order is random, so sort the names for a stable log.
        let mut names: Vec<&String> = self.differing_paths.keys().collect();
        names.sort();

        for name in names {
            let passes = &self.differing_paths[name];
            for (pass_index, pass) in passes.iter().enumerate() {
                for (loop_index, l) in pass.iter().enumerate() {
                    let (mut min_x, mut max_x) = (f64::MAX, f64::MIN);
                    let (mut min_y, mut max_y) = (f64::MAX, f64::MIN);
                    for p in l {
                        min_x = min_x.min(p[0]);
                        max_x = max_x.max(p[0]);
                        min_y = min_y.min(p[1]);
                        max_y = max_y.max(p[1]);
                    }
                    self.log.push(format!(
                "{name} pass {} loop {loop_index}: {} pts, {:.1} x {:.1} mm, bit {bit_name}",
                pass_index + 1,
                l.len(),
                max_x - min_x,
                max_y - min_y,
            ));
                }
            }
        }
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
