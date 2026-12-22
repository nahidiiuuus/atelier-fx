//! Pure-Rust procedural pixel-art VFX engine and 22-check craft auditor.

pub mod audit;
pub mod compose;
pub mod layers;
pub mod noise;
pub mod presets;
pub mod review;
pub mod sdf;
pub mod spec;

pub use audit::{AuditItem, AuditReport, VfxMetrics, audit_vfx as run_audit};
pub use compose::{RenderedVfx, composite_frames};
pub use presets::{PRESET_NAMES, list_presets, preset_spec};
pub use spec::{Timeline, VfxSpec, validate_spec};

use atelier_core::document::Document;

/// Combined output of compiling, rendering, and auditing a `.vfx.json` spec.
#[derive(Clone, Debug)]
pub struct VfxBuildResult {
    pub rendered: RenderedVfx,
    pub timeline: Timeline,
    pub audit: AuditReport,
}

/// Render a `VfxSpec` deterministically into palette-locked frames and metadata.
pub fn render_vfx(spec: &VfxSpec) -> Result<(RenderedVfx, Timeline), String> {
    use std::collections::BTreeMap;

    use crate::layers::{LayerEngine, LayerOut};
    use crate::spec::{AnchorName, AnchorSpec, LayerKind, LayerRole};

    validate_spec(spec)?;
    let timeline = Timeline::from_spec(spec)?;

    let (w, h) = if let Some([cw, ch]) = spec.canvas.explicit_size() {
        (cw, ch)
    } else {
        let mut max_ext = 8.0f32;
        for layer in &spec.layers {
            let at = layer.at.unwrap_or([0.0, 0.0]);
            let at_r = (at[0] * at[0] + at[1] * at[1]).sqrt();
            if let Some(shape) = &layer.shape {
                max_ext = max_ext.max(at_r + sdf::shape_extent(shape));
            }
            if let Some(mask) = &layer.mask {
                max_ext = max_ext.max(at_r + sdf::shape_extent(mask));
            }
            if let Some(bolt) = &layer.bolt {
                for p in [bolt.from, bolt.to] {
                    max_ext = max_ext.max((p[0] * p[0] + p[1] * p[1]).sqrt() + bolt.jitter);
                }
            }
        }
        let raw = (max_ext * 2.0 + 12.0).ceil() as u32;
        let even = if raw % 2 == 0 { raw } else { raw + 1 };
        let clamped = even.clamp(24, 256);
        (clamped, clamped)
    };

    let anchor: [i32; 2] = match &spec.anchor {
        AnchorSpec::CenterDefault | AnchorSpec::Named(AnchorName::Center) => {
            [(w / 2) as i32, (h / 2) as i32]
        }
        AnchorSpec::Named(AnchorName::Bottom) => [(w / 2) as i32, (h as i32) - 4],
        AnchorSpec::Point(p) => *p,
    };
    let origin = [anchor[0] as f32, anchor[1] as f32];

    let engines: Vec<LayerEngine> = spec
        .layers
        .iter()
        .enumerate()
        .map(|(li, layer)| {
            let layer_seed = spec.seed ^ (li as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
            LayerEngine::build(layer, &timeline, layer_seed)
        })
        .collect();
    let order = spec::draw_order(spec);

    let mut layer_frames: Vec<BTreeMap<usize, LayerOut>> = Vec::with_capacity(timeline.total_ticks);
    let mut history: Vec<BTreeMap<String, LayerOut>> = Vec::with_capacity(timeline.total_ticks);

    for tick in 0..timeline.total_ticks {
        let mut frame_by_idx: BTreeMap<usize, LayerOut> = BTreeMap::new();
        let mut frame_by_id: BTreeMap<String, LayerOut> = BTreeMap::new();

        // Pass 1: non-trail layers so same-tick trails can read their target.
        for (li, layer) in spec.layers.iter().enumerate() {
            if layer.kind == LayerKind::Trail {
                continue;
            }
            let Some((u, span_start, span_end)) = timeline.layer_u(&layer.during, tick) else {
                continue;
            };
            let layer_seed = spec.seed ^ (li as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
            let raw = engines[li].render(
                layer,
                w as usize,
                h as usize,
                origin,
                tick,
                u,
                (span_start, span_end),
                layer_seed,
                &timeline,
                &frame_by_id,
                &history,
            );
            let mirrored = compose::apply_mirror(&raw, layer.mirror, anchor);
            let cleaned =
                compose::clean_layer(&mirrored, layer.min_cluster, layer.role == LayerRole::Spark);
            frame_by_id.insert(layer.id.clone(), cleaned.clone());
            frame_by_idx.insert(li, cleaned);
        }

        // Pass 2: trail layers referencing current frame and history.
        for (li, layer) in spec.layers.iter().enumerate() {
            if layer.kind != LayerKind::Trail {
                continue;
            }
            let Some((u, span_start, span_end)) = timeline.layer_u(&layer.during, tick) else {
                continue;
            };
            let layer_seed = spec.seed ^ (li as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
            let raw = engines[li].render(
                layer,
                w as usize,
                h as usize,
                origin,
                tick,
                u,
                (span_start, span_end),
                layer_seed,
                &timeline,
                &frame_by_id,
                &history,
            );
            let mirrored = compose::apply_mirror(&raw, layer.mirror, anchor);
            let cleaned =
                compose::clean_layer(&mirrored, layer.min_cluster, layer.role == LayerRole::Spark);
            frame_by_id.insert(layer.id.clone(), cleaned.clone());
            frame_by_idx.insert(li, cleaned);
        }

        history.push(frame_by_id);
        layer_frames.push(frame_by_idx);
    }

    let rendered = composite_frames(spec, &timeline, w, h, anchor, &layer_frames, &order)?;
    Ok((rendered, timeline))
}

/// Render a `VfxSpec` and run all 22 craft checks.
pub fn audit_vfx(spec: &VfxSpec) -> Result<AuditReport, String> {
    let (rendered, timeline) = render_vfx(spec)?;
    Ok(run_audit(spec, &rendered, &timeline))
}

/// Build a `VfxSpec` into rendered frames + timeline + craft audit report.
pub fn build_vfx(spec: &VfxSpec) -> Result<VfxBuildResult, String> {
    let (rendered, timeline) = render_vfx(spec)?;
    let audit = run_audit(spec, &rendered, &timeline);
    Ok(VfxBuildResult {
        rendered,
        timeline,
        audit,
    })
}

/// Convenience helper: compile a `VfxSpec` directly into an `atelier_core::Document`.
pub fn vfx_to_document(spec: &VfxSpec) -> Result<Document, String> {
    let (rendered, _timeline) = render_vfx(spec)?;
    rendered.to_document()
}

/// Parse a `.vfx.json` string into a validated `VfxSpec`.
pub fn parse_vfx_json(json: &str) -> Result<VfxSpec, String> {
    let spec: VfxSpec =
        serde_json::from_str(json).map_err(|e| format!("invalid .vfx.json spec: {e}"))?;
    validate_spec(&spec)?;
    Ok(spec)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spec::{RampSpec, SdfKind, ShapeSpec};

    #[test]
    fn all_builtin_presets_pass_22_checks_with_zero_faults() {
        let mut failures = Vec::new();
        for name in list_presets() {
            let spec = preset_spec(name).unwrap_or_else(|e| panic!("preset {name}: {e}"));
            let res = build_vfx(&spec).unwrap_or_else(|e| panic!("build {name}: {e}"));
            assert_eq!(res.audit.metrics.checks_run, 22, "preset {name}");
            if !res.audit.faults.is_empty() || !res.audit.ok {
                failures.push(format!("{name}: {:?}", res.audit.faults));
            }
            let doc = res
                .rendered
                .to_document()
                .unwrap_or_else(|e| panic!("to_document {name}: {e}"));
            assert_eq!(doc.meta().frames.len(), res.rendered.frames_rgba.len());
            assert_eq!(doc.meta().palette.len(), res.rendered.palette.len());
            assert!(!doc.meta().tags.is_empty(), "preset {name} missing phase tags");
        }
        assert!(
            failures.is_empty(),
            "preset audit failures:\n{}",
            failures.join("\n")
        );
    }

    #[test]
    fn broken_specs_trigger_expected_audit_faults() {
        // 1. Non-monotonic ramp luminance
        let mut s = preset_spec("slash").unwrap();
        s.ramps.insert(
            "steel".into(),
            RampSpec::Explicit {
                colors: vec!["#ffffff".into(), "#111111".into(), "#888888".into()],
                kind: crate::spec::RampKind::Emissive,
            },
        );
        let r = audit_vfx(&s).unwrap();
        assert!(r.faults.iter().any(|f| f.check == "palette_monotonic"));

        // 2. Canvas edge clip
        let mut s = preset_spec("slash").unwrap();
        s.canvas = crate::spec::CanvasSpec::Size([24, 24]);
        let r = audit_vfx(&s).unwrap();
        assert!(r.faults.iter().any(|f| f.check == "clip"));

        // 3. Duration budget violation
        let mut s = preset_spec("slash").unwrap();
        s.phases[2].ticks = 30; // pushes slash way over 520 ms
        let r = audit_vfx(&s).unwrap();
        assert!(r.faults.iter().any(|f| f.check == "duration"));

        // 4. Contrast frame too dim
        let mut s = preset_spec("slash").unwrap();
        if let Some(flash) = s.layers.iter_mut().find(|l| l.id == "flash_core") {
            flash.value = crate::spec::KeyedF32::scalar(0.05);
            flash.ramp = "steel".into();
        }
        let r = audit_vfx(&s).unwrap();
        assert!(r.faults.iter().any(|f| f.check == "contrast_frame"));

        // 5. Loop seam jump (two disjoint phases in a loop so frame N and frame 0 don't overlap)
        let mut s = preset_spec("campfire").unwrap();
        s.phases = vec![
            crate::spec::PhaseSpec {
                name: "left".into(),
                ticks: 2,
                fast: false,
                events: vec![],
            },
            crate::spec::PhaseSpec {
                name: "right".into(),
                ticks: 2,
                fast: false,
                events: vec![],
            },
        ];
        s.order = vec!["left_blob".into(), "right_blob".into()];
        s.outputs.emissive.clear();
        s.layers = vec![
            crate::spec::LayerSpec {
                id: "left_blob".into(),
                kind: crate::spec::LayerKind::Shape,
                during: vec!["left".into()],
                ramp: "fire".into(),
                role: crate::spec::LayerRole::Body,
                tag: None,
                mirror: crate::spec::MirrorMode::None,
                min_cluster: 1,
                at: Some([-12.0, 0.0]),
                value: crate::spec::KeyedF32::scalar(1.0),
                value_mode: crate::spec::ValueMode::Flat,
                edge: 0.5,
                tail: 0.0,
                shape: Some(ShapeSpec {
                    sdf: SdfKind::Circle,
                    r: Some(crate::spec::KeyedF32::scalar(7.0)),
                    rx: None,
                    ry: None,
                    width: None,
                    height: None,
                    length: None,
                    from: None,
                    to: None,
                    peak: None,
                    sharp: None,
                    taper: None,
                    points: None,
                    inner: None,
                    rotate: None,
                    squash: None,
                    verts: None,
                    a: None,
                    b: None,
                }),
                mask: None,
                break_up: None,
                noise: None,
                radial_falloff: None,
                threshold: None,
                polar: false,
                flow: None,
                swirl: None,
                emit: None,
                velocity: None,
                drag: None,
                gravity: None,
                wind: None,
                life: None,
                stamp: None,
                value_over_life: None,
                bolt: None,
                trail: None,
                dither: false,
            },
            crate::spec::LayerSpec {
                id: "right_blob".into(),
                kind: crate::spec::LayerKind::Shape,
                during: vec!["right".into()],
                ramp: "fire".into(),
                role: crate::spec::LayerRole::Body,
                tag: None,
                mirror: crate::spec::MirrorMode::None,
                min_cluster: 1,
                at: Some([12.0, 0.0]),
                value: crate::spec::KeyedF32::scalar(1.0),
                value_mode: crate::spec::ValueMode::Flat,
                edge: 0.5,
                tail: 0.0,
                shape: Some(ShapeSpec {
                    sdf: SdfKind::Circle,
                    r: Some(crate::spec::KeyedF32::scalar(7.0)),
                    rx: None,
                    ry: None,
                    width: None,
                    height: None,
                    length: None,
                    from: None,
                    to: None,
                    peak: None,
                    sharp: None,
                    taper: None,
                    points: None,
                    inner: None,
                    rotate: None,
                    squash: None,
                    verts: None,
                    a: None,
                    b: None,
                }),
                mask: None,
                break_up: None,
                noise: None,
                radial_falloff: None,
                threshold: None,
                polar: false,
                flow: None,
                swirl: None,
                emit: None,
                velocity: None,
                drag: None,
                gravity: None,
                wind: None,
                life: None,
                stamp: None,
                value_over_life: None,
                bolt: None,
                trail: None,
                dither: false,
            },
        ];
        let r = audit_vfx(&s).unwrap();
        assert!(
            r.faults.iter().any(|f| f.check == "loop_seam"),
            "expected loop_seam fault, got: {:?}",
            r.faults
        );
    }

    #[test]
    fn to_document_preserves_durations_anchor_events_and_tags() {
        let spec = preset_spec("fire_slash").unwrap();
        let res = build_vfx(&spec).unwrap();
        let doc = res.rendered.to_document().unwrap();
        assert_eq!(doc.meta().w, 48);
        assert_eq!(doc.meta().h, 48);
        assert_eq!(doc.meta().frames.len(), 14);
        assert_eq!(doc.meta().frames[0].duration_ms, 33);
        let f0_game = doc.meta().frames[0].game.as_ref().unwrap();
        assert_eq!(f0_game.pivot, Some([24, 24]));
        assert!(f0_game.events.contains(&"slash_start".to_string()));
        let f1_game = doc.meta().frames[1].game.as_ref().unwrap();
        assert!(f1_game.events.contains(&"hit".to_string()));
        assert!(doc.meta().tags.iter().any(|t| t.name == "sweep"));
        assert!(doc.meta().tags.iter().any(|t| t.name == "dissipate"));
    }

    #[test]
    fn review_sheets_render_non_empty_images() {
        let spec = preset_spec("fire_slash").unwrap();
        let res = build_vfx(&spec).unwrap();
        let color = review::render_color_sheet(&res.rendered, 2, 7);
        let bg = review::render_bg_sheet(&res.rendered, 2, res.audit.metrics.peak_frame);
        let motion = review::render_motion_sheet(&res.rendered, 2, 7);
        let curve = review::render_curve_sheet(&res.rendered);
        assert!(color.width() > 0 && color.height() > 0);
        assert!(bg.width() > 0 && bg.height() > 0);
        assert!(motion.width() > 0 && motion.height() > 0);
        assert!(curve.width() > 0 && curve.height() > 0);
    }
}
