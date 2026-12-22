//! `atelier rig <build|audit|presets|init>` — 2D skeletal rig CLI.

use std::path::{Path, PathBuf};

use atelier_rig::{RigSpec, build_rig, list_presets, parse_rig_json, preset_spec};
use atelier_studio::{SheetMeta, Studio};
use clap::{Args, Parser, Subcommand};
use serde_json::json;

#[derive(Parser)]
#[command(name = "atelier rig", disable_help_subcommand = true)]
struct Cli {
    #[command(subcommand)]
    cmd: Command,
}

#[derive(Subcommand)]
enum Command {
    /// List built-in skeletal rig presets.
    Presets {
        #[arg(long)]
        json: bool,
    },
    /// Write a built-in preset as a starter `.rig.json` file.
    Init {
        preset: String,
        #[arg(long, default_value = "character.rig.json")]
        out: PathBuf,
    },
    /// Run deterministic consistency checks on a `.rig.json` spec or preset.
    Audit(AuditArgs),
    /// Render a `.rig.json` spec or preset into sprite strips, GIF, and Godot metadata.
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
    #[arg(long, default_value = "rig_out")]
    out: PathBuf,
    #[arg(long, default_value_t = 1)]
    scale: u32,
    #[arg(long)]
    gif: bool,
    #[arg(long)]
    godot: bool,
    #[arg(long)]
    strict: bool,
    #[arg(long)]
    json: bool,
}

fn load_spec(file: Option<&Path>, preset: Option<&str>) -> Result<RigSpec, String> {
    if let Some(p) = file {
        let text = std::fs::read_to_string(p)
            .map_err(|e| format!("cannot read '{}': {e}", p.display()))?;
        parse_rig_json(&text)
    } else if let Some(name) = preset {
        preset_spec(name)
    } else {
        Err("specify a .rig.json file or --preset <name>".into())
    }
}

pub(super) fn run(args: &[String]) -> i32 {
    let mut argv = Vec::with_capacity(args.len() + 1);
    argv.push("atelier rig".to_owned());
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
                        eprintln!("rig init: {e}");
                        1
                    }
                }
            }
            Err(e) => {
                eprintln!("rig init: {e}");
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
                eprintln!("rig audit: {e}");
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
                eprintln!("rig build: {e}");
                1
            }
        },
    }
}

fn run_audit(a: &AuditArgs) -> Result<bool, String> {
    let spec = load_spec(a.file.as_deref(), a.preset.as_deref())?;
    let built = build_rig(&spec)?;
    if a.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&built.audit).map_err(|e| e.to_string())?
        );
    } else {
        println!(
            "rig audit '{}': {} ({} faults, {} bones, {} frames, volume_cv={:.3}, pivot_drift={})",
            spec.name,
            if built.audit.ok { "ok" } else { "FAILED" },
            built.audit.faults.len(),
            built.audit.metrics.bones,
            built.audit.metrics.frames,
            built.audit.metrics.max_volume_cv,
            built.audit.metrics.pivot_drift_px
        );
        for f in &built.audit.faults {
            println!("  fault [{}] {}: {}", f.check, f.target, f.detail);
        }
    }
    Ok(built.audit.ok)
}

fn run_build(b: &BuildArgs) -> Result<bool, String> {
    let started = std::time::Instant::now();
    let spec = load_spec(b.file.as_deref(), b.preset.as_deref())?;
    let built = build_rig(&spec)?;
    let r = &built.rendered;
    std::fs::create_dir_all(&b.out).map_err(|e| e.to_string())?;

    let scale = b.scale.clamp(1, 16);
    let strip_path = b.out.join(format!("{}.png", r.name));
    r.sprite_strip()
        .save(&strip_path)
        .map_err(|e| e.to_string())?;
    let mut written = vec![strip_path];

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
            "rig build '{}': {} frames, {} anims, {} colours, {} faults ({:.1} ms) -> {}",
            r.name,
            r.frames.len(),
            r.tags.len(),
            r.palette.len(),
            built.audit.faults.len(),
            elapsed_ms,
            b.out.display()
        );
    }
    Ok(built.audit.ok)
}
