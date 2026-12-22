//! Built-in curated skeletal rig presets.

use crate::spec::RigSpec;

pub const PRESET_NAMES: &[&str] = &["fire_knight"];

pub fn list_presets() -> &'static [&'static str] {
    PRESET_NAMES
}

pub fn preset_spec(name: &str) -> Result<RigSpec, String> {
    let raw = match name.trim().to_ascii_lowercase().as_str() {
        "fire_knight" | "fire_knight_rig" => FIRE_KNIGHT_JSON,
        other => {
            return Err(format!(
                "unknown rig preset '{other}'; available: {}",
                PRESET_NAMES.join(", ")
            ));
        }
    };
    serde_json::from_str(raw).map_err(|e| format!("built-in rig preset '{name}' parse error: {e}"))
}

const FIRE_KNIGHT_JSON: &str = r##"{
  "name": "fire_knight",
  "width": 32,
  "height": 32,
  "ground_y": 30,
  "light_dir": [-1.0, -1.0],
  "palette": {
    "K": "#222436",
    "D": "#3a405a",
    "S": "#6f7d9c",
    "H": "#b4c3db",
    "R": "#6b1b2b",
    "C": "#a62a34",
    "E": "#d94e2a",
    "G": "#d49b35",
    "F": "#f79220",
    "Y": "#ffea70",
    "W": "#fffbe8"
  },
  "outline": {
    "color": "#140e1c",
    "selout": true,
    "light_color": "#3d3352"
  },
  "parts": {
    "helmet": {
      "pivot": [3.0, 5.0],
      "rows": [
        ".DSHHS.",
        "DSSHHSD",
        "DSKYYSD",
        "DKWYYKD",
        "DDDSSDD",
        ".DDDDD.",
        "..KKK.."
      ]
    },
    "plume": {
      "pivot": [4.0, 2.0],
      "rows": [
        "..EEC..",
        ".EFYE..",
        "CEER..."
      ]
    },
    "torso": {
      "pivot": [3.5, 5.5],
      "rows": [
        ".DSHHSD.",
        "DDSGGSDD",
        "DDSGGSDD",
        ".DDSSDD.",
        ".DRGGRD.",
        ".DKGGKD.",
        ".DDRRDD."
      ]
    },
    "cape": {
      "pivot": [4.0, 0.5],
      "rows": [
        "..RCCR.",
        ".RRCCCR",
        ".RRCCER",
        "RRCCCR.",
        "RRCRR..",
        "RRRR..."
      ]
    },
    "arm_l": {
      "pivot": [1.0, 0.5],
      "rows": [
        "SHD",
        "DSD",
        "KDK",
        ".GD",
        ".SD",
        ".KD"
      ]
    },
    "arm_r": {
      "pivot": [1.0, 0.5],
      "rows": [
        "SHD",
        "DSD",
        "KDK",
        ".DG",
        ".DS",
        ".DK"
      ]
    },
    "leg_l": {
      "pivot": [1.0, 0.5],
      "rows": [
        "DSD",
        "DKD",
        "DSD",
        "KKD",
        "KKK"
      ]
    },
    "leg_r": {
      "pivot": [1.0, 0.5],
      "rows": [
        "DSD",
        "DKD",
        "DSD",
        "DKK",
        "KKK"
      ]
    },
    "sword": {
      "pivot": [2.0, 11.0],
      "rows": [
        "..W..",
        ".FYF.",
        ".FYF.",
        ".CYF.",
        ".CYF.",
        ".CWF.",
        ".CWF.",
        ".FYF.",
        ".EHE.",
        "GGGGG",
        "..G..",
        "..K..",
        "..G.."
      ]
    }
  },
  "bones": [
    { "id": "root",  "offset": [16.0, 29.0], "z": 0 },
    { "id": "hips",  "parent": "root",  "offset": [0.0, -5.0], "z": 0 },
    { "id": "leg_l", "parent": "hips",  "offset": [-2.0, 0.5], "part": "leg_l", "z": -1 },
    { "id": "leg_r", "parent": "hips",  "offset": [2.0, 0.5],  "part": "leg_r", "z": 1 },
    { "id": "torso", "parent": "hips",  "offset": [0.0, -1.0], "part": "torso", "z": 0 },
    {
      "id": "cape",
      "parent": "torso",
      "offset": [-2.0, -4.5],
      "part": "cape",
      "z": -3,
      "secondary": { "lag_frames": 1.0, "sway_amp_deg": 7.0, "damping": 0.25, "phase": 0.2 }
    },
    { "id": "head",  "parent": "torso", "offset": [0.0, -6.5], "part": "helmet", "z": 2 },
    {
      "id": "plume",
      "parent": "head",
      "offset": [-1.0, -5.0],
      "part": "plume",
      "z": -1,
      "secondary": { "lag_frames": 1.0, "sway_amp_deg": 9.0, "damping": 0.20, "phase": 0.8 }
    },
    { "id": "arm_l", "parent": "torso", "offset": [-4.0, -4.5], "part": "arm_l", "z": -2 },
    { "id": "arm_r", "parent": "torso", "offset": [3.5, -4.5],  "part": "arm_r", "z": 3 },
    {
      "id": "sword",
      "parent": "arm_r",
      "offset": [0.5, 4.0],
      "part": "sword",
      "z": 4,
      "sockets": {
        "hand": [0.0, 0.0],
        "blade_tip": [0.0, -10.5]
      }
    }
  ],
  "animations": {
    "idle": {
      "fps": 6,
      "frames": 4,
      "loop": true,
      "boxes": { "body": [11, 8, 10, 22] },
      "keyframes": [
        { "bone": "torso", "frame": 0, "dy": 0.0, "angle": 0.0 },
        { "bone": "torso", "frame": 2, "dy": 0.8, "angle": 1.5, "ease": "inout" },
        { "bone": "head",  "frame": 0, "dy": 0.0 },
        { "bone": "head",  "frame": 2, "dy": 0.4, "ease": "inout" },
        { "bone": "arm_r", "frame": 0, "angle": -8.0 },
        { "bone": "arm_r", "frame": 2, "angle": -2.0, "ease": "inout" },
        { "bone": "sword", "frame": 0, "angle": 16.0 },
        { "bone": "sword", "frame": 2, "angle": 20.0, "ease": "inout" },
        { "bone": "arm_l", "frame": 0, "angle": 6.0 },
        { "bone": "arm_l", "frame": 2, "angle": 12.0, "ease": "inout" }
      ]
    },
    "walk": {
      "fps": 10,
      "frames": 6,
      "loop": true,
      "boxes": { "body": [11, 8, 10, 22] },
      "keyframes": [
        { "bone": "hips",  "frame": 0, "dy": 0.0 },
        { "bone": "hips",  "frame": 1.5, "dy": -0.8, "ease": "inout" },
        { "bone": "hips",  "frame": 3, "dy": 0.2, "ease": "inout" },
        { "bone": "hips",  "frame": 4.5, "dy": -0.8, "ease": "inout" },
        { "bone": "torso", "frame": 0, "angle": 5.0 },
        { "bone": "torso", "frame": 3, "angle": 8.0, "ease": "inout" },
        { "bone": "leg_l", "frame": 0, "angle": 22.0 },
        { "bone": "leg_l", "frame": 3, "angle": -22.0, "ease": "inout" },
        { "bone": "leg_r", "frame": 0, "angle": -22.0 },
        { "bone": "leg_r", "frame": 3, "angle": 22.0, "ease": "inout" },
        { "bone": "arm_l", "frame": 0, "angle": -18.0 },
        { "bone": "arm_l", "frame": 3, "angle": 18.0, "ease": "inout" },
        { "bone": "arm_r", "frame": 0, "angle": 14.0 },
        { "bone": "arm_r", "frame": 3, "angle": -18.0, "ease": "inout" },
        { "bone": "sword", "frame": 0, "angle": 14.0 },
        { "bone": "sword", "frame": 3, "angle": 24.0, "ease": "inout" }
      ]
    },
    "attack": {
      "fps": 12,
      "frame_ms": 120,
      "frames": 6,
      "loop": false,
      "boxes": { "body": [11, 8, 10, 22] },
      "events": {
        "0": ["windup"],
        "2": ["hit"],
        "4": ["recover"]
      },
      "keyframes": [
        { "bone": "torso", "frame": 0, "angle": -10.0, "dy": 0.0 },
        { "bone": "torso", "frame": 1, "angle": -14.0, "dy": 0.5, "ease": "in" },
        { "bone": "torso", "frame": 2, "angle": 14.0, "dx": 2.0, "dy": 0.5, "ease": "out" },
        { "bone": "torso", "frame": 3, "angle": 16.0, "dx": 2.0, "dy": 1.0, "ease": "out" },
        { "bone": "torso", "frame": 5, "angle": 0.0, "dx": 0.0, "dy": 0.0, "ease": "inout" },
        { "bone": "arm_r", "frame": 0, "angle": -55.0 },
        { "bone": "arm_r", "frame": 1, "angle": -95.0, "ease": "in" },
        { "bone": "arm_r", "frame": 2, "angle": 35.0, "ease": "out" },
        { "bone": "arm_r", "frame": 3, "angle": 55.0, "ease": "out" },
        { "bone": "arm_r", "frame": 5, "angle": -6.0, "ease": "inout" },
        { "bone": "sword", "frame": 0, "angle": -25.0 },
        { "bone": "sword", "frame": 1, "angle": -35.0, "ease": "in" },
        { "bone": "sword", "frame": 2, "angle": 50.0, "ease": "out" },
        { "bone": "sword", "frame": 3, "angle": 65.0, "ease": "out" },
        { "bone": "sword", "frame": 5, "angle": 16.0, "ease": "inout" },
        { "bone": "arm_l", "frame": 0, "angle": 15.0 },
        { "bone": "arm_l", "frame": 2, "angle": -25.0, "ease": "out" },
        { "bone": "arm_l", "frame": 5, "angle": 6.0, "ease": "inout" },
        { "bone": "leg_l", "frame": 0, "angle": 10.0 },
        { "bone": "leg_l", "frame": 2, "angle": -18.0, "ease": "out" },
        { "bone": "leg_l", "frame": 5, "angle": 0.0, "ease": "inout" },
        { "bone": "leg_r", "frame": 0, "angle": -10.0 },
        { "bone": "leg_r", "frame": 2, "angle": 18.0, "ease": "out" },
        { "bone": "leg_r", "frame": 5, "angle": 0.0, "ease": "inout" }
      ]
    }
  }
}"##;
