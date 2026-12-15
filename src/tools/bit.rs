#[derive(Clone)]
pub enum BitKind {
    Flat { diameter_mm: f64 },
    V { tip_mm: f64, angle_deg: f64 },
}

#[derive(Clone)]
pub struct Bit {
    pub name: String,
    pub kind: BitKind,
    pub feedrate_mm_s: f32,
    pub depth_per_pass_mm: f32,
    pub plunge_rate_mm_s: f32,
    pub spindle_rpm: u32,
    pub stepover_pct: f32,
}

impl Bit {
    pub fn cut_width_mm(&self, depth_mm: f64) -> f64 {
        match self.kind {
            BitKind::Flat { diameter_mm } => diameter_mm,
            BitKind::V { tip_mm, angle_deg } => {
                tip_mm + 2.0 * depth_mm * (angle_deg.to_radians() / 2.0).tan()
            }
        }
    }

    fn with_kind(name: &str, kind: BitKind) -> Self {
        Self {
            name: name.to_owned(),
            kind,
            feedrate_mm_s: 5.0,
            depth_per_pass_mm: 0.05,
            plunge_rate_mm_s: 1.0,
            spindle_rpm: 12_000,
            stepover_pct: 40.0,
        }
    }

    pub fn flat(name: &str, diameter_mm: f64) -> Self {
        Self::with_kind(name, BitKind::Flat { diameter_mm })
    }

    pub fn v_bit(name: &str, tip_mm: f64, angle_deg: f64) -> Self {
        Self::with_kind(name, BitKind::V { tip_mm, angle_deg })
    }
}
