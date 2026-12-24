//! Pure-Rust 2D hierarchical skeletal rig engine with deterministic RotSprite
//! rotation, secondary motion, socket inheritance, and consistency audits.

pub mod audit;
pub mod presets;
pub mod raster;
pub mod solver;
pub mod spec;

pub use audit::{RigAuditItem, RigAuditMetrics, RigAuditReport, audit_rig};
pub use presets::{PRESET_NAMES, list_presets, preset_spec};
pub use raster::{RenderedRig, render_rig};
pub use solver::{BonePose, FramePose, solve_animation, topo_order};
pub use spec::{RigSpec, validate_rig};

use atelier_core::document::Document;

/// Combined output of compiling, rendering, and auditing a `.rig.json` spec.
#[derive(Clone, Debug)]
pub struct RigBuildResult {
    pub rendered: RenderedRig,
    pub audit: RigAuditReport,
}

/// Parse a `.rig.json` string into a validated `RigSpec`.
pub fn parse_rig_json(json: &str) -> Result<RigSpec, String> {
    let spec: RigSpec =
        serde_json::from_str(json).map_err(|e| format!("invalid .rig.json spec: {e}"))?;
    validate_rig(&spec)?;
    Ok(spec)
}

/// Build a `RigSpec` into rendered frames + consistency audit report.
pub fn build_rig(spec: &RigSpec) -> Result<RigBuildResult, String> {
    validate_rig(spec)?;
    let rendered = render_rig(spec)?;
    let audit = audit_rig(spec, &rendered);
    Ok(RigBuildResult { rendered, audit })
}

