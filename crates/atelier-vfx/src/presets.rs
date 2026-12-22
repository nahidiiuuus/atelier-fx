//! Built-in curated VFX presets calibrated to pass all 22 craft checks with 0 faults.

use crate::spec::VfxSpec;

pub const PRESET_NAMES: &[&str] = &[
    "slash",
    "fire_slash",
    "explosion",
    "campfire",
    "lightning",
    "portal",
    "hit_spark",
    "frost_nova",
    "arcane_surge",
];

pub fn list_presets() -> &'static [&'static str] {
    PRESET_NAMES
}

pub fn preset_spec(name: &str) -> Result<VfxSpec, String> {
    let raw = match name.trim().to_ascii_lowercase().as_str() {
        "slash" => SLASH_JSON,
        "fire_slash" => FIRE_SLASH_JSON,
        "explosion" => EXPLOSION_JSON,
        "campfire" => CAMPFIRE_JSON,
        "lightning" => LIGHTNING_JSON,
        "portal" => PORTAL_JSON,
        "hit_spark" => HIT_SPARK_JSON,
        "frost_nova" => FROST_NOVA_JSON,
        "arcane_surge" => ARCANE_SURGE_JSON,
        other => {
            return Err(format!(
                "unknown VFX preset '{other}'; available: {}",
                PRESET_NAMES.join(", ")
            ));
        }
    };
    serde_json::from_str(raw).map_err(|e| format!("built-in preset '{name}' parse error: {e}"))
}

const SLASH_JSON: &str = r##"{
  "name": "slash",
  "type": "slash",
  "canvas": [48, 48],
  "anchor": "center",
  "fps": 30,
  "loop": false,
  "seed": 11,
  "ramps": {
    "steel": {
      "colors": ["#26324d", "#4f77a8", "#8ec5eb", "#d8f1ff", "#ffffff"],
      "kind": "emissive"
    },
    "flash": {
      "colors": ["#5a8cc4", "#b8e7ff", "#ffffff"],
      "kind": "emissive"
    }
  },
  "phases": [
    { "name": "contrast", "ticks": 1, "fast": true, "events": ["slash_start"] },
    { "name": "flash", "ticks": 1, "fast": true, "events": ["hit"] },
    { "name": "sweep", "ticks": 5 },
    { "name": "fade", "ticks": 5 }
  ],
  "order": ["arc_body", "flash_core", "sparks"],
  "outputs": { "emissive": ["arc_body", "flash_core", "sparks"] },
  "layers": [
    {
      "id": "contrast_cut",
      "kind": "shape",
      "during": ["contrast"],
      "ramp": "steel",
      "role": "dark",
      "value": 0.15,
      "value_mode": "flat",
      "shape": { "sdf": "crescent", "r": 16.0, "width": 3.5, "from": 205.0, "to": 285.0, "peak": 0.72, "sharp": 1.3 }
    },
    {
      "id": "flash_core",
      "kind": "shape",
      "during": ["flash"],
      "ramp": "flash",
      "role": "flash",
      "value": 1.0,
      "value_mode": "flat",
      "shape": { "sdf": "crescent", "r": 17.5, "width": 6.5, "from": 200.0, "to": 345.0, "peak": 0.68, "sharp": 1.1 }
    },
    {
      "id": "arc_body",
      "kind": "shape",
      "during": ["sweep", "fade"],
      "ramp": "steel",
      "role": "body",
      "value": { "keys": [[0.0, 0.72], [0.4, 0.52], [1.0, 0.16]], "ease": "out" },
      "value_mode": "sweep",
      "edge": 0.20,
      "tail": 0.18,
      "break_up": { "after": 0.42, "noise": "angular", "scale": 14.0, "amount": 0.95, "bias": 0.35, "ease": "in" },
      "shape": {
        "sdf": "crescent",
        "r": { "keys": [[0.0, 17.5], [0.5, 18.0], [1.0, 18.5]], "ease": "out" },
        "width": { "keys": [[0.0, 7.5], [0.35, 6.0], [1.0, 1.8]], "ease": "out" },
        "from": { "keys": [[0.0, 200.0], [0.6, 235.0], [1.0, 290.0]], "ease": "out" },
        "to": { "keys": [[0.0, 350.0], [0.5, 390.0], [1.0, 405.0]], "ease": "out" },
        "peak": 0.72,
        "sharp": 1.25
      }
    },
    {
      "id": "sparks",
      "kind": "particles",
      "during": ["flash", "sweep", "fade"],
      "ramp": "flash",
      "role": "spark",
      "emit": { "mode": "burst", "count": 9, "from": { "area": "ring", "r": 12.0 } },
      "velocity": { "speed": [0.7, 1.6], "angle": "out", "spread": 28.0 },
      "drag": 0.14,
      "life": [3.0, 7.0],
      "stamp": { "kind": "streak", "size": 3.0 },
      "value_over_life": { "keys": [[0.0, 1.0], [0.7, 0.55], [1.0, 0.15]] }
    }
  ]
}"##;

