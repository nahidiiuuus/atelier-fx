//! Consistency and integrity audit checks for rendered skeletal rigs.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::raster::RenderedRig;
use crate::spec::{RigSpec, locked_palette};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RigAuditItem {
    pub check: String,
    pub target: String,
    pub frame: Option<usize>,
    pub detail: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct RigAuditMetrics {
    pub frames: usize,
    pub animations: usize,
    pub bones: usize,
    pub off_palette_pixels: usize,
    pub soft_alpha_pixels: usize,
    pub max_volume_cv: f64,
    pub pivot_drift_px: i32,
    pub checks_run: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RigAuditReport {
    pub ok: bool,
    pub faults: Vec<RigAuditItem>,
    pub metrics: RigAuditMetrics,
}

/// Run deterministic consistency audits across all rendered rig animations.
pub fn audit_rig(spec: &RigSpec, rendered: &RenderedRig) -> RigAuditReport {
    let mut faults = Vec::new();
    let mut fail = |check: &str, target: &str, frame: Option<usize>, detail: String| {
        faults.push(RigAuditItem {
            check: check.into(),
            target: target.into(),
            frame,
            detail,
        });
    };

    // 1. cycle_check & missing_bone_refs
    if let Err(e) = crate::solver::topo_order(spec) {
        fail("cycle_check", &spec.name, None, e);
    }

    // 2. palette_locked & 3. no_soft_alpha
    let allowed: BTreeSet<[u8; 4]> = locked_palette(spec).unwrap_or_default().into_iter().collect();
    let mut off_palette = 0usize;
    let mut soft_alpha = 0usize;
    for (fi, img) in rendered.frames.iter().enumerate() {
        for px in img.pixels() {
            let a = px.0[3];
            if a == 0 {
                continue;
            }
            if a != 255 {
                soft_alpha += 1;
            } else if !allowed.contains(&px.0) {
                off_palette += 1;
            }
        }
        let _ = fi;
    }
    if off_palette > 0 {
        fail(
            "palette_locked",
            &spec.name,
            None,
            format!("{off_palette} opaque pixels outside locked rig palette"),
        );
    }
    if soft_alpha > 0 {
        fail(
            "no_soft_alpha",
            &spec.name,
            None,
            format!("{soft_alpha} semi-transparent pixels detected (must be 0 or 255)"),
        );
    }

    // 4. volume_cv per animation (checks silhouette pixel-count consistency).
    let mut max_volume_cv = 0.0f64;
    let mut areas_by_anim: BTreeMap<String, Vec<f64>> = BTreeMap::new();
    for (aname, from, to) in &rendered.tags {
        let mut areas = Vec::new();
        for fi in *from..=*to {
            if let Some(img) = rendered.frames.get(fi) {
                let c = img.pixels().filter(|p| p.0[3] > 0).count() as f64;
                areas.push(c);
            }
        }
        if areas.len() >= 2 {
            let mean = areas.iter().sum::<f64>() / areas.len() as f64;
            if mean > 0.0 {
                let var = areas.iter().map(|a| (a - mean).powi(2)).sum::<f64>() / areas.len() as f64;
                let cv = var.sqrt() / mean;
                max_volume_cv = max_volume_cv.max(cv);
                if cv > 0.30 {
                    fail(
                        "volume_cv",
                        aname,
                        None,
                        format!("silhouette volume CV {cv:.3} exceeds 0.30 consistency budget"),
                    );
                }
            }
        }
        areas_by_anim.insert(aname.clone(), areas);
    }

    // 5. pivot_drift — ground pivot should stay consistent across all frames.
    let mut pivot_drift_px = 0i32;
    if let Some(first_pivot) = rendered.pivots.first().copied() {
        for (fi, p) in rendered.pivots.iter().enumerate() {
            let d = (p[0] - first_pivot[0]).abs().max((p[1] - first_pivot[1]).abs());
            pivot_drift_px = pivot_drift_px.max(d);
            if d > 0 {
                fail(
                    "pivot_drift",
                    &spec.name,
                    Some(fi),
                    format!("ground pivot drifted by {d} px from frame 0"),
                );
            }
        }
    }

    // 6. loop_seam — looping animations should stay close in area & silhouette between last and first frame.
    for (aname, from, to) in &rendered.tags {
        if let Some(aspec) = spec.animations.get(aname)
            && aspec.loop_anim
            && *to > *from
            && let (Some(a), Some(b)) = (rendered.frames.get(*from), rendered.frames.get(*to))
        {
            let area_a = a.pixels().filter(|p| p.0[3] > 0).count().max(1);
            let diff = a
                .pixels()
                .zip(b.pixels())
                .filter(|(pa, pb)| pa != pb)
                .count();
            if (diff as f64 / area_a as f64) > 1.25 && diff > 40 {
                fail(
                    "loop_seam",
                    aname,
                    Some(*to),
                    format!("loop wrap differs by {diff} px vs base area {area_a}"),
                );
            }
        }
    }

    let _ = areas_by_anim;
    RigAuditReport {
        ok: faults.is_empty(),
        faults,
        metrics: RigAuditMetrics {
            frames: rendered.frames.len(),
            animations: rendered.tags.len(),
            bones: spec.bones.len(),
            off_palette_pixels: off_palette,
            soft_alpha_pixels: soft_alpha,
            max_volume_cv,
            pivot_drift_px,
            checks_run: 6,
        },
    }
}
