use crate::translator::{geometry::BoardRings, types::*};
use eframe::egui::Color32;

#[derive(Clone, Copy)]
pub enum Unit {
    Millimeters,
    Inches,
}

pub struct LoadedLayer {
    pub name: String,
    pub kind: LayerKind, // Copper, Outline, Silkscreen, Mask
    pub islands: Vec<CopperIsland>,
    //pub geometry: LayerGeometry,
    pub board: Option<BoardRings>,
    pub visible: bool,
    pub color: Color32,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum LayerKind {
    Copper_top,
    Copper_bottom,
    Outline,
    Silkscreen,
    Mask,
}
pub fn guess_layer_kind(file_name: &str) -> Option<LayerKind> {
    let name = file_name.to_lowercase();
    if name.contains("top") || name.ends_with(".gtl") || name.ends_with(".gbl") {
        Some(LayerKind::Copper_top)
    } else if name.contains("bottom") || name.ends_with(".gbl") {
        Some(LayerKind::Copper_bottom)
    } else if name.contains("profile")
        || name.contains("edge_cuts")
        || name.ends_with(".gko")
        || name.ends_with(".gm1")
        || name.ends_with(".gml")
    {
        Some(LayerKind::Outline)
    } else if name.contains("silkscreen") || name.ends_with(".gto") || name.ends_with(".gbo") {
        Some(LayerKind::Silkscreen)
    } else if name.contains("soldermask") || name.ends_with(".gts") || name.ends_with(".gbs") {
        Some(LayerKind::Mask)
    } else {
        None
    }
}
pub fn unit_label(unit: Unit) -> &'static str {
    match unit {
        Unit::Millimeters => "mm",
        Unit::Inches => "in",
    }
}
