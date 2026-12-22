//! Built-in curated skeletal rig presets.

use crate::spec::RigSpec;

pub const PRESET_NAMES: &[&str] = &["fire_knight", "storm_mage"];

pub fn list_presets() -> &'static [&'static str] {
    PRESET_NAMES
}

pub fn preset_spec(name: &str) -> Result<RigSpec, String> {
    let raw = match name.trim().to_ascii_lowercase().as_str() {
        "fire_knight" | "fire_knight_rig" => FIRE_KNIGHT_JSON,
        "storm_mage" | "storm_mage_rig" => STORM_MAGE_JSON,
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

const STORM_MAGE_JSON: &str = r##"{
  "name": "storm_mage",
  "width": 36,
  "height": 36,
  "ground_y": 34,
  "light_dir": [-1.0, -1.0],
  "palette": {
    "N": "#1d1a3b",
    "I": "#2e316e",
    "B": "#4858b0",
    "L": "#7894e0",
    "M": "#4c295c",
    "P": "#7a3f87",
    "G": "#c98c24",
    "Y": "#f2c94c",
    "S": "#5c3b28",
    "T": "#8f5e3b",
    "C": "#268bd2",
    "A": "#5ce1ff",
    "W": "#f2fcff"
  },
  "outline": {
    "color": "#120e24",
    "selout": true,
    "light_color": "#3a3166"
  },
  "parts": {
    "hat": {
      "pivot": [6.0, 5.0],
      "rows": [
        "....IIBB.....",
        "...IIBBLB....",
        "...IBBLLB....",
        "..GGYYYYGG...",
        ".IIBBBBLLII..",
        "NNIIBBBBLLINN"
      ]
    },
    "hat_tip": {
      "pivot": [4.0, 3.0],
      "rows": [
        "MII...",
        ".IBB..",
        "..IBB.",
        "...IB."
      ]
    },
    "head": {
      "pivot": [3.0, 5.0],
      "rows": [
        ".NNIIN.",
        "NNNNNNN",
        "NNANANN",
        "NNANANN",
        ".NNNNN.",
        "..NBN.."
      ]
    },
    "torso": {
      "pivot": [4.0, 8.0],
      "rows": [
        ".NIBYBIN.",
        ".IIBYBII.",
        "IIBBYBBII",
        "IIBGGBBII",
        "IBBGGYBB.",
        "IIBGGBBII",
        "IBBGYGBBI",
        "IIBBYBBII",
        "NIBGYGBIN"
      ]
    },
    "cloak": {
      "pivot": [4.0, 0.5],
      "rows": [
        "..MPPP..",
        ".MMPPPP.",
        ".MPPPMP.",
        "MMPPPMP.",
        "MMPPMM..",
        "MMMMPM..",
        "MMMMM..."
      ]
    },
    "arm_l": {
      "pivot": [1.5, 0.5],
      "rows": [
        "BLL",
        "IBB",
        "NIB",
        ".GY",
        ".IB"
      ]
    },
    "rune_orb": {
      "pivot": [2.0, 2.0],
      "rows": [
        "..C..",
        ".CAC.",
        "CAWAC",
        ".CAC.",
        "..C.."
      ]
    },
    "arm_r": {
      "pivot": [1.0, 0.5],
      "rows": [
        "LLB",
        "BBI",
        "BIN",
        "YG.",
        "BI."
      ]
    },
    "leg_l": {
      "pivot": [1.0, 0.5],
      "rows": [
        "NIB",
        "NII",
        "SSS",
        "NNN"
      ]
    },
    "leg_r": {
      "pivot": [1.0, 0.5],
      "rows": [
        "BIN",
        "IIN",
        "SSS",
        "NNN"
      ]
    },
    "staff": {
      "pivot": [2.0, 12.0],
      "rows": [
        "..W..",
        ".AWA.",
        "GACAG",
        ".YGY.",
        "..G..",
        "..T..",
        "..S..",
        "..T..",
        "..S..",
        "..T..",
        "..S..",
        "..G..",
        "..T..",
        "..S..",
        "..G.."
      ]
    }
  },
  "bones": [
    { "id": "root", "offset": [18.0, 33.0], "z": 0 },
    { "id": "hips", "parent": "root", "offset": [0.0, -5.0], "z": 0 },
    { "id": "leg_l", "parent": "hips", "offset": [-2.5, 1.0], "part": "leg_l", "z": -1 },
    { "id": "leg_r", "parent": "hips", "offset": [2.5, 1.0], "part": "leg_r", "z": 1 },
    { "id": "torso", "parent": "hips", "offset": [0.0, -1.0], "part": "torso", "z": 0 },
    {
      "id": "cloak",
      "parent": "torso",
      "offset": [-3.0, -6.5],
      "part": "cloak",
      "z": -3,
      "secondary": { "lag_frames": 1.0, "sway_amp_deg": 7.0, "damping": 0.25, "phase": 0.3 }
    },
    { "id": "head", "parent": "torso", "offset": [0.0, -8.5], "part": "head", "z": 2 },
    { "id": "hat", "parent": "head", "offset": [0.0, -3.0], "part": "hat", "z": 3 },
    {
      "id": "hat_tip",
      "parent": "hat",
      "offset": [-1.5, -4.5],
      "part": "hat_tip",
      "z": 2,
      "secondary": { "lag_frames": 1.0, "sway_amp_deg": 9.0, "damping": 0.20, "phase": 0.9 }
    },
    { "id": "arm_l", "parent": "torso", "offset": [-4.0, -6.0], "part": "arm_l", "z": -1 },
    { "id": "rune_orb", "parent": "arm_l", "offset": [-3.0, 0.5], "part": "rune_orb", "z": 5 },
    { "id": "arm_r", "parent": "torso", "offset": [4.0, -6.0], "part": "arm_r", "z": 3 },
    {
      "id": "staff",
      "parent": "arm_r",
      "offset": [1.0, 3.5],
      "part": "staff",
      "z": 4,
      "sockets": {
        "hand": [0.0, 0.0],
        "staff_tip": [0.0, -11.5]
      }
    }
  ],
  "animations": {
    "idle": {
      "fps": 8,
      "frames": 6,
      "loop": true,
      "boxes": { "body": [12, 8, 12, 26] },
      "keyframes": [
        { "bone": "torso", "frame": 0, "dy": 0.0, "angle": 0.0 },
        { "bone": "torso", "frame": 3, "dy": 0.7, "angle": 1.5, "ease": "inout" },
        { "bone": "head", "frame": 0, "dy": 0.0 },
        { "bone": "head", "frame": 3, "dy": 0.4, "ease": "inout" },
        { "bone": "arm_l", "frame": 0, "angle": 8.0 },
        { "bone": "arm_l", "frame": 3, "angle": -4.0, "ease": "inout" },
        { "bone": "rune_orb", "frame": 0, "dy": -1.5 },
        { "bone": "rune_orb", "frame": 3, "dy": 1.8, "ease": "inout" },
        { "bone": "arm_r", "frame": 0, "angle": -4.0 },
        { "bone": "arm_r", "frame": 3, "angle": 2.0, "ease": "inout" },
        { "bone": "staff", "frame": 0, "angle": 8.0 },
        { "bone": "staff", "frame": 3, "angle": 12.0, "ease": "inout" }
      ]
    },
    "walk": {
      "fps": 10,
      "frames": 6,
      "loop": true,
      "boxes": { "body": [12, 8, 12, 26] },
      "keyframes": [
        { "bone": "hips", "frame": 0, "dy": 0.0 },
        { "bone": "hips", "frame": 1.5, "dy": -0.9, "ease": "inout" },
        { "bone": "hips", "frame": 3, "dy": 0.2, "ease": "inout" },
        { "bone": "hips", "frame": 4.5, "dy": -0.9, "ease": "inout" },
        { "bone": "torso", "frame": 0, "angle": 4.0 },
        { "bone": "torso", "frame": 3, "angle": 7.0, "ease": "inout" },
        { "bone": "leg_l", "frame": 0, "angle": 22.0 },
        { "bone": "leg_l", "frame": 3, "angle": -22.0, "ease": "inout" },
        { "bone": "leg_r", "frame": 0, "angle": -22.0 },
        { "bone": "leg_r", "frame": 3, "angle": 22.0, "ease": "inout" },
        { "bone": "arm_l", "frame": 0, "angle": -14.0 },
        { "bone": "arm_l", "frame": 3, "angle": 16.0, "ease": "inout" },
        { "bone": "rune_orb", "frame": 0, "dy": -1.2 },
        { "bone": "rune_orb", "frame": 3, "dy": 1.5, "ease": "inout" },
        { "bone": "arm_r", "frame": 0, "angle": 8.0 },
        { "bone": "arm_r", "frame": 3, "angle": -12.0, "ease": "inout" },
        { "bone": "staff", "frame": 0, "angle": 10.0 },
        { "bone": "staff", "frame": 3, "angle": 18.0, "ease": "inout" }
      ]
    },
    "cast": {
      "fps": 10,
      "frame_ms": 100,
      "frames": 7,
      "loop": false,
      "boxes": { "body": [12, 8, 12, 26] },
      "events": {
        "0": ["charge"],
        "2": ["cast"],
        "5": ["recover"]
      },
      "overrides": [
        { "frame": 2, "x": 20, "y": 16, "rows": ["W..", ".W."] },
        { "frame": 3, "x": 20, "y": 16, "rows": ["W..", ".W."] }
      ],
      "keyframes": [
        { "bone": "torso", "frame": 0, "angle": -5.0, "dy": 0.0 },
        { "bone": "torso", "frame": 1, "angle": -8.0, "dy": -0.6, "ease": "in" },
        { "bone": "torso", "frame": 2, "angle": 10.0, "dx": 1.5, "dy": 0.4, "ease": "out" },
        { "bone": "torso", "frame": 3, "angle": 12.0, "dx": 1.5, "dy": 0.6, "ease": "out" },
        { "bone": "torso", "frame": 4, "angle": 10.0, "dx": 1.2, "dy": 0.4, "ease": "inout" },
        { "bone": "torso", "frame": 6, "angle": 0.0, "dx": 0.0, "dy": 0.0, "ease": "inout" },
        { "bone": "arm_l", "frame": 0, "angle": -28.0 },
        { "bone": "arm_l", "frame": 1, "angle": -48.0, "ease": "in" },
        { "bone": "arm_l", "frame": 2, "angle": 10.0, "ease": "out" },
        { "bone": "arm_l", "frame": 6, "angle": 6.0, "ease": "inout" },
        { "bone": "rune_orb", "frame": 0, "dy": -2.5, "sx": 1.15, "sy": 1.15 },
        { "bone": "rune_orb", "frame": 1, "dy": -4.0, "sx": 1.25, "sy": 1.25, "ease": "in" },
        { "bone": "rune_orb", "frame": 2, "dy": -1.0, "sx": 1.30, "sy": 1.30, "ease": "out" },
        { "bone": "rune_orb", "frame": 6, "dy": 0.0, "sx": 1.0, "sy": 1.0, "ease": "inout" },
        { "bone": "arm_r", "frame": 0, "angle": -16.0, "dx": 1.0 },
        { "bone": "arm_r", "frame": 1, "angle": -24.0, "dx": 1.5, "ease": "in" },
        { "bone": "arm_r", "frame": 2, "angle": 18.0, "dx": 0.5, "ease": "out" },
        { "bone": "arm_r", "frame": 3, "angle": 24.0, "dx": 0.5, "ease": "out" },
        { "bone": "arm_r", "frame": 4, "angle": 22.0, "dx": 0.4, "ease": "inout" },
        { "bone": "arm_r", "frame": 5, "angle": 12.0, "dx": 0.2, "ease": "inout" },
        { "bone": "arm_r", "frame": 6, "angle": -4.0, "dx": 0.0, "ease": "inout" },
        { "bone": "staff", "frame": 0, "angle": 14.0 },
        { "bone": "staff", "frame": 1, "angle": 6.0, "ease": "in" },
        { "bone": "staff", "frame": 2, "angle": 42.0, "ease": "out" },
        { "bone": "staff", "frame": 3, "angle": 48.0, "ease": "out" },
        { "bone": "staff", "frame": 4, "angle": 44.0, "ease": "inout" },
        { "bone": "staff", "frame": 5, "angle": 30.0, "ease": "inout" },
        { "bone": "staff", "frame": 6, "angle": 8.0, "ease": "inout" },
        { "bone": "leg_l", "frame": 0, "angle": 8.0 },
        { "bone": "leg_l", "frame": 2, "angle": -14.0, "ease": "out" },
        { "bone": "leg_l", "frame": 6, "angle": 0.0, "ease": "inout" },
        { "bone": "leg_r", "frame": 0, "angle": -8.0 },
        { "bone": "leg_r", "frame": 2, "angle": 14.0, "ease": "out" },
        { "bone": "leg_r", "frame": 6, "angle": 0.0, "ease": "inout" }
      ]
    }
  }
}"##;