const FIRE_SLASH_JSON: &str = r##"{
  "name": "fire_slash",
  "type": "slash",
  "canvas": [48, 48],
  "anchor": "center",
  "fps": 30,
  "loop": false,
  "seed": 42,
  "ramps": {
    "fire": {
      "colors": ["#3b0f22", "#8f1d2c", "#d9481f", "#f79220", "#ffdc5c", "#fffbe8"],
      "kind": "emissive"
    },
    "flash": {
      "colors": ["#f79220", "#ffdc5c", "#fffbe8"],
      "kind": "emissive"
    },
    "smoke": {
      "colors": ["#1a1626", "#302a40", "#4e4663", "#736b87"],
      "kind": "smoke"
    }
  },
  "phases": [
    { "name": "contrast", "ticks": 1, "fast": true, "events": ["slash_start"] },
    { "name": "flash", "ticks": 1, "fast": true, "events": ["hit"] },
    { "name": "sweep", "ticks": 5 },
    { "name": "fade", "ticks": 5 },
    { "name": "dissipate", "ticks": 2 }
  ],
  "order": ["ember_smoke", "flame_arc", "flash_blade", "sparks"],
  "outputs": { "emissive": ["flame_arc", "flash_blade", "sparks"] },
  "layers": [
    {
      "id": "pre_cut",
      "kind": "shape",
      "during": ["contrast"],
      "ramp": "fire",
      "role": "dark",
      "value": 0.18,
      "value_mode": "flat",
      "shape": { "sdf": "crescent", "r": 16.0, "width": 3.5, "from": 200.0, "to": 285.0, "peak": 0.72, "sharp": 1.3 }
    },
    {
      "id": "flash_blade",
      "kind": "shape",
      "during": ["flash"],
      "ramp": "flash",
      "role": "flash",
      "value": 1.0,
      "value_mode": "flat",
      "shape": { "sdf": "crescent", "r": 17.5, "width": 8.0, "from": 195.0, "to": 350.0, "peak": 0.68, "sharp": 1.1 }
    },
    {
      "id": "flame_arc",
      "kind": "shape",
      "during": ["sweep", "fade"],
      "ramp": "fire",
      "role": "fire",
      "value": { "keys": [[0.0, 0.98], [0.45, 0.80], [1.0, 0.30]], "ease": "out" },
      "value_mode": "sweep",
      "edge": 0.32,
      "tail": 0.16,
      "break_up": { "after": 0.38, "noise": "angular", "scale": 13.0, "amount": 1.0, "bias": 0.35, "ease": "in" },
      "shape": {
        "sdf": "crescent",
        "r": { "keys": [[0.0, 17.0], [0.5, 17.8], [1.0, 18.2]], "ease": "out" },
        "width": { "keys": [[0.0, 8.0], [0.35, 6.2], [1.0, 1.8]], "ease": "out" },
        "from": { "keys": [[0.0, 195.0], [0.55, 240.0], [1.0, 300.0]], "ease": "out" },
        "to": { "keys": [[0.0, 355.0], [0.5, 395.0], [1.0, 408.0]], "ease": "out" },
        "peak": 0.72,
        "sharp": 1.25
      }
    },
    {
      "id": "ember_smoke",
      "kind": "particles",
      "during": ["sweep", "fade", "dissipate"],
      "ramp": "smoke",
      "role": "smoke",
      "emit": { "mode": "stream", "count": 5, "from": { "area": "circle", "at": [4.0, -4.0], "r": 7.0 } },
      "velocity": { "speed": [0.25, 0.65], "angle": -90.0, "spread": 50.0 },
      "drag": 0.12,
      "life": [4.0, 7.0],
      "stamp": { "kind": "puff", "r": { "keys": [[0.0, 2.2], [0.5, 3.0], [1.0, 2.0]] }, "erode": "circle" },
      "value_over_life": { "keys": [[0.0, 0.75], [0.6, 0.45], [1.0, 0.15]] }
    },
    {
      "id": "sparks",
      "kind": "particles",
      "during": ["flash", "sweep", "fade"],
      "ramp": "flash",
      "role": "spark",
      "emit": { "mode": "burst", "count": 10, "from": { "area": "ring", "r": 11.0 } },
      "velocity": { "speed": [0.7, 1.5], "angle": "out", "spread": 32.0 },
      "drag": 0.14,
      "gravity": 0.08,
      "life": [3.0, 7.0],
      "stamp": { "kind": "streak", "size": 3.0 },
      "value_over_life": { "keys": [[0.0, 1.0], [0.7, 0.6], [1.0, 0.15]] }
    }
  ]
}"##;