/// Convenience helper: compile a `RigSpec` directly into an `atelier_core::Document`.
pub fn rig_to_document(spec: &RigSpec) -> Result<Document, String> {
    validate_rig(spec)?;
    let rendered = render_rig(spec)?;
    rendered.to_document()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fire_knight_preset_passes_audit_and_preserves_document_metadata() {
        let spec = preset_spec("fire_knight").unwrap();
        let res = build_rig(&spec).unwrap();
        assert_eq!(res.audit.metrics.checks_run, 6);
        assert!(
            res.audit.faults.is_empty(),
            "fire_knight faults: {:?}",
            res.audit.faults
        );
        assert!(res.audit.ok);
        assert_eq!(res.audit.metrics.off_palette_pixels, 0);
        assert_eq!(res.audit.metrics.soft_alpha_pixels, 0);
        assert_eq!(res.audit.metrics.pivot_drift_px, 0);

        let doc = res.rendered.to_document().unwrap();
        assert_eq!(doc.meta().w, 32);
        assert_eq!(doc.meta().h, 32);
        assert_eq!(doc.meta().frames.len(), 16); // idle(4) + walk(6) + attack(6)
        assert!(doc.meta().tags.iter().any(|t| t.name == "idle"));
        assert!(doc.meta().tags.iter().any(|t| t.name == "walk"));
        let attack = doc.meta().tags.iter().find(|t| t.name == "attack").unwrap();
        // attack starts at frame 10 (after idle 4 + walk 6); hit event is on local frame 2 => global frame 12.
        let hit_frame = attack.from + 2;
        let game = doc.meta().frames[hit_frame].game.as_ref().unwrap();
        assert!(game.events.contains(&"hit".to_string()));
        assert!(game.sockets.contains_key("blade_tip"));
        assert_eq!(game.pivot, Some([16, 30]));
    }

    #[test]
    fn fk_socket_inheritance_moves_blade_tip_when_parent_and_sword_rotate() {
        let spec = preset_spec("fire_knight").unwrap();
        let poses = solve_animation(&spec, "attack").unwrap();
        let tip_windup = poses[1].sockets["blade_tip"];
        let tip_hit = poses[2].sockets["blade_tip"];
        let tip_follow = poses[3].sockets["blade_tip"];
        assert_ne!(tip_windup, tip_hit, "blade_tip must move on swing");
        assert!(
            tip_hit[0] > tip_windup[0],
            "blade_tip should sweep forward (+x) from windup {:?} to hit {:?}",
            tip_windup,
            tip_hit
        );
        assert!(
            tip_follow[1] > tip_windup[1],
            "blade_tip should drop (+y) through follow-through {:?} -> {:?}",
            tip_windup,
            tip_follow
        );
    }

    #[test]
    fn secondary_cape_motion_varies_angle_across_walk_cycle() {
        let spec = preset_spec("fire_knight").unwrap();
        let poses = solve_animation(&spec, "walk").unwrap();
        let angles: Vec<f64> = poses.iter().map(|p| p.bones["cape"].world_angle_deg).collect();
        let min_a = angles.iter().copied().fold(f64::INFINITY, f64::min);
        let max_a = angles.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        assert!(
            (max_a - min_a) > 1.5,
            "expected secondary cape sway variation > 1.5 deg, got angles: {angles:?}"
        );
    }

    #[test]
    fn cyclic_bone_hierarchy_is_rejected() {
        let mut spec = preset_spec("fire_knight").unwrap();
        spec.bones[0].parent = Some("sword".into()); // root -> ... -> sword -> root
        let err = validate_rig(&spec).unwrap_err();
        assert!(err.contains("cycle"), "expected cycle error, got: {err}");
    }

    #[test]
    fn rotated_rotsprite_preserves_locked_palette_and_hard_alpha() {
        let spec = preset_spec("fire_knight").unwrap();
        let res = build_rig(&spec).unwrap();
        assert_eq!(res.audit.metrics.off_palette_pixels, 0);
        assert_eq!(res.audit.metrics.soft_alpha_pixels, 0);
    }

    #[test]
    fn all_builtin_rig_presets_pass_audit_with_zero_faults() {
        for name in list_presets() {
            let spec = preset_spec(name).unwrap();
            let res = build_rig(&spec).unwrap();
            assert_eq!(res.audit.metrics.checks_run, 6, "{name}");
            assert!(res.audit.faults.is_empty(), "{name} faults: {:?}", res.audit.faults);
            assert!(res.audit.ok, "{name} audit failed");
            assert_eq!(res.audit.metrics.off_palette_pixels, 0, "{name}");
            assert_eq!(res.audit.metrics.soft_alpha_pixels, 0, "{name}");
            assert_eq!(res.audit.metrics.pivot_drift_px, 0, "{name}");
        }

        let mage = rig_to_document(&preset_spec("storm_mage").unwrap()).unwrap();
        assert_eq!(mage.meta().w, 36);
        assert_eq!(mage.meta().h, 36);
        assert_eq!(mage.meta().frames.len(), 19); // idle(6) + walk(6) + cast(7)
        for tag in ["idle", "walk", "cast"] {
            assert!(mage.meta().tags.iter().any(|t| t.name == tag), "missing tag {tag}");
        }
        let cast = mage.meta().tags.iter().find(|t| t.name == "cast").unwrap();
        let game = mage.meta().frames[cast.from + 2].game.as_ref().unwrap();
        assert!(game.events.contains(&"cast".to_string()));
        assert!(game.sockets.contains_key("staff_tip"));
    }

    #[test]
    fn one_shot_clip_does_not_loop_in_godot_export() {
        // storm_mage: idle and walk loop, cast does not.
        let doc = rig_to_document(&preset_spec("storm_mage").unwrap()).unwrap();
        let dir = std::env::temp_dir().join(format!("atelier-rig-loop-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        doc.export_sheet_godot_with_color_mode(&dir.join("mage.png"), 1, Default::default())
            .unwrap();
        let tres = std::fs::read_to_string(dir.join("mage.tres")).unwrap();
        for (name, looping) in [
            ("default", true),
            ("idle", true),
            ("walk", true),
            ("cast", false),
        ] {
            let line = format!("\"loop\": {looping},\n\"name\": &\"{name}\"");
            assert!(tres.contains(&line), "{name} should have loop={looping}");
        }
        std::fs::remove_dir_all(dir).unwrap();
    }
}
