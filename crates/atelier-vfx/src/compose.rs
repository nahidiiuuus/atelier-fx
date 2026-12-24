//! Mirroring, small-island cleanup, hysteresis quantization, outline pass, and
//! conversion to first-class `atelier_core::Document`.

use std::collections::{BTreeMap, VecDeque};

use atelier_core::document::{Document, FrameGame, TagDirection};
use image::{Rgba, RgbaImage};

use crate::layers::LayerOut;
use crate::spec::{LayerRole, MirrorMode, OutlineSpec, Timeline, VfxSpec, parse_hex_rgb};

/// Hysteresis dead-band in ramp-step units preventing single-pixel A-B-A flicker.
pub const HYSTERESIS: f32 = 0.22;

/// Final rendered VFX animation across all frames, strictly palette-locked.
#[derive(Clone, Debug)]
pub struct RenderedVfx {
    pub name: String,
    pub w: u32,
    pub h: u32,
    pub anchor: [i32; 2],
    pub fps: u32,
    pub loop_anim: bool,
    pub palette: Vec<[u8; 3]>,
    pub frame_durations_ms: Vec<u32>,
    pub frames_rgba: Vec<RgbaImage>,
    pub frames_emissive: Vec<RgbaImage>,
    /// Per-frame palette index (`None` = transparent, `Some(i)` = `palette[i]`).
    pub frames_indexed: Vec<Vec<Option<usize>>>,
    /// Per-frame `(phase_name, events)` metadata.
    pub phase_names: Vec<String>,
    pub events: Vec<(usize, String)>,
    pub phase_tags: Vec<(String, usize, usize)>,
}

impl RenderedVfx {
    /// Convert rendered VFX into a full Atelier `Document` with locked palette,
    /// exact frame durations, anchor pivot, gameplay events, and phase tags.
    pub fn to_document(&self) -> Result<Document, String> {
        let mut doc = Document::new(&self.name, self.w, self.h);
        let pal_rgba: Vec<[u8; 4]> = self.palette.iter().map(|c| [c[0], c[1], c[2], 255]).collect();
        doc.set_palette(pal_rgba)?;

        if self.frames_rgba.len() > 1 {
            for i in 1..self.frames_rgba.len() {
                doc.add_frames(self.frame_durations_ms[i], None, 1)?;
            }
        }
        if !self.frame_durations_ms.is_empty() {
            doc.set_frame_duration(0, self.frame_durations_ms[0])?;
        }

        // Rename Layer 0 to `vfx` and copy frames.
        doc.rename_layer(0, "vfx".into())?;
        for (i, img) in self.frames_rgba.iter().enumerate() {
            doc.set_cel_image(0, i, 0, 0, img.clone())?;
            let frame_events: Vec<String> = self
                .events
                .iter()
                .filter(|(f, _)| *f == i)
                .map(|(_, e)| e.clone())
                .collect();
            let mut sockets = BTreeMap::new();
            sockets.insert("anchor".into(), self.anchor);
            let game = FrameGame {
                pivot: Some(self.anchor),
                sockets,
                boxes: BTreeMap::new(),
                events: frame_events,
            };
            doc.set_frame_game(i, game)?;
        }

        for (name, from, to) in &self.phase_tags {
            if *from <= *to && *to < self.frames_rgba.len() {
                doc.add_tag_with_loop(name, *from, *to, TagDirection::Forward, self.loop_anim)?;
            }
        }
        Ok(doc)
    }

    /// Build horizontal sprite-strip PNG image of all frames.
    pub fn sprite_strip(&self) -> RgbaImage {
        let count = self.frames_rgba.len().max(1) as u32;
        let mut strip = RgbaImage::from_pixel(self.w * count, self.h, Rgba([0, 0, 0, 0]));
        for (i, img) in self.frames_rgba.iter().enumerate() {
            image::imageops::overlay(&mut strip, img, i64::from(i as u32 * self.w), 0);
        }
        strip
    }

    /// Build horizontal emissive-mask sprite-strip PNG image.
    pub fn emissive_strip(&self) -> RgbaImage {
        let count = self.frames_emissive.len().max(1) as u32;
        let mut strip = RgbaImage::from_pixel(self.w * count, self.h, Rgba([0, 0, 0, 0]));
        for (i, img) in self.frames_emissive.iter().enumerate() {
            image::imageops::overlay(&mut strip, img, i64::from(i as u32 * self.w), 0);
        }
        strip
    }