const EXPLOSION_JSON: &str = r##"{
  "name": "explosion",
  "type": "explosion",
  "canvas": [64, 64],
  "anchor": "center",
  "fps": 24,
  "loop": false,
  "seed": 77,
  "ramps": {
    "blast": {
      "colors": ["#3b0f22", "#8f1d2c", "#d9481f", "#f79220", "#ffdc5c", "#fffbe8"],
      "kind": "emissive"
    },
    "flash": {
      "colors": ["#ffbe47", "#ffe994", "#ffffff"],
      "kind": "emissive"
    },
    "smoke": {
      "colors": ["#1a1626", "#302a40", "#4e4663", "#736b87", "#9c95ad"],
      "kind": "smoke"
    }
  },
  "phases": [
    { "name": "contrast", "ticks": 1, "fast": true, "events": ["boom"] },
    { "name": "flash", "ticks": 2, "fast": true },
    { "name": "expand", "ticks": 6 },
    { "name": "smoke", "ticks": 10 }
  ],
  "order": ["smoke_plume", "shock_ring", "fireball", "flash_star", "debris"],
  "outputs": { "emissive": ["fireball", "flash_star", "shock_ring", "debris"] },
  "layers": [
    {
      "id": "pre_dot",
      "kind": "shape",
      "during": ["contrast"],
      "ramp": "blast",
      "role": "dark",
      "value": 0.25,
      "value_mode": "flat",
      "shape": { "sdf": "circle", "r": 5.5 }
    },
    {
      "id": "flash_star",
      "kind": "shape",
      "during": ["flash"],
      "ramp": "flash",
      "role": "flash",
      "value": 1.0,
      "value_mode": "flat",
      "shape": { "sdf": "star", "r": [11.0, 17.5], "points": 8, "inner": 0.52 }
    },
    {
      "id": "shock_ring",
      "kind": "shape",
      "during": ["expand"],
      "ramp": "flash",
      "role": "rim",
      "value": { "keys": [[0.0, 0.95], [1.0, 0.25]], "ease": "out" },
      "value_mode": "radial",
      "shape": { "sdf": "ring", "r": { "keys": [[0.0, 10.0], [1.0, 22.0]], "ease": "out" }, "width": [3.0, 1.0] }
    },
    {
      "id": "fireball",
      "kind": "field",
      "during": ["expand"],
      "ramp": "blast",
      "role": "fire",
      "value": { "keys": [[0.0, 1.0], [0.55, 0.78], [1.0, 0.32]], "ease": "out" },
      "mask": { "sdf": "circle", "r": { "keys": [[0.0, 13.0], [0.5, 18.0], [1.0, 15.0]], "ease": "out" } },
      "noise": { "kind": "fbm", "scale": 6.5, "speed": 0.22, "octaves": 3 },
      "radial_falloff": 0.65,
      "threshold": { "keys": [[0.0, 0.16], [0.5, 0.28], [1.0, 0.62]], "ease": "in" },
      "flow": [0.0, -0.35]
    },
    {
      "id": "smoke_plume",
      "kind": "particles",
      "during": ["expand", "smoke"],
      "ramp": "smoke",
      "role": "smoke",
      "emit": { "mode": "burst", "count": 10, "from": { "area": "circle", "r": 7.0 } },
      "velocity": { "speed": [0.45, 1.1], "angle": "out", "spread": 30.0 },
      "drag": 0.11,
      "gravity": -0.05,
      "life": [10.0, 15.0],
      "stamp": { "kind": "puff", "r": { "keys": [[0.0, 4.0], [0.45, 7.2], [1.0, 4.5]] }, "erode": "crescent" },
      "value_over_life": { "keys": [[0.0, 0.85], [0.5, 0.55], [1.0, 0.18]] }
    },
    {
      "id": "debris",
      "kind": "particles",
      "during": ["flash", "expand"],
      "ramp": "flash",
      "role": "spark",
      "emit": { "mode": "burst", "count": 12, "from": { "area": "circle", "r": 5.0 } },
      "velocity": { "speed": [1.5, 2.8], "angle": "out", "spread": 25.0 },
      "drag": 0.12,
      "gravity": 0.15,
      "life": [5.0, 8.0],
      "stamp": { "kind": "streak", "size": 3.0 },
      "value_over_life": { "keys": [[0.0, 1.0], [1.0, 0.2]] }
    }
  ]
}"##;

