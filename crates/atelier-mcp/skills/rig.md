# Building a 2D skeletal pixel rig

Run `atelier init` once per project to keep documents in `./.atelier`. Inspect
tool schemas on demand with `atelier tools --schema <tool>` or MCP `tool_help`.

`atelier-rig` compiles declarative `.rig.json` specs into consistent multi-clip
pixel-art character documents with FK bone hierarchies, deterministic Q16.16 8×
EPX `RotSprite` limb rotation, secondary-motion lag/sway, selective outlining
(`selout`), ASCII pixel overrides, world-space sockets, and **6 consistency
checks**.

## Built-in presets

Start from a calibrated character rig instead of drafting bones from scratch:

`fire_knight`, `storm_mage`.

- List presets with `vfx_presets` (includes `rig_presets`) or `atelier rig presets`.
- Scaffold a copy with `atelier rig init <preset> --out hero.rig.json`.

## The loop

```
atelier rig presets → edit .rig.json → rig_audit (6/6) → rig_build → doc_look → doc_attach_part → doc_export
```

1. **Author the `.rig.json` spec:**
   - `width`, `height`, `ground_y`: canvas dimensions and ground contact row used to verify zero pivot drift.
   - `light_dir`: `[lx, ly]` lighting direction (e.g. `[-1.0, -1.0]` for upper-left) driving `selout`.
   - `palette`: single-character keys mapped to locked hex colours (`.` is transparent).
   - `outline`: base `color`, `selout: true`, and `light_color` for lit-edge outline pixels.
   - `parts`: named ASCII pixel-art sprites with `rows` and fractional `pivot: [px, py]`.
   - `bones`: hierarchical FK nodes with `id`, optional `parent`, `offset: [dx, dy]`, optional `part`, draw order `z`, optional `secondary` (`lag_frames`, `sway_amp_deg`, `damping`, `phase`) for capes/plumes/hat tips, and optional `sockets` (e.g. `blade_tip`, `staff_tip`, `hand`) that inherit world transforms.
   - `animations`: named clips (`idle`, `walk`, `attack`, `cast`, …) with `fps`, optional `frame_ms`, `frames`, `loop`, `boxes` (hurtbox/hitbox sanity bounds), `events` (`{ "2": ["hit"] }`), optional ASCII `overrides` for per-frame hand-pixelled eye flares or smears, and bone `keyframes` (`dx`, `dy`, `angle`, `sx`, `sy`, `ease`).
2. **Audit before building** with `rig_audit` or `atelier rig audit hero.rig.json --strict --json`. Target **6/6 checks, 0 faults** (`off_palette_pixels == 0`, `soft_alpha_pixels == 0`, `pivot_drift_px == 0`, locked volume CV, clean loop closure, no bone cycles).
3. **Render and persist** with `rig_build` (saves a document and returns an inline 2× strip PNG) or `atelier rig build hero.rig.json --out out/rig --scale 4 --gif --godot --strict`.
4. **Inspect frames** with `doc_look` (`grid: true` on alternating backgrounds) to verify silhouette separation, joint seams, weapon readability, and secondary motion follow-through.
5. **Attach VFX and export:**
   - Attach a `.vfx.json` document onto any named socket with `doc_attach_part` (`expand_canvas: true`, `on_event`, `sync_timeline: true`) so large bursts never clip or bleed across animation tags.
   - For repeatable game builds, declare both `.rig.json` and `.vfx.json` in `atelier.toml` and run `atelier build` to emit spritesheets, scaled GIFs, and Godot 4 `SpriteFrames` (`.tres`). For single-document exports use `doc_export`.

## Before you touch anything risky

Run `doc_checkpoint action=save` before calling `doc_attach_part`, altering
frame counts or durations, or applying manual pixel edits over a rendered rig
document with `doc_apply`.

## Failure modes

- **Cyclic bone hierarchy** — `validate_rig` rejects any loop in `parent` links; verify every chain terminates at a root bone with no `parent`.
- **Attached VFX clipped or bleeding into adjacent tags** — set `expand_canvas: true` and `sync_timeline: true` on `doc_attach_part` (or `expand = true` / `sync_timeline = true` in `atelier.toml`), and match `frame_ms` on the action clip when syncing manually.
- **Pivot drift across frames** — feet or root offsets shift unevenly relative to `ground_y`; keep root anchored and animate hips/legs cleanly.
- **Off-palette characters in `parts` or `overrides`** — every non-`.` glyph must exist in `palette`.
- **Soft alpha or blurry limbs** — never bypass `RotSprite` with fractional smoothing; keep all edits binary-alpha and palette-locked.
