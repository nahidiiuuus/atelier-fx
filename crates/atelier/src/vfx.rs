//! `atelier vfx <build|audit|presets|init>` — procedural pixel-art VFX CLI.

use std::path::{Path, PathBuf};

use atelier_studio::{SheetMeta, Studio};
use atelier_vfx::{VfxSpec, build_vfx, list_presets, parse_vfx_json, preset_spec, review};
use clap::{Args, Parser, Subcommand};
use serde_json::json;

#[derive(Parser)]
#[command(name = "atelier vfx", disable_help_subcommand = true)]
struct Cli {
    #[command(subcommand)]
    cmd: Command,
}

#[derive(Subcommand)]
enum Command {
    /// List built-in VFX presets.
    Presets {
        #[arg(long)]
        json: bool,
    },
    /// Write a built-in preset as a starter `.vfx.json` file.
    Init {
        preset: String,
        #[arg(long, default_value = "effect.vfx.json")]
        out: PathBuf,
    },
    /// Run all 22 deterministic craft checks on a `.vfx.json` spec or preset.
    Audit(AuditArgs),
    /// Render a `.vfx.json` spec or preset into sprites, GIF, review sheets, and Godot metadata.
    Build(BuildArgs),
}

#[derive(Args)]
struct AuditArgs {
    file: Option<PathBuf>,
    #[arg(long)]
    preset: Option<String>,
    #[arg(long)]
    strict: bool,
    #[arg(long)]
    json: bool,
}

#[derive(Args)]
struct BuildArgs {
    file: Option<PathBuf>,
    #[arg(long)]
    preset: Option<String>,
    #[arg(long, default_value = "vfx_out")]
    out: PathBuf,
    #[arg(long, default_value_t = 1)]
    scale: u32,
    #[arg(long)]
    gif: bool,
    #[arg(long)]
    sheets: bool,
    #[arg(long)]
    godot: bool,
    #[arg(long)]
    strict: bool,
    #[arg(long)]
    json: bool,
}

fn load_spec(file: Option<&Path>, preset: Option<&str>) -> Result<VfxSpec, String> {
    if let Some(p) = file {
        let text = std::fs::read_to_string(p)
            .map_err(|e| format!("cannot read '{}': {e}", p.display()))?;
        parse_vfx_json(&text)
    } else if let Some(name) = preset {
        preset_spec(name)
    } else {
        Err("specify a .vfx.json file or --preset <name>".into())
    }
}

pub(super) fn run(args: &[String]) -> i32 {
    let mut argv = Vec::with_capacity(args.len() + 1);
    argv.push("atelier vfx".to_owned());
    argv.extend_from_slice(args);
    let cli = match Cli::try_parse_from(&argv) {
        Ok(c) => c,
        Err(e) => {
            let _ = e.print();
            return e.exit_code();
        }
    };

    match cli.cmd {
        Command::Presets { json } => {
            if json {
                println!("{}", json!({ "presets": list_presets() }));
            } else {
                for p in list_presets() {
                    println!("{p}");
                }
            }
            0
        }
        Command::Init { preset, out } => match preset_spec(&preset) {
            Ok(spec) => {
                let text = serde_json::to_string_pretty(&spec).unwrap_or_default();
                if let Some(parent) = out.parent()
                    && !parent.as_os_str().is_empty()
                {
                    let _ = std::fs::create_dir_all(parent);
                }
                match std::fs::write(&out, format!("{text}\n")) {
                    Ok(()) => {
                        println!("wrote {}", out.display());
                        0
                    }
                    Err(e) => {
                        eprintln!("vfx init: {e}");
                        1
                    }
                }
            }
            Err(e) => {
                eprintln!("vfx init: {e}");
                1
            }
        },
        Command::Audit(a) => match run_audit(&a) {
            Ok(ok) => {
                if a.strict && !ok {
                    1
                } else {
                    0
                }
            }
            Err(e) => {
                eprintln!("vfx audit: {e}");
                1
            }
        },
        Command::Build(b) => match run_build(&b) {
            Ok(ok) => {
                if b.strict && !ok {
                    1
                } else {
                    0
                }
            }
            Err(e) => {
                eprintln!("vfx build: {e}");
                1
            }
        },
    }
}