    /// Sidecar JSON metadata matching SpriteFX / engine conventions.
    pub fn metadata_json(&self, image_name: &str) -> serde_json::Value {
        let frames: Vec<serde_json::Value> = self
            .frame_durations_ms
            .iter()
            .enumerate()
            .map(|(i, dur)| {
                serde_json::json!({
                    "x": i as u32 * self.w,
                    "y": 0,
                    "w": self.w,
                    "h": self.h,
                    "duration": dur,
                })
            })
            .collect();
        let tags: Vec<serde_json::Value> = self
            .phase_tags
            .iter()
            .map(|(n, f, t)| {
                serde_json::json!({
                    "name": n,
                    "from": f,
                    "to": t,
                    "direction": "forward"
                })
            })
            .collect();
        let events: Vec<serde_json::Value> = self
            .events
            .iter()
            .map(|(f, n)| serde_json::json!({ "frame": f, "name": n }))
            .collect();
        let palette: Vec<String> = self.palette.iter().map(|c| crate::spec::to_hex(*c)).collect();
        serde_json::json!({
            "image": image_name,
            "frame_size": [self.w, self.h],
            "anchor": self.anchor,
            "fps": self.fps,
            "loop": self.loop_anim,
            "frames": frames,
            "frameTags": tags,
            "events": events,
            "palette": palette,
        })
    }
}

pub fn apply_mirror(src: &LayerOut, mode: MirrorMode, origin: [i32; 2]) -> LayerOut {
    if mode == MirrorMode::None {
        return src.clone();
    }
    let mut out = src.clone();
    let w = src.w as i32;
    let h = src.h as i32;
    for y in 0..h {
        for x in 0..w {
            let idx = (y as usize) * src.w + (x as usize);
            if !src.coverage[idx] {
                continue;
            }
            let mx = 2 * origin[0] - x;
            let my = 2 * origin[1] - y;
            let val = src.value[idx];
            let spark = src.sparks[idx];
            if matches!(mode, MirrorMode::X | MirrorMode::Xy) {
                out.set(mx, y, val, spark);
            }
            if matches!(mode, MirrorMode::Y | MirrorMode::Xy) {
                out.set(x, my, val, spark);
            }
            if mode == MirrorMode::Xy {
                out.set(mx, my, val, spark);
            }
        }
    }
    out
}

/// Drop small isolated pixel islands (< `min_cluster`) unless marked as deliberate sparks.
pub fn clean_layer(src: &LayerOut, min_cluster: usize, preserve_sparks: bool) -> LayerOut {
    if min_cluster <= 1 {
        return src.clone();
    }
    let mut out = src.clone();
    let w = src.w;
    let h = src.h;
    let mut visited = vec![false; w * h];
    let mut queue = VecDeque::new();
    let mut comp = Vec::new();
    for sy in 0..h {
        for sx in 0..w {
            let start = sy * w + sx;
            if !src.coverage[start] || visited[start] {
                continue;
            }
            visited[start] = true;
            queue.clear();
            comp.clear();
            queue.push_back((sx, sy));
            let mut has_spark = false;
            while let Some((x, y)) = queue.pop_front() {
                let idx = y * w + x;
                comp.push(idx);
                if src.sparks[idx] {
                    has_spark = true;
                }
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
                        if src.coverage[nidx] && !visited[nidx] {
                            visited[nidx] = true;
                            queue.push_back((nx as usize, ny as usize));
                        }
                    }
                }
            }
            if comp.len() < min_cluster && !(preserve_sparks && has_spark) {
                for idx in &comp {
                    out.coverage[*idx] = false;
                    out.value[*idx] = 0.0;
                    out.sparks[*idx] = false;
                }
            }
        }
    }
    out
}

/// Quantize a continuous `[0, 1]` value onto `0..steps` using temporal hysteresis.
pub fn quantize_step(val: f32, steps: usize, prev: Option<usize>, hysteresis: f32) -> usize {
    if steps <= 1 {
        return 0;
    }
    let scaled = val.clamp(0.0, 1.0) * (steps - 1) as f32;
    let raw = scaled.round() as usize;
    if let Some(p) = prev {
        if (scaled - p as f32).abs() <= 0.5 + hysteresis {
            return p.min(steps - 1);
        }
    }
    raw.min(steps - 1)
}

