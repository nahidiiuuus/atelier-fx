//! Declarative `.vfx.json` specification schema and ramp/timeline resolvers.

use std::collections::BTreeMap;

use atelier_core::raster;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Top-level procedural VFX specification (`.vfx.json`).
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct VfxSpec {
    pub name: String,
    #[serde(default = "default_effect_type", rename = "type")]
    pub effect_type: EffectType,
    #[serde(default)]
    pub canvas: CanvasSpec,
    #[serde(default)]
    pub anchor: AnchorSpec,
    #[serde(default = "default_fps")]
    pub fps: u32,
    #[serde(default, rename = "loop")]
    pub loop_anim: bool,
    #[serde(default)]
    pub seed: u64,
    #[serde(default)]
    pub screen: bool,
    #[serde(default)]
    pub ramps: BTreeMap<String, RampSpec>,
    pub phases: Vec<PhaseSpec>,
    pub layers: Vec<LayerSpec>,
    #[serde(default)]
    pub order: Vec<String>,
    #[serde(default)]
    pub outputs: OutputsSpec,
    #[serde(default)]
    pub outline: Option<OutlineSpec>,
}

fn default_effect_type() -> EffectType {
    EffectType::Custom
}

fn default_fps() -> u32 {
    30
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum EffectType {
    Slash,
    Explosion,
    Fire,
    Smoke,
    Magic,
    Lightning,
    Portal,
    HitSpark,
    #[default]
    Custom,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum CanvasSpec {
    #[default]
    AutoDefault,
    Auto(CanvasAuto),
    Size([u32; 2]),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum CanvasAuto {
    Auto,
}

impl CanvasSpec {
    pub fn explicit_size(&self) -> Option<[u32; 2]> {
        match self {
            Self::Size(sz) => Some(*sz),
            Self::AutoDefault | Self::Auto(_) => None,
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum AnchorSpec {
    #[default]
    CenterDefault,
    Named(AnchorName),
    Point([i32; 2]),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum AnchorName {
    Center,
    Bottom,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct OutputsSpec {
    pub emissive: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct OutlineSpec {
    pub color: String,
    #[serde(default)]
    pub rim_light: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum RampSpec {
    Explicit {
        colors: Vec<String>,
        #[serde(default)]
        kind: RampKind,
    },
    Generated {
        base: String,
        #[serde(default = "default_ramp_steps")]
        steps: usize,
        #[serde(default = "default_hue_shift")]
        hue_shift: f32,
        #[serde(default)]
        kind: RampKind,
    },
}

fn default_ramp_steps() -> usize {
    5
}

fn default_hue_shift() -> f32 {
    0.35
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum RampKind {
    #[default]
    Emissive,
    Smoke,
    Solid,
}

impl RampSpec {
    /// Resolve ramp into RGB hex colors ordered dark → light.
    pub fn resolve_rgb(&self) -> Result<Vec<[u8; 3]>, String> {
        match self {
            Self::Explicit { colors, .. } => {
                if colors.len() < 2 {
                    return Err("ramp requires at least 2 colours".into());
                }
                colors.iter().map(|c| parse_hex_rgb(c)).collect()
            }
            Self::Generated {
                base,
                steps,
                hue_shift,
                ..
            } => {
                let n = (*steps).clamp(2, 16);
                let [r, g, b] = parse_hex_rgb(base)?;
                let (h, s, _l) = raster::rgb_to_hsl(r, g, b);
                let mut out = Vec::with_capacity(n);
                for i in 0..n {
                    let t = i as f32 / (n - 1) as f32;
                    // Cool shadows (shift toward blue/purple), warm highlights (toward yellow).
                    let shift = (t - 0.5) * (*hue_shift) * 55.0;
                    let target_h = (h + shift).rem_euclid(360.0);
                    let target_l = (0.14 + t * 0.80).clamp(0.05, 0.99);
                    let target_s = if i == n - 1 && target_l > 0.90 {
                        (s * 0.45).clamp(0.0, 1.0)
                    } else {
                        (s * (0.78 + 0.30 * (1.0 - (t - 0.45).abs() * 1.4))).clamp(0.08, 1.0)
                    };
                    let rgba = raster::hsl_to_rgb(target_h, target_s, target_l);
                    out.push([rgba[0], rgba[1], rgba[2]]);
                }
                Ok(out)
            }
        }
    }

    pub fn kind(&self) -> RampKind {
        match self {
            Self::Explicit { kind, .. } | Self::Generated { kind, .. } => *kind,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PhaseSpec {
    pub name: String,
    pub ticks: usize,
    #[serde(default)]
    pub fast: bool,
    #[serde(default)]
    pub events: Vec<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Ease {
    #[default]
    Linear,
    In,
    Out,
    Inout,
}

impl Ease {
    pub fn apply(self, t: f32) -> f32 {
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
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum KeyedF32 {
    Scalar(f32),
    Range([f32; 2]),
    Keyed {
        keys: Vec<[f32; 2]>,
        #[serde(default)]
        ease: Ease,
    },
}

impl Default for KeyedF32 {
    fn default() -> Self {
        Self::Scalar(0.0)
    }
}

impl KeyedF32 {
    pub fn scalar(v: f32) -> Self {
        Self::Scalar(v)
    }

    pub fn eval(&self, u: f32) -> f32 {
        match self {
            Self::Scalar(v) => *v,
            Self::Range([a, b]) => a + (b - a) * u.clamp(0.0, 1.0),
            Self::Keyed { keys, ease } => {
                if keys.is_empty() {
                    return 0.0;
                }
                if keys.len() == 1 || u <= keys[0][0] {
                    return keys[0][1];
                }
                let last = keys[keys.len() - 1];
                if u >= last[0] {
                    return last[1];
                }
                for w in keys.windows(2) {
                    let (t0, v0) = (w[0][0], w[0][1]);
                    let (t1, v1) = (w[1][0], w[1][1]);
                    if u >= t0 && u <= t1 {
                        let span = (t1 - t0).max(1e-6);
                        let f = ease.apply((u - t0) / span);
                        return v0 + (v1 - v0) * f;
                    }
                }
                last[1]
            }
        }
    }

    pub fn max_value(&self) -> f32 {
        match self {
            Self::Scalar(v) => *v,
            Self::Range([a, b]) => a.max(*b),
            Self::Keyed { keys, .. } => keys
                .iter()
                .map(|k| k[1])
                .fold(f32::NEG_INFINITY, f32::max)
                .max(0.0),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum LayerRole {
    #[default]
    Body,
    Flash,
    Fire,
    Smoke,
    Spark,
    Rim,
    Dark,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum ValueMode {
    #[default]
    Radial,
    Sweep,
    Flat,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum MirrorMode {
    #[default]
    None,
    X,
    Y,
    Xy,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LayerSpec {
    pub id: String,
    pub kind: LayerKind,
    #[serde(default)]
    pub during: Vec<String>,
    pub ramp: String,
    #[serde(default)]
    pub role: LayerRole,
    #[serde(default)]
    pub tag: Option<String>,
    #[serde(default)]
    pub mirror: MirrorMode,
    #[serde(default = "default_min_cluster")]
    pub min_cluster: usize,
    #[serde(default)]
    pub at: Option<[f32; 2]>,
    #[serde(default = "default_one")]
    pub value: KeyedF32,
    #[serde(default)]
    pub value_mode: ValueMode,
    #[serde(default = "default_edge")]
    pub edge: f32,
    #[serde(default)]
    pub tail: f32,
    #[serde(default)]
    pub shape: Option<ShapeSpec>,
    #[serde(default)]
    pub mask: Option<ShapeSpec>,
    #[serde(default)]
    pub break_up: Option<BreakUpSpec>,
    #[serde(default)]
    pub noise: Option<NoiseSpec>,
    #[serde(default)]
    pub radial_falloff: Option<f32>,
    #[serde(default)]
    pub threshold: Option<KeyedF32>,
    #[serde(default)]
    pub polar: bool,
    #[serde(default)]
    pub flow: Option<[f32; 2]>,
    #[serde(default)]
    pub swirl: Option<f32>,
    #[serde(default)]
    pub emit: Option<EmitSpec>,
    #[serde(default)]
    pub velocity: Option<VelocitySpec>,
    #[serde(default)]
    pub drag: Option<f32>,
    #[serde(default)]
    pub gravity: Option<f32>,
    #[serde(default)]
    pub wind: Option<[f32; 2]>,
    #[serde(default)]
    pub life: Option<[f32; 2]>,
    #[serde(default)]
    pub stamp: Option<StampSpec>,
    #[serde(default)]
    pub value_over_life: Option<KeyedF32>,
    #[serde(default)]
    pub bolt: Option<BoltSpec>,
    #[serde(default)]
    pub trail: Option<TrailSpec>,
    #[serde(default)]
    pub dither: bool,
}

fn default_min_cluster() -> usize {
    2
}

fn default_one() -> KeyedF32 {
    KeyedF32::Scalar(1.0)
}

fn default_edge() -> f32 {
    0.45
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum LayerKind {
    Shape,
    Field,
    Particles,
    Bolt,
    Trail,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ShapeSpec {
    pub sdf: SdfKind,
    #[serde(default)]
    pub r: Option<KeyedF32>,
    #[serde(default)]
    pub rx: Option<KeyedF32>,
    #[serde(default)]
    pub ry: Option<KeyedF32>,
    #[serde(default)]
    pub width: Option<KeyedF32>,
    #[serde(default)]
    pub height: Option<KeyedF32>,
    #[serde(default)]
    pub length: Option<KeyedF32>,
    #[serde(default)]
    pub from: Option<KeyedF32>,
    #[serde(default)]
    pub to: Option<KeyedF32>,
    #[serde(default)]
    pub peak: Option<f32>,
    #[serde(default)]
    pub sharp: Option<f32>,
    #[serde(default)]
    pub taper: Option<f32>,
    #[serde(default)]
    pub points: Option<usize>,
    #[serde(default)]
    pub inner: Option<f32>,
    #[serde(default)]
    pub rotate: Option<KeyedF32>,
    #[serde(default)]
    pub squash: Option<f32>,
    #[serde(default)]
    pub verts: Option<Vec<[f32; 2]>>,
    #[serde(default)]
    pub a: Option<[f32; 2]>,
    #[serde(default)]
    pub b: Option<[f32; 2]>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum SdfKind {
    Circle,
    Ellipse,
    Ring,
    Arc,
    Crescent,
    Star,
    Polygon,
    Box,
    Capsule,
    Beam,
    Rays,
    Heart,
    Ripple,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BreakUpSpec {
    #[serde(default)]
    pub after: f32,
    #[serde(default)]
    pub noise: NoiseKind,
    #[serde(default = "default_break_scale")]
    pub scale: f32,
    #[serde(default = "default_one_f32")]
    pub amount: f32,
    #[serde(default = "default_bias")]
    pub bias: f32,
    #[serde(default)]
    pub ease: Ease,
}

fn default_break_scale() -> f32 {
    20.0
}

fn default_one_f32() -> f32 {
    1.0
}

fn default_bias() -> f32 {
    0.35
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum NoiseKind {
    #[default]
    Value,
    Fbm,
    Worley,
    Angular,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NoiseSpec {
    #[serde(default)]
    pub kind: NoiseKind,
    #[serde(default = "default_noise_scale")]
    pub scale: f32,
    #[serde(default = "default_noise_speed")]
    pub speed: f32,
    #[serde(default)]
    pub invert: bool,
    #[serde(default = "default_octaves")]
    pub octaves: usize,
}

fn default_noise_scale() -> f32 {
    5.0
}

fn default_noise_speed() -> f32 {
    0.1
}

fn default_octaves() -> usize {
    3
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EmitSpec {
    #[serde(default)]
    pub mode: EmitMode,
    #[serde(default = "default_count")]
    pub count: CountSpec,
    #[serde(default)]
    pub from: EmitArea,
    #[serde(default)]
    pub rate: Option<f32>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum EmitMode {
    #[default]
    Burst,
    Stream,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum CountSpec {
    Fixed(usize),
    Range([usize; 2]),
}

fn default_count() -> CountSpec {
    CountSpec::Fixed(6)
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct EmitArea {
    pub area: AreaKind,
    pub at: Option<[f32; 2]>,
    pub r: Option<f32>,
    pub rx: Option<f32>,
    pub ry: Option<f32>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum AreaKind {
    #[default]
    Point,
    Circle,
    Ring,
    Box,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct VelocitySpec {
    pub speed: Option<SpeedSpec>,
    pub angle: Option<AngleSpec>,
    pub spread: Option<f32>,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum SpeedSpec {
    Fixed(f32),
    Range([f32; 2]),
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum AngleSpec {
    Deg(f32),
    Dir(String),
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StampSpec {
    #[serde(default)]
    pub kind: StampKind,
    #[serde(default)]
    pub size: Option<KeyedF32>,
    #[serde(default)]
    pub r: Option<KeyedF32>,
    #[serde(default)]
    pub erode: Option<ErodeKind>,
    #[serde(default)]
    pub erode_angle: Option<f32>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum StampKind {
    #[default]
    Dot,
    Plus,
    Streak,
    Puff,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum ErodeKind {
    Crescent,
    Circle,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BoltSpec {
    pub from: [f32; 2],
    pub to: [f32; 2],
    #[serde(default = "default_segments")]
    pub segments: usize,
    #[serde(default = "default_jitter")]
    pub jitter: f32,
    #[serde(default = "default_branches")]
    pub branches: usize,
    #[serde(default = "default_reseed")]
    pub reseed: usize,
    #[serde(default = "default_thickness")]
    pub thickness: KeyedF32,
}

fn default_segments() -> usize {
    8
}
fn default_jitter() -> f32 {
    6.0
}
fn default_branches() -> usize {
    2
}
fn default_reseed() -> usize {
    2
}
fn default_thickness() -> KeyedF32 {
    KeyedF32::Scalar(2.0)
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TrailSpec {
    pub target: String,
    #[serde(default = "default_trail_frames")]
    pub frames: usize,
    #[serde(default = "default_trail_decay")]
    pub decay: f32,
}

fn default_trail_frames() -> usize {
    3
}
fn default_trail_decay() -> f32 {
    0.55
}

/// Parse `#rrggbb` or `#rrggbbaa` into `[r, g, b]`.
pub fn parse_hex_rgb(s: &str) -> Result<[u8; 3], String> {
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
    Ok([r, g, b])
}

/// Format `[r, g, b]` as lowercase `#rrggbb`.
pub fn to_hex(rgb: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2])
}

/// Compute perceptual OKLab lightness `L` in `[0.0, 1.0]` for an sRGB triple.
pub fn oklab_l(rgb: [u8; 3]) -> f32 {
    let lin = |c: u8| {
        let s = c as f32 / 255.0;
        if s <= 0.04045 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    let (r, g, b) = (lin(rgb[0]), lin(rgb[1]), lin(rgb[2]));
    let l = 0.41222146 * r + 0.53633255 * g + 0.051445995 * b;
    let m = 0.2119035 * r + 0.6806995 * g + 0.10739696 * b;
    let s = 0.08830246 * r + 0.28171885 * g + 0.6299787 * b;
    let l_ = l.cbrt();
    let m_ = m.cbrt();
    let s_ = s.cbrt();
    (0.21045426 * l_ + 0.7936178 * m_ - 0.004072047 * s_).clamp(0.0, 1.0)
}

/// Relative luminance `0.2126 R + 0.7152 G + 0.0722 B` in `[0.0, 1.0]`.
pub fn luma_01(rgb: [u8; 3]) -> f32 {
    (0.2126 * rgb[0] as f32 + 0.7152 * rgb[1] as f32 + 0.0722 * rgb[2] as f32) / 255.0
}

/// Resolved timeline frame descriptor.
#[derive(Clone, Debug)]
pub struct TimelineFrame {
    pub index: usize,
    pub tick: usize,
    pub duration_ms: u32,
    pub phase_name: String,
    pub phase_u: f32,
    pub fast: bool,
    pub events: Vec<String>,
}

/// Resolved phase span in ticks.
#[derive(Clone, Debug)]
pub struct PhaseSpan {
    pub name: String,
    pub start: usize,
    pub end: usize, // exclusive
    pub fast: bool,
    pub events: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct Timeline {
    pub frames: Vec<TimelineFrame>,
    pub phases: Vec<PhaseSpan>,
    pub total_ticks: usize,
    pub fps: u32,
    pub loop_anim: bool,
}

impl Timeline {
    pub fn from_spec(spec: &VfxSpec) -> Result<Self, String> {
        if spec.phases.is_empty() {
            return Err("VFX spec requires at least one phase".into());
        }
        let fps = spec.fps.clamp(1, 120);
        let mut phases = Vec::with_capacity(spec.phases.len());
        let mut frames = Vec::new();
        let mut tick = 0usize;
        for p in &spec.phases {
            if p.ticks == 0 {
                return Err(format!("phase '{}' must have at least 1 tick", p.name));
            }
            let start = tick;
            let end = start + p.ticks;
            phases.push(PhaseSpan {
                name: p.name.clone(),
                start,
                end,
                fast: p.fast,
                events: p.events.clone(),
            });
            for local in 0..p.ticks {
                let dur_ms = frame_ms_at(fps, tick);
                let phase_u = if p.ticks <= 1 {
                    0.0
                } else {
                    local as f32 / (p.ticks - 1) as f32
                };
                frames.push(TimelineFrame {
                    index: tick,
                    tick,
                    duration_ms: dur_ms,
                    phase_name: p.name.clone(),
                    phase_u,
                    fast: p.fast,
                    events: if local == 0 {
                        p.events.clone()
                    } else {
                        Vec::new()
                    },
                });
                tick += 1;
            }
        }
        if tick > atelier_core::document::MAX_DOCUMENT_FRAMES {
            return Err(format!(
                "VFX total ticks ({tick}) exceed MAX_DOCUMENT_FRAMES"
            ));
        }
        Ok(Self {
            frames,
            phases,
            total_ticks: tick,
            fps,
            loop_anim: spec.loop_anim,
        })
    }

    /// Active normalized parameter `u` in `[0.0, 1.0]` for a layer spanning `during`.
    pub fn layer_u(&self, during: &[String], tick: usize) -> Option<(f32, usize, usize)> {
        if during.is_empty() {
            let denom = self.total_ticks.saturating_sub(1).max(1) as f32;
            return Some((tick as f32 / denom, 0, self.total_ticks));
        }
        let mut start = usize::MAX;
        let mut end = 0usize;
        let mut active = false;
        for p in &self.phases {
            if during.iter().any(|name| name == &p.name) {
                start = start.min(p.start);
                end = end.max(p.end);
                if tick >= p.start && tick < p.end {
                    active = true;
                }
            }
        }
        if !active || start >= end {
            return None;
        }
        let len = end - start;
        let u = if len <= 1 {
            0.0
        } else {
            (tick - start) as f32 / (len - 1) as f32
        };
        Some((u, start, end))
    }

    pub fn total_duration_ms(&self) -> u32 {
        self.frames.iter().map(|f| f.duration_ms).sum()
    }
}

/// Deterministic integer frame duration in ms so `fps` frames sum accurately.
pub fn frame_ms_at(fps: u32, tick: usize) -> u32 {
    let f = u64::from(fps.max(1));
    let t0 = ((tick as u64) * 1000) / f;
    let t1 = (((tick + 1) as u64) * 1000) / f;
    (t1 - t0).max(1) as u32
}

/// Validate spec structure and cross-references before rendering.
pub fn validate_spec(spec: &VfxSpec) -> Result<(), String> {
    if spec.name.trim().is_empty() {
        return Err("VFX spec name cannot be empty".into());
    }
    if spec.layers.is_empty() {
        return Err("VFX spec requires at least one layer".into());
    }
    let _ = Timeline::from_spec(spec)?;
    let phase_names: Vec<&str> = spec.phases.iter().map(|p| p.name.as_str()).collect();
    for (name, ramp) in &spec.ramps {
        ramp.resolve_rgb()
            .map_err(|e| format!("ramp '{name}': {e}"))?;
    }
    for layer in &spec.layers {
        if !spec.ramps.contains_key(&layer.ramp) {
            return Err(format!(
                "layer '{}' references unknown ramp '{}'",
                layer.id, layer.ramp
            ));
        }
        for p in &layer.during {
            if !phase_names.contains(&p.as_str()) {
                return Err(format!(
                    "layer '{}' references unknown phase '{}'",
                    layer.id, p
                ));
            }
        }
        match layer.kind {
            LayerKind::Shape if layer.shape.is_none() => {
                return Err(format!("shape layer '{}' requires 'shape'", layer.id));
            }
            LayerKind::Bolt if layer.bolt.is_none() => {
                return Err(format!("bolt layer '{}' requires 'bolt'", layer.id));
            }
            LayerKind::Trail if layer.trail.is_none() => {
                return Err(format!("trail layer '{}' requires 'trail'", layer.id));
            }
            _ => {}
        }
    }
    for id in &spec.order {
        if !spec.layers.iter().any(|l| &l.id == id) {
            return Err(format!("order references unknown layer '{id}'"));
        }
    }
    for id in &spec.outputs.emissive {
        if !spec.layers.iter().any(|l| &l.id == id) {
            return Err(format!("outputs.emissive references unknown layer '{id}'"));
        }
    }
    if let Some(CanvasSpec::Size([w, h])) = spec.canvas.explicit_size().map(CanvasSpec::Size)
        && (w == 0 || h == 0 || w > 512 || h > 512)
    {
        return Err(format!("canvas size {w}x{h} must be within 1..=512"));
    }
    Ok(())
}

/// Draw order indices resolved from `spec.order` (appending any omitted layers).
pub fn draw_order(spec: &VfxSpec) -> Vec<usize> {
    let mut order = Vec::with_capacity(spec.layers.len());
    for id in &spec.order {
        if let Some(idx) = spec.layers.iter().position(|l| &l.id == id)
            && !order.contains(&idx)
        {
            order.push(idx);
        }
    }
    for idx in 0..spec.layers.len() {
        if !order.contains(&idx) {
            order.push(idx);
        }
    }
    order
}
