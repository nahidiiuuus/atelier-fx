<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/logo-wordmark-dark.png">
    <img src="assets/logo-wordmark.png" width="300" alt="Atelier">
  </picture>
</p>

<p align="center">
  <strong>Pixel art you can build from source.</strong><br>
  Draw sprites and animated scenes from your terminal or with a coding agent.<br>
  Commit a plain-text recipe to Git and replay it offline, layer by layer.
</p>

<p align="center">
  <strong><a href="https://marmikshah.github.io/atelier/remix.html">Try it in your browser</a></strong>
  · <a href="#install">Install</a>
  · <a href="docs/getting-started.md">First sprite</a>
  · <a href="https://marmikshah.github.io/atelier/gallery.html">Gallery</a>
</p>

<p align="center">
  <a href="showcase/projects/the-saffron-line/"><img src="showcase/projects/the-saffron-line/the-saffron-line.gif" width="576" alt="A pixel train crosses a stone viaduct at sunset, reflected in the lake below"></a><br>
  <strong>The Saffron Line</strong> · 9 layers · 48 frames · <a href="showcase/projects/the-saffron-line/the-saffron-line.json">See how it’s drawn</a>
</p>

## Make it yours

Pick a sprite to open **Remix**. Change its palette, hide a layer or adjust the timing. Download the GIF and its editable recipe straight from your browser.

<p align="center">
  <a href="https://marmikshah.github.io/atelier/remix.html?model=opus-5.5-xhigh&amp;task=cat"><img src="showcase/gifs/opus-5.5-xhigh/cat.gif" width="80" alt="Remix the wizard cat"></a>
  <a href="https://marmikshah.github.io/atelier/remix.html?model=opus-5.5-xhigh&amp;task=torch"><img src="showcase/gifs/opus-5.5-xhigh/torch.gif" width="80" alt="Remix the torch"></a>
  <a href="https://marmikshah.github.io/atelier/remix.html?model=opus-5.5-xhigh&amp;task=potion"><img src="showcase/gifs/opus-5.5-xhigh/potion.gif" width="80" alt="Remix the potion"></a>
  <a href="https://marmikshah.github.io/atelier/remix.html?model=opus-5.5-xhigh&amp;task=alien"><img src="showcase/gifs/opus-5.5-xhigh/alien.gif" width="80" alt="Remix the alien"></a>
  <a href="https://marmikshah.github.io/atelier/remix.html?model=opus-5.5-xhigh&amp;task=car"><img src="showcase/gifs/opus-5.5-xhigh/car.gif" width="80" alt="Remix the car"></a>
  <a href="https://marmikshah.github.io/atelier/remix.html?model=opus-5.5-xhigh&amp;task=explosion"><img src="showcase/gifs/opus-5.5-xhigh/explosion.gif" width="80" alt="Remix the explosion"></a>
</p>

## Install

**macOS and Linux** · Intel or ARM64

```sh
curl -fsSL https://github.com/marmikshah/atelier/releases/latest/download/install.sh | sh
```

**Windows x64** · PowerShell

```powershell
irm https://github.com/marmikshah/atelier/releases/latest/download/install.ps1 | iex
```

The installer checks the archive, updates your PATH and connects detected agents. Set `ATELIER_NO_MODIFY_PATH=1` or `ATELIER_NO_CONNECT=1` to skip either step. [Manual downloads](https://github.com/marmikshah/atelier/releases/latest) · [Docker](docs/running.md#container-image) · [Uninstall](docs/running.md#uninstall)

## Install & Connect `atelier-fx` (for AI Agents & Humans)

Build the single offline Rust binary (zero Python dependencies) from [`nahidiiuuus/atelier-fx`](https://github.com/nahidiiuuus/atelier-fx), install the 6 bundled workflow skills (`atelier-sprite`, `atelier-scene`, `atelier-review`, `atelier-font`, `atelier-vfx`, `atelier-rig`), and register the 35-tool MCP server:

```sh
git clone https://github.com/nahidiiuuus/atelier-fx.git
cd atelier-fx
cargo build --release --bin atelier
install -m 755 target/release/atelier ~/.local/bin/atelier

# Install all 6 skills for Claude Code, Codex, Cursor, and Gemini
atelier skills install --for all

# Connect detected editors/agents over MCP (35 tools)
atelier connect
```

Built-in presets and ready-to-build example:

- **9 VFX presets** (`atelier vfx presets`): `slash`, `fire_slash`, `explosion`, `campfire`, `lightning`, `portal`, `hit_spark`, `frost_nova`, `arcane_surge` (all passing 22/22 deterministic craft checks).
- **2 skeletal rig presets** (`atelier rig presets`): `fire_knight`, `storm_mage` (FK hierarchy, `RotSprite` rotation, secondary motion, selective outline, sockets, 6/6 consistency checks).
- **Combined rig + VFX showcase:** run `atelier build` inside [`showcase/projects/storm-mage/`](showcase/projects/storm-mage/) to emit the 4x spritesheet, GIF, and Godot 4 `SpriteFrames` `.tres`.

## Rebuild the train

In an empty folder, create a local workspace and run the built-in demo. No account or network connection is required.

```sh
atelier init
atelier demo train
atelier export train train.aseprite
```

Open `train.gif` to watch the loop, edit `train.recipe` in your text editor, or open `train.aseprite` to work on individual layers. [Try a palette swap on a smaller sprite](docs/getting-started.md#make-a-variation).

## Bring Atelier into your workflow

- **Pair with an agent.** [Connect your editor over MCP](docs/running.md#agent-skills) and run `atelier preview train --watch`. Ask the agent to turn the sunset into moonlight while keeping the train on schedule.
- **Build for a game.** Use [Atelier 0.5.0](docs/assets.md) to check builds, assemble characters, pack texture atlases and [generate Tiled maps](docs/assets.md#paint-a-level-with-connected-tiles). Explore [VS Code](integrations/vscode/README.md), [Godot](integrations/godot/README.md), [Unity](integrations/unity/README.md), [Bevy](integrations/bevy/README.md) and [TypeScript](integrations/typescript/README.md).
- **Procedural VFX & skeletal rigs (`atelier-fx`).** Author declarative `.vfx.json` effects (9 presets, 22 deterministic craft checks, emissive strips, review sheets) and `.rig.json` 2D hierarchical rigs (2 presets, `RotSprite`, secondary motion, socket inheritance) via CLI, MCP (35 tools), 6 bundled skills (`atelier-vfx`, `atelier-rig`), and `atelier.toml`. See [docs/vfx-and-rig.md](docs/vfx-and-rig.md) and [showcase/projects/storm-mage/](showcase/projects/storm-mage/).
- **Share your work.** Post a GIF and its recipe in [Show and Tell](https://github.com/marmikshah/atelier/discussions/categories/show-and-tell) so others can remix it.

Atelier’s code was written by AI under human direction and hasn’t had line-by-line human review. Work on copies of important artwork. [Storage and backups](docs/running.md#document-storage-and-recovery)

[Contribute](CONTRIBUTING.md) · [Build from source](docs/development.md) · [CI](https://github.com/marmikshah/atelier/actions/workflows/ci.yml) · [Security](.github/SECURITY.md) · [MIT](LICENSE) © Marmik Shah