/// Composite all quantized layers across frames with hysteresis and optional outline.
pub fn composite_frames(
    spec: &VfxSpec,
    timeline: &Timeline,
    w: u32,
    h: u32,
    anchor: [i32; 2],
    layer_frames: &[BTreeMap<usize, LayerOut>],
    order: &[usize],
) -> Result<RenderedVfx, String> {
    let mut palette: Vec<[u8; 3]> = Vec::new();
    let mut ramp_pal_indices: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    let mut register_color = |rgb: [u8; 3]| -> usize {
        if let Some(pos) = palette.iter().position(|c| *c == rgb) {
            pos
        } else {
            let pos = palette.len();
            palette.push(rgb);
            pos
        }
    };

    for (rname, rspec) in &spec.ramps {
        let cols = rspec.resolve_rgb()?;
        let indices: Vec<usize> = cols.into_iter().map(&mut register_color).collect();
        ramp_pal_indices.insert(rname.clone(), indices);
    }

    let outline_idx = spec
        .outline
        .as_ref()
        .map(|o| parse_hex_rgb(&o.color).map(&mut register_color))
        .transpose()?;
    let rim_idx = spec
        .outline
        .as_ref()
        .and_then(|o| o.rim_light.as_ref())
        .map(|c| parse_hex_rgb(c).map(&mut register_color))
        .transpose()?;

    let n_pix = (w as usize) * (h as usize);
    let n_frames = layer_frames.len();
    let passes = if timeline.loop_anim { 2 } else { 1 };
    let mut prev_layer_steps: BTreeMap<usize, Vec<Option<usize>>> = BTreeMap::new();
    let mut frames_indexed = vec![vec![None; n_pix]; n_frames];
    let mut frames_emissive_mask = vec![vec![false; n_pix]; n_frames];

    for pass in 0..passes {
        for (fi, lmap) in layer_frames.iter().enumerate() {
            let mut comp: Vec<Option<usize>> = vec![None; n_pix];
            let mut emissive_mask = vec![false; n_pix];
            for &li in order {
                let lspec = &spec.layers[li];
                let Some(lout) = lmap.get(&li) else {
                    prev_layer_steps.remove(&li);
                    continue;
                };
                let pal_map = &ramp_pal_indices[&lspec.ramp];
                let steps = pal_map.len();
                let is_emissive = spec.outputs.emissive.iter().any(|id| id == &lspec.id)
                    || matches!(lspec.role, LayerRole::Flash | LayerRole::Spark);
                let prev_buf = prev_layer_steps.entry(li).or_insert_with(|| vec![None; n_pix]);
                let mut next_buf = vec![None; n_pix];
                for p in 0..n_pix {
                    if !lout.coverage[p] {
                        continue;
                    }
                    let step = quantize_step(lout.value[p], steps, prev_buf[p], HYSTERESIS);
                    next_buf[p] = Some(step);
                    let pal_i = pal_map[step];
                    comp[p] = Some(pal_i);
                    if is_emissive {
                        emissive_mask[p] = true;
                    }
                }
                *prev_buf = next_buf;
            }
            if pass == passes - 1 {
                if let Some(oi) = outline_idx {
                    apply_outline(&mut comp, w as usize, h as usize, oi, rim_idx);
                }
                frames_indexed[fi] = comp;
                frames_emissive_mask[fi] = emissive_mask;
            }
        }
    }

    let mut frames_rgba = Vec::with_capacity(n_frames);
    let mut frames_emissive = Vec::with_capacity(n_frames);
    for fi in 0..n_frames {
        let mut rgba = RgbaImage::from_pixel(w, h, Rgba([0, 0, 0, 0]));
        let mut emis = RgbaImage::from_pixel(w, h, Rgba([0, 0, 0, 0]));
        for y in 0..h {
            for x in 0..w {
                let p = (y as usize) * (w as usize) + (x as usize);
                if let Some(ci) = frames_indexed[fi][p] {
                    let c = palette[ci];
                    let px = Rgba([c[0], c[1], c[2], 255]);
                    rgba.put_pixel(x, y, px);
                    if frames_emissive_mask[fi][p] {
                        emis.put_pixel(x, y, px);
                    }
                }
            }
        }
        frames_rgba.push(rgba);
        frames_emissive.push(emis);
    }

    let events: Vec<(usize, String)> = timeline
        .frames
        .iter()
        .flat_map(|f| f.events.iter().map(|e| (f.index, e.clone())))
        .collect();
    let phase_names: Vec<String> = timeline.frames.iter().map(|f| f.phase_name.clone()).collect();
    let phase_tags: Vec<(String, usize, usize)> = timeline
        .phases
        .iter()
        .map(|p| (p.name.clone(), p.start, p.end.saturating_sub(1)))
        .collect();
    let frame_durations_ms: Vec<u32> = timeline.frames.iter().map(|f| f.duration_ms).collect();

    Ok(RenderedVfx {
        name: spec.name.clone(),
        w,
        h,
        anchor,
        fps: timeline.fps,
        loop_anim: timeline.loop_anim,
        palette,
        frame_durations_ms,
        frames_rgba,
        frames_emissive,
        frames_indexed,
        phase_names,
        events,
        phase_tags,
    })
}

fn apply_outline(
    comp: &mut [Option<usize>],
    w: usize,
    h: usize,
    outline_idx: usize,
    rim_idx: Option<usize>,
) {
    let orig = comp.to_vec();
    for y in 0..h {
        for x in 0..w {
            let p = y * w + x;
            if orig[p].is_some() {
                continue;
            }
            let up = y > 0 && orig[(y - 1) * w + x].is_some();
            let down = y + 1 < h && orig[(y + 1) * w + x].is_some();
            let left = x > 0 && orig[y * w + (x - 1)].is_some();
            let right = x + 1 < w && orig[y * w + (x + 1)].is_some();
            if up || down || left || right {
                // If top-left facing rim light is specified, brighten bottom-right neighbors opposite light.
                comp[p] = if let Some(ri) = rim_idx && (down || right) && !(up || left) {
                    Some(ri)
                } else {
                    Some(outline_idx)
                };
            }
        }
    }
}

/// Convenience helper for outline spec unused warnings check.
#[allow(dead_code)]
fn _keep_outline_spec(_: &OutlineSpec) {}