fn run_audit(a: &AuditArgs) -> Result<bool, String> {
    let spec = load_spec(a.file.as_deref(), a.preset.as_deref())?;
    let built = build_vfx(&spec)?;
    if a.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&built.audit).map_err(|e| e.to_string())?
        );
    } else {
        println!(
            "vfx audit '{}': {} ({} faults, {} warnings, {} ms, {} frames)",
            spec.name,
            if built.audit.ok { "ok" } else { "FAILED" },
            built.audit.faults.len(),
            built.audit.warnings.len(),
            built.audit.metrics.duration_ms,
            built.audit.metrics.frames
        );
        for f in &built.audit.faults {
            println!("  fault [{}] {}: {}", f.check, f.target, f.detail);
        }
        for w in &built.audit.warnings {
            println!("  warn  [{}] {}: {}", w.check, w.target, w.detail);
        }
    }
    Ok(built.audit.ok)
}

fn run_build(b: &BuildArgs) -> Result<bool, String> {
    let started = std::time::Instant::now();
    let spec = load_spec(b.file.as_deref(), b.preset.as_deref())?;
    let built = build_vfx(&spec)?;
    let r = &built.rendered;
    std::fs::create_dir_all(&b.out).map_err(|e| e.to_string())?;

    let scale = b.scale.clamp(1, 16);
    let strip_path = b.out.join(format!("{}.png", r.name));
    let emis_path = b.out.join(format!("{}_emissive.png", r.name));
    let meta_path = b.out.join(format!("{}.json", r.name));
    let strip = r.sprite_strip();
    let emis = r.emissive_strip();
    strip.save(&strip_path).map_err(|e| e.to_string())?;
    emis.save(&emis_path).map_err(|e| e.to_string())?;
    let meta = r.metadata_json(&format!("{}.png", r.name));
    std::fs::write(
        &meta_path,
        serde_json::to_string_pretty(&meta).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;

    let mut written = vec![strip_path, emis_path, meta_path];

    if b.sheets {
        let color = review::render_color_sheet(r, scale.max(2), 7);
        let bg = review::render_bg_sheet(r, scale.max(2), built.audit.metrics.peak_frame);
        let motion = review::render_motion_sheet(r, scale.max(2), 7);
        let curve = review::render_curve_sheet(r);
        for (suffix, img) in [
            ("color", color),
            ("bg", bg),
            ("motion", motion),
            ("curve", curve),
        ] {
            let p = b.out.join(format!("{}_{suffix}.png", r.name));
            img.save(&p).map_err(|e| e.to_string())?;
            written.push(p);
        }
    }

    if b.gif || b.godot {
        let home = tempfile::tempdir().map_err(|e| e.to_string())?;
        let studio = Studio::with_home(home.path().to_path_buf());
        let mut doc = r.to_document()?;
        let id = studio.save_new_document(&mut doc)?;
        if b.gif {
            let gif_path = b.out.join(format!("{}.gif", r.name));
            studio.doc_export(
                &id,
                atelier_studio::ExportOp::Anim,
                gif_path.to_str().ok_or("non-utf8 output path")?,
                Some(scale),
                None,
                Some(atelier_studio::AnimationFormat::Gif),
                None,
                None,
            )?;
            written.push(gif_path);
        }
        if b.godot {
            let gd_path = b.out.join(format!("{}_godot.png", r.name));
            studio.doc_export(
                &id,
                atelier_studio::ExportOp::Sheet,
                gd_path.to_str().ok_or("non-utf8 output path")?,
                Some(scale),
                Some(SheetMeta::Godot),
                None,
                None,
                None,
            )?;
            written.push(gd_path);
            written.push(b.out.join(format!("{}_godot.tres", r.name)));
        }
    }

    let elapsed_ms = started.elapsed().as_secs_f64() * 1000.0;
    if b.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({
                "name": r.name,
                "elapsed_ms": elapsed_ms,
                "audit": built.audit,
                "files": written,
            }))
            .map_err(|e| e.to_string())?
        );
    } else {
        println!(
            "vfx build '{}': {} frames, {} colours, {} faults ({:.1} ms) -> {}",
            r.name,
            r.frames_rgba.len(),
            r.palette.len(),
            built.audit.faults.len(),
            elapsed_ms,
            b.out.display()
        );
    }
    Ok(built.audit.ok)
}
