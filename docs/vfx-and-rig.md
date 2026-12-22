# Procedural VFX and Skeletal Rigs

`atelier-fx` extends Atelier with two pure-Rust crates integrated directly into the CLI, MCP server, and `atelier.toml` build pipeline:

- **`atelier-vfx`** — declarative `.vfx.json` procedural pixel-art VFX engine (SDF shapes, noise fields, particle emitters, lightning bolts, trails, temporal hysteresis quantization, emissive strip output, review sheets, and 22 deterministic craft checks).
- **`atelier-rig`** — declarative `.rig.json` 2D hierarchical skeletal rig engine (FK hierarchy with cycle detection, Q16.16 8× EPX `RotSprite` limb rotation, secondary-motion lag/sway, selective outline, ASCII pixel overrides, world-space socket inheritance, and 6 consistency checks).

## CLI Usage

```bash
# Built-in VFX presets (9): slash, fire_slash, explosion, campfire, lightning, portal, hit_spark, frost_nova, arcane_surge
atelier vfx presets
atelier vfx init fire_slash --out fire_slash.vfx.json
atelier vfx audit fire_slash.vfx.json --strict --json
atelier vfx build fire_slash.vfx.json --out out/vfx --scale 4 --gif --sheets --godot --strict

# Built-in rig presets (2): fire_knight, storm_mage
atelier rig presets
atelier rig init fire_knight --out fire_knight.rig.json
atelier rig audit fire_knight.rig.json --strict --json
atelier rig build fire_knight.rig.json --out out/rig --scale 4 --gif --godot --strict
```

## Unified `atelier.toml` Socket Attachment

`.vfx.json` and `.rig.json` files work directly as `source` or `parts` inside `atelier.toml`. Use `expand = true`, `on_event`, and `sync_timeline = true` to attach oversized high-FPS VFX onto animated skeletal sockets with zero clipping or dropped frames:

```toml
version = 1

[project]
output = "dist"

[[assets]]
name = "knight_fire_slash"
source = "fire_knight.rig.json"
export = ["gif", "godot"]
scale = 4

[[assets.parts]]
source = "fire_slash.vfx.json"
socket = "blade_tip"
on_event = "hit"
expand = true
sync_timeline = true
```

See [`showcase/projects/storm-mage/`](../showcase/projects/storm-mage/) for a runnable `storm_mage.rig.json` + `arcane_surge.vfx.json` project that builds straight to GIF, spritesheet, and Godot 4 `.tres`.

## Bundled Agent Skills (6 total)

Install all 6 workflow guides (`atelier-sprite`, `atelier-scene`, `atelier-review`, `atelier-font`, `atelier-vfx`, `atelier-rig`) for Claude Code, Codex, Cursor, and Gemini:

```bash
atelier skills
atelier skills show vfx
atelier skills show rig
atelier skills install --for all
```

They are also exposed over MCP Prompts and Resources (`atelier://skills/{skill}`).

## MCP Tools (35 total)

New tools exposed over stdio and Streamable HTTP:

- `vfx_presets` — list built-in VFX and rig presets
- `vfx_build` — render & audit a VFX spec/preset, persist as a document, return inline 2× strip PNG
- `vfx_audit` — run all 22 VFX craft checks without persisting a document
- `rig_build` — render & audit a skeletal rig spec/preset, persist as a document, return inline 2× strip PNG
- `rig_audit` — run palette/alpha/pivot/volume/loop/cycle audits on a rig spec/preset
- `doc_attach_part` — attach a part/VFX document onto a base document socket with `expand`, `start_frame`, `on_event`, and `sync_timeline`