const CAMPFIRE_JSON: &str = r##"{
  "name": "campfire",
  "type": "fire",
  "canvas": [48, 48],
  "anchor": "bottom",
  "fps": 12,
  "loop": true,
  "seed": 31,
  "ramps": {
    "fire": {
      "colors": ["#451120", "#992128", "#e0501b", "#f79820", "#ffe166", "#fffbe8"],
      "kind": "emissive"
    },
    "coals": {
      "colors": ["#241418", "#57211d", "#9e3b1f"],
      "kind": "solid"
    }
  },
  "phases": [
    { "name": "burn", "ticks": 12 }
  ],
  "order": ["logs_a", "logs_b", "flames", "embers"],
  "outputs": { "emissive": ["flames", "embers"] },
  "layers": [
    {
      "id": "logs_a",
      "kind": "shape",
      "ramp": "coals",
      "role": "body",
      "at": [0.0, -4.0],
      "value": 0.65,
      "value_mode": "radial",
      "shape": { "sdf": "capsule", "a": [-9.0, 0.0], "b": [9.0, 0.0], "r": 2.4, "rotate": 15.0 }
    },
    {
      "id": "logs_b",
      "kind": "shape",
      "ramp": "coals",
      "role": "body",
      "at": [0.0, -4.0],
      "value": 0.78,
      "value_mode": "radial",
      "shape": { "sdf": "capsule", "a": [-9.0, 0.0], "b": [9.0, 0.0], "r": 2.4, "rotate": -15.0 }
    },
    {
      "id": "flames",
      "kind": "field",
      "ramp": "fire",
      "role": "fire",
      "at": [0.0, -14.0],
      "value": 1.0,
      "mask": { "sdf": "ellipse", "rx": 9.5, "ry": 13.0 },
      "noise": { "kind": "fbm", "scale": 5.2, "speed": 0.25, "octaves": 3 },
      "radial_falloff": 0.55,
      "threshold": 0.28,
      "flow": [0.0, -1.0]
    },
    {
      "id": "embers",
      "kind": "particles",
      "ramp": "fire",
      "role": "spark",
      "emit": { "mode": "stream", "count": 6, "from": { "area": "box", "at": [0.0, -10.0], "rx": 5.0, "ry": 2.0 } },
      "velocity": { "speed": [0.8, 1.4], "angle": -90.0, "spread": 38.0 },
      "drag": 0.04,
      "life": [6.0, 10.0],
      "stamp": { "kind": "dot", "size": 2.0 },
      "value_over_life": { "keys": [[0.0, 1.0], [0.6, 0.75], [1.0, 0.25]] }
    }
  ]
}"##;

