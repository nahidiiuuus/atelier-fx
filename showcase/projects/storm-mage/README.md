# Storm Mage + Arcane Surge

A complete `atelier-fx` build combining a 13-bone skeletal character rig (`storm_mage.rig.json`) with a procedural VFX burst (`arcane_surge.vfx.json`) attached to the `staff_tip` socket on the `cast` event.

## Rebuild

From this directory:

```sh
atelier rig audit storm_mage.rig.json --strict
atelier vfx audit arcane_surge.vfx.json --strict
atelier build
```

`atelier build` writes the 4x scaled GIF, spritesheet, and Godot 4 `SpriteFrames` `.tres` file into `dist/` with automatic canvas expansion (`36×36` → `67×68`) and synchronized timeline frames so the full VFX plays inside the `cast` tag without spilling into `idle` or `walk`.
