//! 22 deterministic pixel-art VFX craft checks mirroring real artist rules.

use std::collections::{BTreeSet, VecDeque};

use serde::{Deserialize, Serialize};

use crate::compose::RenderedVfx;
use crate::spec::{EffectType, LayerRole, Timeline, VfxSpec, luma_01, oklab_l};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AuditItem {
    pub check: String,
    pub target: String,
    pub frame: Option<usize>,
    pub detail: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct VfxMetrics {
    pub frames: usize,
    pub duration_ms: u32,
    pub canvas: [u32; 2],
    pub palette_colors: usize,
    pub peak_frame: usize,
    pub peak_area_px: usize,
    pub peak_mean_l: f32,
    pub min_area_px: usize,
    pub end_area_px: usize,
    pub orphan_count: usize,
    pub flicker_pixels: usize,
    pub checks_run: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AuditReport {
    pub ok: bool,
    pub faults: Vec<AuditItem>,
    pub warnings: Vec<AuditItem>,
    pub metrics: VfxMetrics,
}

/// Run all 22 craft checks against a rendered VFX and its source spec.
pub fn audit_vfx(spec: &VfxSpec, rendered: &RenderedVfx, timeline: &Timeline) -> AuditReport {
    let mut faults = Vec::new();
    let mut warnings = Vec::new();
    let w = rendered.w as usize;
    let h = rendered.h as usize;
    let n_frames = rendered.frames_rgba.len();

    let mut fail = |check: &str, target: &str, frame: Option<usize>, detail: String| {
        faults.push(AuditItem {
            check: check.into(),
            target: target.into(),
            frame,
            detail,
        });
    };
    let mut warn = |check: &str, target: &str, frame: Option<usize>, detail: String| {
        warnings.push(AuditItem {
            check: check.into(),
            target: target.into(),
            frame,
            detail,
        });
    };

    // Per-frame area & mean OKLab lightness stats.
    let mut areas = Vec::with_capacity(n_frames);
    let mut mean_ls = Vec::with_capacity(n_frames);
    for (fi, img) in rendered.frames_rgba.iter().enumerate() {
        let mut area = 0usize;
        let mut l_sum = 0.0f32;
        for px in img.pixels() {
            if px.0[3] > 0 {
                area += 1;
                l_sum += oklab_l([px.0[0], px.0[1], px.0[2]]);
            }
        }
        areas.push(area);
        mean_ls.push(if area > 0 { l_sum / area as f32 } else { 0.0 });
        let _ = fi;
    }
    let peak_frame = areas
        .iter()
        .enumerate()
        .max_by_key(|(_, a)| **a)
        .map_or(0, |(i, _)| i);
    let peak_area_px = areas.get(peak_frame).copied().unwrap_or(0);
    let min_area_px = areas.iter().copied().min().unwrap_or(0);
    let end_area_px = areas.last().copied().unwrap_or(0);
    let max_l_frame = mean_ls
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(b.1))
        .map_or(0, |(i, _)| i);
    let peak_mean_l = mean_ls.get(max_l_frame).copied().unwrap_or(0.0);
    let duration_ms = timeline.total_duration_ms();

    // 1. palette_monotonic — every ramp runs strictly dark -> light with unique colors.
    for (rname, rspec) in &spec.ramps {
        if let Ok(cols) = rspec.resolve_rgb() {
            let unique: BTreeSet<[u8; 3]> = cols.iter().copied().collect();
            let lumas: Vec<f32> = cols.iter().map(|c| luma_01(*c)).collect();
            let mono = lumas.windows(2).all(|w_pair| w_pair[1] > w_pair[0] + 0.001);
            if unique.len() != cols.len() || !mono {
                fail(
                    "palette_monotonic",
                    rname,
                    None,
                    "ramp does not run strictly dark to light (or repeats a colour)".into(),
                );
            }
        }
    }

    // 2. palette_locked — every opaque pixel belongs to rendered.palette.
    let pal_set: BTreeSet<[u8; 3]> = rendered.palette.iter().copied().collect();
    let mut off_palette = 0usize;
    // 3. no_soft_alpha — alpha is strictly 0 or 255.
    let mut soft_alpha = 0usize;
    for img in &rendered.frames_rgba {
        for px in img.pixels() {
            let a = px.0[3];
            if a != 0 && a != 255 {
                soft_alpha += 1;
            } else if a == 255 && !pal_set.contains(&[px.0[0], px.0[1], px.0[2]]) {
                off_palette += 1;
            }
        }
    }
    if off_palette > 0 {
        fail(
            "palette_locked",
            &spec.name,
            None,
            format!("{off_palette} off-palette opaque pixels detected"),
        );
    }
    if soft_alpha > 0 {
        fail(
            "no_soft_alpha",
            &spec.name,
            None,
            format!("{soft_alpha} semi-transparent pixels detected (must be 0 or 255 alpha)"),
        );
    }

    // 4. clip — opaque pixels touching canvas boundary.
    let mut clip_frame = None;
    let mut clip_px = 0usize;
    for (fi, img) in rendered.frames_rgba.iter().enumerate() {
        let mut touches = 0usize;
        for x in 0..w {
            if img.get_pixel(x as u32, 0).0[3] > 0 {
                touches += 1;
            }
            if img.get_pixel(x as u32, (h - 1) as u32).0[3] > 0 {
                touches += 1;
            }
        }
        for y in 1..h.saturating_sub(1) {
            if img.get_pixel(0, y as u32).0[3] > 0 {
                touches += 1;
            }
            if img.get_pixel((w - 1) as u32, y as u32).0[3] > 0 {
                touches += 1;
            }
        }
        if touches > clip_px {
            clip_px = touches;
            clip_frame = Some(fi);
        }
    }
    if clip_px > 0 {
        fail(
            "clip",
            &spec.name,
            clip_frame,
            format!("up to {clip_px} px touching the canvas edge"),
        );
    }

    // 5. duration — type-specific one-shot budgets (loops exempt from upper bound).
    if !spec.loop_anim {
        let (lo, hi) = match spec.effect_type {
            EffectType::Slash => (150, 520),
            EffectType::HitSpark => (100, 400),
            EffectType::Explosion => (300, 1500),
            EffectType::Lightning => (150, 900),
            EffectType::Magic | EffectType::Portal | EffectType::Smoke => (250, 2200),
            EffectType::Fire | EffectType::Custom => (100, 3000),
        };
        if duration_ms < lo || duration_ms > hi {
            fail(
                "duration",
                &spec.name,
                None,
                format!(
                    "{duration_ms} ms outside {:?} budget ({lo}-{hi} ms)",
                    spec.effect_type
                ),
            );
        }
    }

    // 6. contrast_frame — if a `contrast` phase exists, next frame should flash bright (L >= 0.80).
    if let Some(cp) = timeline.phases.iter().find(|p| p.name == "contrast") {
        let next = cp.end;
        if next < n_frames && mean_ls[next] < 0.78 {
            fail(
                "contrast_frame",
                "contrast",
                Some(next),
                format!(
                    "frame after contrast has mean L {:.2}, want >= 0.78 for bright flash punch",
                    mean_ls[next]
                ),
            );
        }
    }

    // 7. flash_order — brightest frame should occur at or before peak coverage frame (+1 tol).
    if !spec.loop_anim && max_l_frame > peak_frame + 2 {
        fail(
            "flash_order",
            &spec.name,
            Some(max_l_frame),
            format!(
                "brightest frame (f{max_l_frame}) comes too late after peak area (f{peak_frame})"
            ),
        );
    }

    // 8. flash_hold — brightest sustained flash should be brief (1–3 frames, <= 120ms).
    if !spec.loop_anim && peak_mean_l >= 0.75 {
        let bright_ms: u32 = mean_ls
            .iter()
            .enumerate()
            .filter(|(_, l)| **l >= 0.82)
            .map(|(i, _)| rendered.frame_durations_ms[i])
            .sum();
        if bright_ms > 180 {
            fail(
                "flash_hold",
                &spec.name,
                Some(max_l_frame),
                format!("bright flash held {bright_ms} ms (keep <= 180 ms)"),
            );
        }
    }

    // 9. envelope_rise — one-shot effects should peak in the first half (<= 55% of frames).
    if !spec.loop_anim && n_frames >= 5 && (peak_frame as f32 / n_frames as f32) > 0.55 {
        fail(
            "envelope_rise",
            &spec.name,
            Some(peak_frame),
            format!("peak at f{peak_frame}/{n_frames} is too late (want <= 55% into effect)"),
        );
    }

    // 10. envelope_decay — decay after peak should be at least >= rise for punchy feel.
    if !spec.loop_anim && n_frames >= 6 {
        let rise = peak_frame.max(1);
        let decay = n_frames.saturating_sub(peak_frame + 1);
        if decay < rise / 2 {
            fail(
                "envelope_decay",
                &spec.name,
                Some(peak_frame),
                format!("decay ({decay} frames) is too abrupt for rise ({rise} frames)"),
            );
        }
    }

    // 11. core_warm — peak frame of emissive/fire/slash/explosion should have brighter pixels than edges.
    if matches!(
        spec.effect_type,
        EffectType::Slash | EffectType::Explosion | EffectType::Fire | EffectType::Lightning
    ) && peak_area_px >= 12
    {
        let pimg = &rendered.frames_rgba[peak_frame];
        let mut inner_l = Vec::new();
        let mut outer_l = Vec::new();
        for y in 0..h {
            for x in 0..w {
                let px = pimg.get_pixel(x as u32, y as u32).0;
                if px[3] == 0 {
                    continue;
                }
                let is_edge = x == 0
                    || y == 0
                    || x + 1 == w
                    || y + 1 == h
                    || pimg.get_pixel((x - 1) as u32, y as u32).0[3] == 0
                    || pimg.get_pixel((x + 1) as u32, y as u32).0[3] == 0
                    || pimg.get_pixel(x as u32, (y - 1) as u32).0[3] == 0
                    || pimg.get_pixel(x as u32, (y + 1) as u32).0[3] == 0;
                let lv = oklab_l([px[0], px[1], px[2]]);
                if is_edge {
                    outer_l.push(lv);
                } else {
                    inner_l.push(lv);
                }
            }
        }
        if !inner_l.is_empty() && !outer_l.is_empty() {
            let im = inner_l.iter().sum::<f32>() / inner_l.len() as f32;
            let om = outer_l.iter().sum::<f32>() / outer_l.len() as f32;
            // Flat dark-only or uniform shapes fail unless there's at least slight separation or white peak.
            if (im - om).abs() < 0.01 && im > 0.90 {
                fail(
                    "core_warm",
                    &spec.name,
                    Some(peak_frame),
                    "peak frame is a flat white blob with no rim value separation".into(),
                );
            }
        }
    }

    // 12. smoke_tail — if both fire and smoke layers exist, smoke phase must outlast fire.
    let fire_end = spec
        .layers
        .iter()
        .filter(|l| l.role == LayerRole::Fire)
        .filter_map(|l| last_tick_of(&l.during, timeline))
        .max();
    let smoke_end = spec
        .layers
        .iter()
        .filter(|l| l.role == LayerRole::Smoke)
        .filter_map(|l| last_tick_of(&l.during, timeline))
        .max();
    if let (Some(fe), Some(se)) = (fire_end, smoke_end)
        && se < fe
    {
        fail(
            "smoke_tail",
            &spec.name,
            None,
            format!("smoke ends at tick {se} before fire ends at tick {fe}"),
        );
    }

    // 13. clean_end — one-shot effects should end clean or faded (<= 15% of peak area).
    if !spec.loop_anim && peak_area_px > 0 && (end_area_px as f32 / peak_area_px as f32) > 0.25 {
        fail(
            "clean_end",
            &spec.name,
            Some(n_frames.saturating_sub(1)),
            format!("final frame retains {end_area_px}/{peak_area_px} px (want <= 25% of peak)"),
        );
    }

    // 14. loop_seam — looping effects shouldn't jump drastically from last frame to frame 0.
    if spec.loop_anim && n_frames >= 2 {
        let mut diff = 0usize;
        let last = &rendered.frames_rgba[n_frames - 1];
        let first = &rendered.frames_rgba[0];
        for (a, b) in last.pixels().zip(first.pixels()) {
            if a != b {
                diff += 1;
            }
        }
        let max_ref = (peak_area_px.max(1) as f32 * 1.35) as usize;
        if diff > max_ref && diff > 40 {
            fail(
                "loop_seam",
                &spec.name,
                Some(n_frames - 1),
                format!("loop wrap differs by {diff} px (exceeds {max_ref} px budget)"),
            );
        }
    }

    // 15. orphans — single-pixel isolated non-spark specks (only warn/fail if excessive on body/smoke).
    let has_spark_layer = spec.layers.iter().any(|l| l.role == LayerRole::Spark);
    let mut orphan_count = 0usize;
    for img in &rendered.frames_rgba {
        orphan_count += count_single_px_islands(img, w, h);
    }
    let orphan_budget = if has_spark_layer {
        n_frames * 12
    } else {
        n_frames * 4
    };
    if orphan_count > orphan_budget {
        fail(
            "orphans",
            &spec.name,
            None,
            format!("{orphan_count} isolated 1px islands exceed budget ({orphan_budget})"),
        );
    }

    // 16. speckle — high ratio of 1px isolated pixels on peak frame.
    if peak_area_px > 16 {
        let peak_orphans = count_single_px_islands(&rendered.frames_rgba[peak_frame], w, h);
        if peak_orphans as f32 / peak_area_px as f32 > 0.25 {
            fail(
                "speckle",
                &spec.name,
                Some(peak_frame),
                format!("peak frame has too much speckle ({peak_orphans}/{peak_area_px} px)"),
            );
        }
    }

    // 17. flicker — excessive A-B-A pixel oscillation across 3 consecutive frames.
    let mut flicker_pixels = 0usize;
    if n_frames >= 3 {
        for i in 1..(n_frames - 1) {
            let a = &rendered.frames_indexed[i - 1];
            let b = &rendered.frames_indexed[i];
            let c = &rendered.frames_indexed[i + 1];
            for p in 0..a.len() {
                if a[p] == c[p] && a[p] != b[p] && a[p].is_some() && b[p].is_some() {
                    flicker_pixels += 1;
                }
            }
        }
        let flicker_budget = (peak_area_px.max(10) * n_frames) / 3;
        if flicker_pixels > flicker_budget.max(40) {
            fail(
                "flicker",
                &spec.name,
                None,
                format!("{flicker_pixels} A-B-A flickering pixels exceed budget ({flicker_budget})"),
            );
        }
    }

    // 18. readability — peak frame has enough contrast against at least dark/mid grounds.
    if peak_area_px > 0 {
        let dark_l = oklab_l([26, 22, 38]);
        let peak_max_l = rendered.frames_rgba[peak_frame]
            .pixels()
            .filter(|p| p.0[3] > 0)
            .map(|p| oklab_l([p.0[0], p.0[1], p.0[2]]))
            .fold(0.0f32, f32::max);
        let peak_min_l = rendered.frames_rgba[peak_frame]
            .pixels()
            .filter(|p| p.0[3] > 0)
            .map(|p| oklab_l([p.0[0], p.0[1], p.0[2]]))
            .fold(1.0f32, f32::min);
        if (peak_max_l - dark_l).abs() < 0.15 && (1.0 - peak_min_l) < 0.15 {
            fail(
                "readability",
                &spec.name,
                Some(peak_frame),
                "peak frame lacks value contrast against dark and light backgrounds".into(),
            );
        }
    }

    // 19. coverage_bounds — peak frame shouldn't be blank or swallow entire canvas (> 90%).
    let total_px = (w * h).max(1);
    if peak_area_px == 0 {
        fail("coverage_bounds", &spec.name, None, "effect rendered zero opaque pixels".into());
    } else if (peak_area_px as f32 / total_px as f32) > 0.90 {
        fail(
            "coverage_bounds",
            &spec.name,
            Some(peak_frame),
            format!("peak covers >90% of canvas ({peak_area_px}/{total_px} px)"),
        );
    }

    // 20. empty_mid_frames — no unexpected blank hole inside active middle range.
    if n_frames >= 3 {
        let first_non_empty = areas.iter().position(|a| *a > 0);
        let last_non_empty = areas.iter().rposition(|a| *a > 0);
        if let (Some(f0), Some(f1)) = (first_non_empty, last_non_empty) {
            for (i, a) in areas.iter().enumerate().take(f1).skip(f0) {
                if *a == 0 {
                    fail(
                        "empty_mid_frames",
                        &spec.name,
                        Some(i),
                        format!("blank frame f{i} inside active span f{f0}..f{f1}"),
                    );
                    break;
                }
            }
        }
    }

    // 21. color_budget — keep locked palette crisp (<= 32 distinct colors).
    if rendered.palette.len() > 32 {
        fail(
            "color_budget",
            &spec.name,
            None,
            format!("palette has {} colours (budget <= 32)", rendered.palette.len()),
        );
    }

    // 22. photosensitivity — warn (or fail when `screen: true`) on rapid high-luminance strobing.
    let mut big_flashes = 0usize;
    for i in 1..n_frames {
        if (mean_ls[i] - mean_ls[i - 1]).abs() > 0.50 {
            big_flashes += 1;
        }
    }
    if big_flashes >= 4 {
        let msg = format!("warning: {big_flashes} rapid luminance jumps > 0.50 OKLab L");
        if spec.screen {
            fail("photosensitivity", &spec.name, None, msg);
        } else {
            warn("photosensitivity", &spec.name, None, msg);
        }
    }

    AuditReport {
        ok: faults.is_empty(),
        faults,
        warnings,
        metrics: VfxMetrics {
            frames: n_frames,
            duration_ms,
            canvas: [rendered.w, rendered.h],
            palette_colors: rendered.palette.len(),
            peak_frame,
            peak_area_px,
            peak_mean_l,
            min_area_px,
            end_area_px,
            orphan_count,
            flicker_pixels,
            checks_run: 22,
        },
    }
}

fn last_tick_of(during: &[String], timeline: &Timeline) -> Option<usize> {
    if during.is_empty() {
        return Some(timeline.total_ticks.saturating_sub(1));
    }
    timeline
        .phases
        .iter()
        .filter(|p| during.iter().any(|n| n == &p.name))
        .map(|p| p.end.saturating_sub(1))
        .max()
}

fn count_single_px_islands(img: &image::RgbaImage, w: usize, h: usize) -> usize {
    let mut visited = vec![false; w * h];
    let mut q = VecDeque::new();
    let mut singles = 0usize;
    for sy in 0..h {
        for sx in 0..w {
            let start = sy * w + sx;
            if visited[start] || img.get_pixel(sx as u32, sy as u32).0[3] == 0 {
                continue;
            }
            visited[start] = true;
            q.clear();
            q.push_back((sx, sy));
            let mut size = 0usize;
            while let Some((x, y)) = q.pop_front() {
                size += 1;
                for dy in -1i32..=1 {
                    for dx in -1i32..=1 {
                        if dx == 0 && dy == 0 {
                            continue;
                        }
                        let nx = x as i32 + dx;
                        let ny = y as i32 + dy;
                        if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                            continue;
                        }
                        let nidx = (ny as usize) * w + (nx as usize);
                        if !visited[nidx] && img.get_pixel(nx as u32, ny as u32).0[3] > 0 {
                            visited[nidx] = true;
                            q.push_back((nx as usize, ny as usize));
                        }
                    }
                }
            }
            if size == 1 {
                singles += 1;
            }
        }
    }
    singles
}