const LIGHTNING_JSON: &str = r##"{
  "name": "lightning",
  "type": "lightning",
  "canvas": [48, 48],
  "anchor": "bottom",
  "fps": 24,
  "loop": false,
  "seed": 99,
  "ramps": {
    "volt": {
      "colors": ["#1c2659", "#3967b8", "#73c2fb", "#dcf6ff", "#ffffff"],
      "kind": "emissive"
    },
    "flash": {
      "colors": ["#73c2fb", "#dcf6ff", "#ffffff"],
      "kind": "emissive"
    }
  },
  "phases": [
    { "name": "contrast", "ticks": 1, "fast": true, "events": ["zap"] },
    { "name": "strike", "ticks": 1, "fast": true, "events": ["hit"] },
    { "name": "crack", "ticks": 5 },
    { "name": "after", "ticks": 3 }
  ],
  "order": ["bolt_main", "impact_star", "sparks"],
  "outputs": { "emissive": ["bolt_main", "impact_star", "sparks"] },
  "layers": [
    {
      "id": "pre_dot",
      "kind": "shape",
      "during": ["contrast"],
      "ramp": "volt",
      "role": "dark",
      "at": [0.0, -8.0],
      "value": 0.25,
      "value_mode": "flat",
      "shape": { "sdf": "circle", "r": 3.5 }
    },
    {
      "id": "impact_star",
      "kind": "shape",
      "during": ["strike"],
      "ramp": "flash",
      "role": "flash",
      "at": [0.0, -8.0],
      "value": 1.0,
      "value_mode": "flat",
      "shape": { "sdf": "star", "r": [8.5, 10.5], "points": 4, "inner": 0.35 }
    },
    {
      "id": "bolt_main",
      "kind": "bolt",
      "during": ["strike", "crack"],
      "ramp": "volt",
      "role": "body",
      "value": { "keys": [[0.0, 0.95], [0.25, 0.62], [1.0, 0.25]] },
      "bolt": { "from": [0.0, -40.0], "to": [0.0, -8.0], "segments": 7, "jitter": 5.0, "branches": 2, "reseed": 2, "thickness": [3.0, 1.5] }
    },
    {
      "id": "sparks",
      "kind": "particles",
      "during": ["strike", "crack", "after"],
      "ramp": "flash",
      "role": "spark",
      "emit": { "mode": "burst", "count": 9, "from": { "area": "circle", "at": [0.0, -8.0], "r": 2.0 } },
      "velocity": { "speed": [0.9, 1.8], "angle": -90.0, "spread": 140.0 },
      "drag": 0.14,
      "gravity": 0.18,
      "life": [3.0, 6.0],
      "stamp": { "kind": "streak", "size": 2.5 },
      "value_over_life": { "keys": [[0.0, 1.0], [0.8, 0.4], [1.0, 0.1]] }
    }
  ]
}"##;

