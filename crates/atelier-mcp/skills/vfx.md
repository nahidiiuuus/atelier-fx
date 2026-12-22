# Building procedural pixel VFX

Run `atelier init` once per project to keep documents in `./.atelier`. Inspect
tool schemas on demand with `atelier tools --schema <tool>` or MCP `tool_help`.

`atelier-vfx` compiles declarative `.vfx.json` specs into deterministic,
palette-locked frame sequences with hard binary alpha, optional emissive strips,
four review sheets (`color`, `bg`, `curve`, `value`), and **22 craft checks**.
It runs offline in pure Rust with zero Python dependencies.

## Built-in presets

Start from a calibrated preset instead of writing JSON from scratch:

`slash`, `fire_slash`, `explosion`, `campfire`, `lightning`, `portal`,
`hit_spark`, `frost_nova`, `arcane_surge`.

- List them with `vfx_presets` or `atelier vfx presets`.
- Scaffold a copy to edit with `atelier vfx init <preset> --out effect.vfx.json`.

## The loop

```
vfx_presets → edit .vfx.json → vfx_audit (22/22) → vfx_build + review sheets → doc_attach_part
```

1. **Choose or draft a `.vfx.json` spec.** Define:
   - `canvas`: `[width, height]` in pixels (leave enough margin around peak radii and sparks).
   - `anchor`: `"center"`, `"bottom"`, or `[x, y]`.
   - `fps` and `loop`: playback speed and whether the last tick loops seamlessly into tick 0.
   - `ramps`: named colour arrays ordered dark → bright with `kind` (e.g. `"emissive"` or `"smoke"`). Keep luminance strictly monotonic so quantization never bands or flips hue order.
   - `phases`: sequential timing slices (`name`, `ticks`, optional `fast: true` for 1-2 tick anticipation/flash, optional `events`).
   - `order` and `outputs`: layer draw order plus `"emissive"` layer ids for additive/glow strip export.
   - `layers`: typed entries (`shape` with SDFs like `crescent`/`ring`/`star`/`rays`/`circle`, `particles`, `bolt`, or `trail`), bound to `during` phases, a `ramp`, a `role` (`dark`/`flash`/`body`/`rim`/`spark`/`smoke`), keyframed `value`, and optional `break_up` noise (`angular`, `worley`, etc.).
2. **Audit before building** with `vfx_audit` or `atelier vfx audit effect.vfx.json --strict --json`. Target **22/22 checks, 0 faults**.
3. **Render and persist** with `vfx_build` (returns an inline 2× strip PNG and saves a document) or `atelier vfx build effect.vfx.json --out out/vfx --scale 4 --gif --sheets --godot --strict`.
4. **Inspect the output.** Open the `color`, `bg`, `curve`, and `value` sheets (or call `doc_look` on the persisted document) to check silhouette clarity on dark and light backgrounds, dissipation curve, and peak contrast frame.
5. **Attach to a character or export.**
   - Over MCP / CLI: attach the built VFX document onto a base rig socket with `doc_attach_part` (`expand_canvas: true`, `on_event`, `sync_timeline: true`), or export standalone assets with `doc_export`.
   - In a build pipeline: reference the `.vfx.json` directly under `[[assets.parts]]` in `atelier.toml` and run `atelier build`.

## Craft rules

- **Binary alpha only:** hard edges, no semi-transparent fringes or blurred stamps.
- **Anticipation and peak flash:** spend `1`–`2` fast ticks on a dark contrast cut and/or hot peak flash before the main body sweep so the hit reads clearly at gameplay speed.
- **Monotonic ramps:** step hue and luminance cleanly from cool/dark tail to hot/bright core; keep total colour count tight.
- **Outside-in dissipation:** use `break_up` noise late in the phase (`after: 0.4`–`0.6`) so shapes dissolve organically instead of fading uniformly.
- **Separate layers for emissive output:** put core flashes, arcs, and sparks in `outputs.emissive` while keeping dark smoke or soot out.

## Before you touch anything risky

Run `doc_checkpoint action=save` on the target character document before calling
`doc_attach_part`, shifting frame timings, or painting manual polish over
generated VFX frames.

## Failure modes

- **Non-monotonic colour ramps** — audit flags luminance inversions; reorder stops or adjust brightness.
- **Canvas edge clipping** — sparks or expanding rings hit the canvas border; enlarge `canvas` or reduce radius/velocity.
- **VFX spills into the next animation tag** — when attaching to a character with shorter `frame_ms`, enable `sync_timeline: true` or match the base tag duration so playback finishes inside the triggering action.
- **Hollow smoke puffs or uniform shrink** — use outside-in `break_up` erosion rather than eroding from the centre.
