//! Declarative `.rig.json` specification schema for 2D hierarchical pixel-art rigs.

use std::collections::{BTreeMap, BTreeSet};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Top-level skeletal rig specification (`.rig.json`).
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RigSpec {
    pub name: String,
    pub width: u32,
    pub height: u32,
    /// Shared locked palette: either single-char keys (used directly in part rows)
    /// or named colour tokens mapped to `#rrggbb`.
    pub palette: BTreeMap<String, String>,
    #[serde(default = "default_light_dir")]
    pub light_dir: [f32; 2],
    #[serde(default)]
    pub ground_y: Option<i32>,
    #[serde(default)]
    pub outline: Option<RigOutlineSpec>,
    pub parts: BTreeMap<String, PartSpec>,
    pub bones: Vec<BoneSpec>,
    pub animations: BTreeMap<String, AnimSpec>,
}

fn default_light_dir() -> [f32; 2] {
    [-1.0, -1.0]
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RigOutlineSpec {
    pub color: String,
    /// When true, tint edges facing `light_dir` toward a subtle brighter shade
    /// or keep dark outline elsewhere (selective outlining / selout).
    #[serde(default)]
    pub selout: bool,
    #[serde(default)]
    pub light_color: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PartSpec {
    pub rows: Vec<String>,
    #[serde(default)]
    pub legend: Option<BTreeMap<String, String>>,
    #[serde(default)]
    pub pivot: [f64; 2],
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BoneSpec {
    pub id: String,
    #[serde(default)]
    pub parent: Option<String>,
    #[serde(default)]
    pub offset: [f64; 2],
    #[serde(default)]
    pub part: Option<String>,
    #[serde(default)]
    pub z: i32,
    #[serde(default)]
    pub sockets: BTreeMap<String, [f64; 2]>,
    #[serde(default)]
    pub secondary: Option<SecondarySpec>,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SecondarySpec {
    #[serde(default = "default_lag_frames")]
    pub lag_frames: f64,
    #[serde(default = "default_sway_amp")]
    pub sway_amp_deg: f64,
    #[serde(default = "default_damping")]
    pub damping: f64,
    #[serde(default)]
    pub phase: f64,
}

fn default_lag_frames() -> f64 {
    1.0
}
fn default_sway_amp() -> f64 {
    6.0
}
fn default_damping() -> f64 {
    0.35
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AnimSpec {
    #[serde(default = "default_fps")]
    pub fps: u32,
    #[serde(default)]
    pub frame_ms: Option<u32>,
    pub frames: usize,
    #[serde(default, rename = "loop")]
    pub loop_anim: bool,
    #[serde(default)]
    pub keyframes: Vec<KeyframeSpec>,
    #[serde(default)]
    pub overrides: Vec<PixelOverride>,
    #[serde(default)]
    pub events: BTreeMap<usize, Vec<String>>,
    #[serde(default)]
    pub boxes: BTreeMap<String, [i32; 4]>,
}

fn default_fps() -> u32 {
    10
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Ease {
    #[default]
    Linear,
    In,
    Out,
    Inout,
    Step,
}

impl Ease {
    pub fn apply(self, t: f64) -> f64 {
        let u = t.clamp(0.0, 1.0);
        match self {
            Self::Linear => u,
            Self::In => u * u,
            Self::Out => 1.0 - (1.0 - u) * (1.0 - u),
            Self::Inout => {
                if u < 0.5 {
                    2.0 * u * u
                } else {
                    1.0 - (-2.0 * u + 2.0).powi(2) / 2.0
                }
            }
            Self::Step => 0.0,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct KeyframeSpec {
    pub bone: String,
    pub frame: f64,
    #[serde(default)]
    pub angle: Option<f64>,
    #[serde(default)]
    pub dx: Option<f64>,
    #[serde(default)]
    pub dy: Option<f64>,
    #[serde(default)]
    pub sx: Option<f64>,
    #[serde(default)]
    pub sy: Option<f64>,
    #[serde(default)]
    pub z: Option<i32>,
    #[serde(default)]
    pub ease: Ease,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PixelOverride {
    pub frame: usize,
    #[serde(default)]
    pub x: i32,
    #[serde(default)]
    pub y: i32,
    pub rows: Vec<String>,
    #[serde(default)]
    pub legend: Option<BTreeMap<String, String>>,
}

/// Parse `#rrggbb` or `#rrggbbaa` into `[r, g, b, a]`.
pub fn parse_hex_rgba(s: &str) -> Result<[u8; 4], String> {
    let hex = s.trim().trim_start_matches('#');
    if hex.len() != 6 && hex.len() != 8 {
        return Err(format!("invalid hex colour '{s}' (expected #rrggbb)"));
    }
    let r = u8::from_str_radix(&hex[0..2], 16)
        .map_err(|_| format!("invalid hex colour '{s}'"))?;
    let g = u8::from_str_radix(&hex[2..4], 16)
        .map_err(|_| format!("invalid hex colour '{s}'"))?;
    let b = u8::from_str_radix(&hex[4..6], 16)
        .map_err(|_| format!("invalid hex colour '{s}'"))?;
    let a = if hex.len() == 8 {
        u8::from_str_radix(&hex[6..8], 16).map_err(|_| format!("invalid hex colour '{s}'"))?
    } else {
        255
    };
    Ok([r, g, b, a])
}

/// Resolve a colour token against optional local legend and top-level rig palette.
pub fn resolve_char_color(
    ch: char,
    legend: Option<&BTreeMap<String, String>>,
    palette: &BTreeMap<String, String>,
) -> Result<Option<[u8; 4]>, String> {
    if ch == '.' || ch == ' ' {
        return Ok(None);
    }
    let key = ch.to_string();
    let token = legend
        .and_then(|l| l.get(&key))
        .or_else(|| palette.get(&key))
        .ok_or_else(|| format!("unknown ASCII pixel glyph '{ch}'"))?;
    if token == "transparent" || token == "." {
        return Ok(None);
    }
    let resolved = palette.get(token).map(String::as_str).unwrap_or(token.as_str());
    Ok(Some(parse_hex_rgba(resolved)?))
}

/// Collect locked RGBA palette colors (preserving deterministic BTreeMap order + outline).
pub fn locked_palette(spec: &RigSpec) -> Result<Vec<[u8; 4]>, String> {
    let mut out = Vec::new();
    let mut push_unique = |c: [u8; 4]| {
        if c[3] > 0 && !out.contains(&c) {
            out.push(c);
        }
    };
    for v in spec.palette.values() {
        push_unique(parse_hex_rgba(v)?);
    }
    if let Some(ol) = &spec.outline {
        push_unique(parse_hex_rgba(&ol.color)?);
        if let Some(lc) = &ol.light_color {
            push_unique(parse_hex_rgba(lc)?);
        }
    }
    Ok(out)
}

/// Validate rig structure, canvas bounds, palette syntax, and bone/part references.
pub fn validate_rig(spec: &RigSpec) -> Result<(), String> {
    if spec.name.trim().is_empty() {
        return Err("rig name cannot be empty".into());
    }
    if spec.width == 0 || spec.height == 0 || spec.width > 512 || spec.height > 512 {
        return Err(format!(
            "rig canvas {}x{} must be within 1..=512",
            spec.width, spec.height
        ));
    }
    if spec.palette.is_empty() {
        return Err("rig requires at least one palette entry".into());
    }
    for (k, v) in &spec.palette {
        parse_hex_rgba(v).map_err(|e| format!("palette '{k}': {e}"))?;
    }
    if let Some(ol) = &spec.outline {
        parse_hex_rgba(&ol.color).map_err(|e| format!("outline.color: {e}"))?;
        if let Some(lc) = &ol.light_color {
            parse_hex_rgba(lc).map_err(|e| format!("outline.light_color: {e}"))?;
        }
    }
    if spec.bones.is_empty() {
        return Err("rig requires at least one bone".into());
    }
    let mut bone_ids = BTreeSet::new();
    for b in &spec.bones {
        if !bone_ids.insert(b.id.as_str()) {
            return Err(format!("duplicate bone id '{}'", b.id));
        }
        if let Some(part) = &b.part
            && !spec.parts.contains_key(part)
        {
            return Err(format!(
                "bone '{}' references unknown part '{}'",
                b.id, part
            ));
        }
    }
    for b in &spec.bones {
        if let Some(parent) = &b.parent
            && !bone_ids.contains(parent.as_str())
        {
            return Err(format!(
                "bone '{}' references unknown parent '{}'",
                b.id, parent
            ));
        }
    }
    if spec.animations.is_empty() {
        return Err("rig requires at least one animation".into());
    }
    for (aname, anim) in &spec.animations {
        if anim.frames == 0 {
            return Err(format!("animation '{aname}' must have at least 1 frame"));
        }
        for kf in &anim.keyframes {
            if !bone_ids.contains(kf.bone.as_str()) {
                return Err(format!(
                    "animation '{aname}' keyframe references unknown bone '{}'",
                    kf.bone
                ));
            }
        }
    }
    // Verify hierarchy is acyclic.
    let _ = crate::solver::topo_order(spec)?;
    Ok(())
}