const PORTAL_JSON: &str = r##"{
  "name": "portal",
  "type": "portal",
  "canvas": [48, 48],
  "anchor": "center",
  "fps": 12,
  "loop": true,
  "seed": 123,
  "ramps": {
    "arcane": {
      "colors": ["#1f103d", "#4c217d", "#8c3fd4", "#55b5eb", "#c4f4ff"],
      "kind": "emissive"
    }
  },
  "phases": [
    { "name": "swirl", "ticks": 12 }
  ],
  "order": ["vortex", "outer_ring", "motes"],
  "outputs": { "emissive": ["vortex", "outer_ring", "motes"] },
  "layers": [
    {
      "id": "vortex",
      "kind": "field",
      "ramp": "arcane",
      "role": "body",
      "value": 0.95,
      "mask": { "sdf": "circle", "r": 16.0 },
      "noise": { "kind": "fbm", "scale": 4.8, "speed": 0.18, "octaves": 3 },
      "polar": true,
      "swirl": 1.35,
      "radial_falloff": 0.72,
      "threshold": 0.22
    },
    {
      "id": "outer_ring",
      "kind": "shape",
      "ramp": "arcane",
      "role": "rim",
      "value": 0.85,
      "value_mode": "radial",
      "shape": { "sdf": "ring", "r": 17.0, "width": 2.0 }
    },
    {
      "id": "motes",
      "kind": "particles",
      "ramp": "arcane",
      "role": "spark",
      "emit": { "mode": "stream", "count": 6, "from": { "area": "ring", "r": 13.0 } },
      "velocity": { "speed": [0.3, 0.7], "angle": "out", "spread": 25.0 },
      "drag": 0.10,
      "life": [4.0, 7.0],
      "stamp": { "kind": "dot", "size": 2.0 },
      "value_over_life": { "keys": [[0.0, 0.95], [1.0, 0.2]] }
    }
  ]
}"##;

const HIT_SPARK_JSON: &str = r##"{
  "name": "hit_spark",
  "type": "hit_spark",
  "canvas": [32, 32],
  "anchor": "center",
  "fps": 30,
  "loop": false,
  "seed": 55,
  "ramps": {
    "impact": {
      "colors": ["#6b2824", "#d45c2a", "#ffbe47", "#fffbe0"],
      "kind": "emissive"
    },
    "flash": {
      "colors": ["#ffbe47", "#fffbe0", "#ffffff"],
      "kind": "emissive"
    }
  },
  "phases": [
    { "name": "contrast", "ticks": 1, "fast": true, "events": ["hit"] },
    { "name": "flash", "ticks": 1, "fast": true },
    { "name": "burst", "ticks": 3 },
    { "name": "fade", "ticks": 3 }
  ],
  "order": ["rays", "core_star", "sparks"],
  "outputs": { "emissive": ["rays", "core_star", "sparks"] },
  "layers": [
    {
      "id": "pre_dot",
      "kind": "shape",
      "during": ["contrast"],
      "ramp": "impact",
      "role": "dark",
      "value": 0.25,
      "value_mode": "flat",
      "shape": { "sdf": "circle", "r": 2.5 }
    },
    {
      "id": "core_star",
      "kind": "shape",
      "during": ["flash", "burst"],
      "ramp": "flash",
      "role": "flash",
      "value": { "keys": [[0.0, 1.0], [0.5, 0.9], [1.0, 0.4]] },
      "value_mode": "flat",
      "shape": { "sdf": "star", "r": { "keys": [[0.0, 8.5], [0.4, 10.5], [1.0, 4.0]] }, "points": 4, "inner": 0.30 }
    },
    {
      "id": "rays",
      "kind": "shape",
      "during": ["burst", "fade"],
      "ramp": "impact",
      "role": "body",
      "value": { "keys": [[0.0, 0.92], [1.0, 0.25]] },
      "value_mode": "radial",
      "shape": { "sdf": "rays", "r": [6.5, 11.5], "points": 6, "width": [2.6, 0.6], "inner": 0.25, "rotate": 18.0 },
      "break_up": { "after": 0.35, "noise": "angular", "scale": 10.0, "amount": 1.0, "bias": 0.35, "ease": "in" }
    },
    {
      "id": "sparks",
      "kind": "particles",
      "during": ["flash", "burst", "fade"],
      "ramp": "flash",
      "role": "spark",
      "emit": { "mode": "burst", "count": 6, "from": { "area": "point" } },
      "velocity": { "speed": [1.0, 2.0], "angle": "out", "spread": 360.0 },
      "drag": 0.16,
      "life": [2.0, 4.0],
      "stamp": { "kind": "streak", "size": 2.0 },
      "value_over_life": { "keys": [[0.0, 1.0], [1.0, 0.2]] }
    }
  ]
}"##;

const FROST_NOVA_JSON: &str = r##"{
  "name": "frost_nova",
  "type": "magic",
  "canvas": [64, 64],
  "anchor": "center",
  "fps": 24,
  "loop": false,
  "seed": 88,
  "ramps": {
    "ice": {
      "colors": ["#18294a", "#2f6294", "#5aa9d6", "#a8e4fa", "#f2fcff"],
      "kind": "emissive"
    },
    "flash": {
      "colors": ["#a8e4fa", "#f2fcff", "#ffffff"],
      "kind": "emissive"
    }
  },
  "phases": [
    { "name": "contrast", "ticks": 1, "fast": true, "events": ["cast"] },
    { "name": "flash", "ticks": 1, "fast": true, "events": ["freeze"] },
    { "name": "expand", "ticks": 8 },
    { "name": "fade", "ticks": 8 }
  ],
  "order": ["nova_ring", "ice_spikes", "flash_core", "shards"],
  "outputs": { "emissive": ["nova_ring", "ice_spikes", "flash_core", "shards"] },
  "layers": [
    {
      "id": "pre_core",
      "kind": "shape",
      "during": ["contrast"],
      "ramp": "ice",
      "role": "dark",
      "value": 0.22,
      "value_mode": "flat",
      "shape": { "sdf": "star", "r": 5.0, "points": 6, "inner": 0.4 }
    },
    {
      "id": "flash_core",
      "kind": "shape",
      "during": ["flash"],
      "ramp": "flash",
      "role": "flash",
      "value": 1.0,
      "value_mode": "flat",
      "shape": { "sdf": "star", "r": 12.0, "points": 6, "inner": 0.48 }
    },
    {
      "id": "nova_ring",
      "kind": "shape",
      "during": ["expand", "fade"],
      "ramp": "ice",
      "role": "rim",
      "value": { "keys": [[0.0, 0.96], [0.55, 0.72], [1.0, 0.20]], "ease": "out" },
      "value_mode": "radial",
      "break_up": { "after": 0.55, "noise": "worley", "scale": 8.0, "amount": 0.9, "bias": 0.3, "ease": "in" },
      "shape": { "sdf": "ring", "r": { "keys": [[0.0, 8.0], [0.65, 22.0], [1.0, 25.0]], "ease": "out" }, "width": { "keys": [[0.0, 4.0], [0.5, 3.0], [1.0, 1.2]] } }
    },
    {
      "id": "ice_spikes",
      "kind": "shape",
      "during": ["expand"],
      "ramp": "ice",
      "role": "body",
      "value": { "keys": [[0.0, 0.92], [1.0, 0.42]] },
      "value_mode": "radial",
      "shape": { "sdf": "rays", "r": [9.0, 21.0], "points": 8, "width": [3.0, 1.5], "inner": 0.32 }
    },
    {
      "id": "shards",
      "kind": "particles",
      "during": ["flash", "expand", "fade"],
      "ramp": "flash",
      "role": "spark",
      "emit": { "mode": "burst", "count": 10, "from": { "area": "ring", "r": 8.0 } },
      "velocity": { "speed": [0.7, 1.4], "angle": "out", "spread": 20.0 },
      "drag": 0.14,
      "life": [6.0, 11.0],
      "stamp": { "kind": "dot", "size": 2.0 },
      "value_over_life": { "keys": [[0.0, 1.0], [0.7, 0.5], [1.0, 0.15]] }
    }
  ]
}"##;

const ARCANE_SURGE_JSON: &str = r##"{
  "name": "arcane_surge",
  "type": "magic",
  "canvas": [56, 56],
  "anchor": "center",
  "fps": 30,
  "loop": false,
  "seed": 2026,
  "ramps": {
    "arcane": {
      "colors": ["#1d144a", "#4a2791", "#7e4be0", "#42b8f5", "#b8f4ff", "#ffffff"],
      "kind": "emissive"
    },
    "flash": {
      "colors": ["#42b8f5", "#b8f4ff", "#ffffff"],
      "kind": "emissive"
    },
    "gold": {
      "colors": ["#b86b1b", "#e69f24", "#f7d046", "#fff8c4"],
      "kind": "emissive"
    }
  },
  "phases": [
    { "name": "contrast", "ticks": 1, "fast": true, "events": ["surge_start"] },
    { "name": "flash", "ticks": 1, "fast": true, "events": ["impact"] },
    { "name": "surge", "ticks": 5 },
    { "name": "fade", "ticks": 6 }
  ],
  "order": ["rune_ring", "gold_rays", "bolt_a", "bolt_b", "flash_star", "sparks"],
  "outputs": {
    "emissive": ["rune_ring", "gold_rays", "bolt_a", "bolt_b", "flash_star", "sparks"]
  },
  "layers": [
    {
      "id": "pre_ring",
      "kind": "shape",
      "during": ["contrast"],
      "ramp": "arcane",
      "role": "dark",
      "value": 0.16,
      "value_mode": "flat",
      "shape": { "sdf": "ring", "r": 5.5, "width": 2.4 }
    },
    {
      "id": "flash_star",
      "kind": "shape",
      "during": ["flash"],
      "ramp": "flash",
      "role": "flash",
      "value": 1.0,
      "value_mode": "flat",
      "shape": { "sdf": "star", "r": 13.0, "points": 8, "inner": 0.45 }
    },
    {
      "id": "rune_ring",
      "kind": "shape",
      "during": ["surge", "fade"],
      "ramp": "arcane",
      "role": "rim",
      "value": { "keys": [[0.0, 0.96], [0.45, 0.72], [1.0, 0.22]], "ease": "out" },
      "value_mode": "radial",
      "break_up": { "after": 0.48, "noise": "worley", "scale": 7.5, "amount": 1.0, "bias": 0.35, "ease": "in" },
      "shape": {
        "sdf": "ring",
        "r": { "keys": [[0.0, 7.0], [0.5, 17.5], [1.0, 20.5]], "ease": "out" },
        "width": { "keys": [[0.0, 3.6], [0.45, 2.6], [1.0, 1.2]] }
      }
    },
    {
      "id": "gold_rays",
      "kind": "shape",
      "during": ["surge"],
      "ramp": "gold",
      "role": "body",
      "value": { "keys": [[0.0, 0.98], [0.6, 0.78], [1.0, 0.52]], "ease": "out" },
      "value_mode": "radial",
      "shape": {
        "sdf": "rays",
        "r": [6.5, 16.0],
        "points": 6,
        "width": [2.4, 1.0],
        "inner": 0.28,
        "rotate": [0.0, 28.0]
      }
    },
    {
      "id": "bolt_a",
      "kind": "bolt",
      "during": ["surge"],
      "ramp": "flash",
      "role": "body",
      "value": { "keys": [[0.0, 0.92], [0.5, 0.68], [1.0, 0.35]] },
      "bolt": { "from": [-11.0, -7.0], "to": [11.0, 7.0], "segments": 6, "jitter": 3.5, "branches": 1, "reseed": 2, "thickness": [2.4, 1.2] }
    },
    {
      "id": "bolt_b",
      "kind": "bolt",
      "during": ["surge"],
      "ramp": "arcane",
      "role": "body",
      "value": { "keys": [[0.0, 0.88], [0.5, 0.60], [1.0, 0.28]] },
      "bolt": { "from": [9.0, -10.0], "to": [-9.0, 10.0], "segments": 6, "jitter": 3.5, "branches": 1, "reseed": 2, "thickness": [2.0, 1.0] }
    },
    {
      "id": "sparks",
      "kind": "particles",
      "during": ["flash", "surge", "fade"],
      "ramp": "gold",
      "role": "spark",
      "emit": { "mode": "burst", "count": 10, "from": { "area": "ring", "r": 7.0 } },
      "velocity": { "speed": [1.0, 2.0], "angle": "out", "spread": 22.0 },
      "drag": 0.14,
      "life": [3.0, 6.0],
      "stamp": { "kind": "streak", "size": 2.5 },
      "value_over_life": { "keys": [[0.0, 1.0], [0.7, 0.55], [1.0, 0.15]] }
    }
  ]
}"##;
