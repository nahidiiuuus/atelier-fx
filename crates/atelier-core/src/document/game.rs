//! Per-frame data in untrimmed source pixels. This data never changes raster output.
use std::collections::{BTreeMap, HashMap};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::Document;

#[derive(Serialize, Deserialize, JsonSchema, Default, Clone, Debug, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct FrameGame {
    /// Origin relative to the top left of the untrimmed sprite.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pivot: Option<[i32; 2]>,
    /// Named attachment points in source pixels.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub sockets: BTreeMap<String, [i32; 2]>,
    /// Axis-aligned collision rectangles [x, y, width, height].
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub boxes: BTreeMap<String, [i32; 4]>,
    /// Ordered event names fired on entry into this frame.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub events: Vec<String>,
}

/// Composition options for [`Document::attach_part_ex`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AttachOptions {
    /// Expand canvas and shift existing cels/metadata so overhanging part cels never clip.
    pub expand_canvas: bool,
    /// Optional 0-based base frame where the part starts playing (one-shot).
    pub start_frame: Option<usize>,
    /// Optional base frame event name that triggers the part (one-shot).
    pub on_event: Option<String>,
    /// Subdivide/extend base timeline from trigger frame so every part frame plays natively.
    pub sync_timeline: bool,
    /// Layer opacity (0..=255).
    pub opacity: u8,
    /// Layer compositing blend mode.
    pub blend: crate::raster::Blend,
}

impl Default for AttachOptions {
    fn default() -> Self {
        Self {
            expand_canvas: false,
            start_frame: None,
            on_event: None,
            sync_timeline: false,
            opacity: 255,
            blend: crate::raster::Blend::Normal,
        }
    }
}

impl FrameGame {
    pub(super) fn validate(&self) -> Result<(), String> {
        if self.sockets.len() + self.boxes.len() + self.events.len() > 32 {
            return Err("at most 32 sockets, boxes and events per frame".into());
        }
        for name in self
            .sockets
            .keys()
            .chain(self.boxes.keys())
            .chain(&self.events)
        {
            if name.trim().is_empty() || name.len() > 96 || name.chars().any(char::is_control) {
                return Err("game names must be 1..96 bytes without control characters".into());
            }
        }
        let points = self.pivot.iter().chain(self.sockets.values()).flatten();
        if points
            .chain(self.boxes.values().flatten())
            .any(|n| n.unsigned_abs() > 65536)
        {
            return Err("game coordinates must be within ±65536 pixels".into());
        }
        if self.boxes.values().any(|b| b[2] <= 0 || b[3] <= 0) {
            return Err("collision boxes require positive width and height".into());
        }
        Ok(())
    }

    pub(super) fn rescale(&mut self, up: bool, factor: i32) -> Result<(), String> {
        let scale = |n: i32| if up { n * factor } else { n.div_euclid(factor) };
        for point in self.pivot.iter_mut().chain(self.sockets.values_mut()) {
            *point = point.map(scale);
        }
        for b in self.boxes.values_mut() {
            // Round the far edges out so thin boxes survive reduction.
            let [x, y, w, h] = *b;
            *b = [
                scale(x),
                scale(y),
                -scale(-x - w) - scale(x),
                -scale(-y - h) - scale(y),
            ];
        }
        self.validate()
    }

    fn shift(&mut self, dx: i32, dy: i32) -> Result<(), String> {
        let add = |pt: &mut [i32; 2]| -> Result<(), String> {
            pt[0] = pt[0].checked_add(dx).ok_or("game shift overflow")?;
            pt[1] = pt[1].checked_add(dy).ok_or("game shift overflow")?;
            Ok(())
        };
        if let Some(pivot) = self.pivot.as_mut() {
            add(pivot)?;
        }
        for socket in self.sockets.values_mut() {
            add(socket)?;
        }
        for b in self.boxes.values_mut() {
            b[0] = b[0].checked_add(dx).ok_or("game shift overflow")?;
            b[1] = b[1].checked_add(dy).ok_or("game shift overflow")?;
        }
        self.validate()
    }
}

impl Document {
    /// Replace the entire game record. An empty record removes it.
    pub fn set_frame_game(&mut self, frame: usize, game: FrameGame) -> Result<(), String> {
        let target = self
            .meta
            .frames
            .get_mut(frame)
            .ok_or_else(|| format!("no frame {frame}"))?;
        game.validate()?;
        target.game = (game != FrameGame::default()).then(|| Box::new(game));
        Ok(())
    }

    /// Add an animated component as a new layer. Sample the selected part clip
    /// at the beginning of each base pose. Keep the base timeline and tags.
    pub fn attach_part(
        &mut self,
        part: &Self,
        tag: Option<&str>,
        socket: Option<&str>,
        offset: [i32; 2],
    ) -> Result<(), String> {
        self.attach_part_ex(part, tag, socket, offset, AttachOptions::default())
    }

    /// Extended part attachment supporting non-clipping canvas expansion,
    /// event/frame triggers, timeline subdivision sync, opacity, and blend mode.
    pub fn attach_part_ex(
        &mut self,
        part: &Self,
        tag: Option<&str>,
        socket: Option<&str>,
        offset: [i32; 2],
        opts: AttachOptions,
    ) -> Result<(), String> {
        if self.meta.layers.len() >= super::MAX_DOCUMENT_LAYERS {
            return Err("part exceeds layer limit".into());
        }
        let seq = part.play_sequence(tag)?;
        let mut total_part_ms = 0u64;
        let mut part_ends = Vec::with_capacity(seq.len());
        for &i in &seq {
            let delay = part.meta.frames[i].duration_ms;
            if delay == 0 {
                return Err(format!("part frame {i} must have a positive duration"));
            }
            total_part_ms += u64::from(delay);
            part_ends.push(total_part_ms);
        }
        if total_part_ms == 0 {
            return Err("part has no frames".into());
        }

        let one_shot = opts.on_event.is_some() || opts.start_frame.is_some() || opts.sync_timeline;
        let trigger = if let Some(ref ev) = opts.on_event {
            self.meta
                .frames
                .iter()
                .position(|f| {
                    f.game
                        .as_ref()
                        .is_some_and(|g| g.events.iter().any(|e| e == ev))
                })
                .ok_or_else(|| format!("missing event '{ev}' in base document"))?
        } else {
            let start = opts.start_frame.unwrap_or(0);
            if start >= self.meta.frames.len() {
                return Err(format!("start_frame {start} out of bounds"));
            }
            start
        };

        // Optional timeline sync: subdivide base frames starting at `trigger`
        // so every frame of `part` plays at its native duration without skips.
        if opts.sync_timeline && seq.len() > 1 {
            self.sync_timeline_for_part(trigger, &part_ends, total_part_ms)?;
        }

        let frames = self.meta.frames.len();
        let active_count = if one_shot {
            frames.saturating_sub(trigger)
        } else {
            frames
        };
        if self.cels.len() + active_count > super::MAX_DOCUMENT_CELS {
            return Err("part exceeds cel limit".into());
        }
        super::checked_cel_pixel_total(
            self.cels
                .values()
                .map(|(_, _, im)| (u64::from(im.width()), u64::from(im.height())))
                .chain(std::iter::repeat_n(
                    (u64::from(part.meta.w), u64::from(part.meta.h)),
                    active_count,
                )),
        )?;

        let mut elapsed = 0u64;
        let mut placements: Vec<(usize, usize, [i32; 2])> = Vec::with_capacity(active_count);
        for (i, frame) in self.meta.frames.iter().enumerate() {
            if one_shot && i < trigger {
                continue;
            }
            let current = if one_shot {
                if elapsed >= total_part_ms {
                    break;
                }
                elapsed
            } else {
                elapsed % total_part_ms
            };
            let index = seq[part_ends.partition_point(|end| *end <= current)];
            elapsed += u64::from(frame.duration_ms);
            let mut pos = offset;
            if let Some(name) = socket {
                let point = frame
                    .game
                    .as_ref()
                    .and_then(|g| g.sockets.get(name))
                    .ok_or_else(|| format!("missing socket '{name}' on frame {i}"))?;
                let pivot = part.meta.frames[index]
                    .game
                    .as_ref()
                    .and_then(|g| g.pivot)
                    .unwrap_or_default();
                for axis in 0..2 {
                    pos[axis] = offset[axis]
                        .checked_add(point[axis] - pivot[axis])
                        .ok_or("part position overflow")?;
                }
            }
            if pos.iter().any(|n| n.unsigned_abs() > 65536) {
                return Err("part position exceeds ±65536 pixels".into());
            }
            placements.push((i, index, pos));
        }

        // Expand canvas and shift all existing cels + FrameGame coordinates if requested.
        if opts.expand_canvas && !placements.is_empty() {
            let mut min_x = 0i32;
            let mut min_y = 0i32;
            let mut max_x = self.meta.w as i32;
            let mut max_y = self.meta.h as i32;
            let pw = part.meta.w as i32;
            let ph = part.meta.h as i32;
            for &(_, _, [px, py]) in &placements {
                min_x = min_x.min(px);
                min_y = min_y.min(py);
                max_x = max_x.max(px.checked_add(pw).ok_or("canvas expand overflow")?);
                max_y = max_y.max(py.checked_add(ph).ok_or("canvas expand overflow")?);
            }
            let new_w = (max_x - min_x) as u32;
            let new_h = (max_y - min_y) as u32;
            if new_w > super::MAX_DOCUMENT_DIMENSION || new_h > super::MAX_DOCUMENT_DIMENSION {
                return Err(format!(
                    "expanded canvas {new_w}x{new_h} exceeds MAX_DOCUMENT_DIMENSION"
                ));
            }
            let shift_x = (-min_x).max(0);
            let shift_y = (-min_y).max(0);
            if new_w != self.meta.w || new_h != self.meta.h || shift_x != 0 || shift_y != 0 {
                self.meta.w = new_w;
                self.meta.h = new_h;
                if shift_x != 0 || shift_y != 0 {
                    for (cx, cy, _) in self.cels.values_mut() {
                        *cx = cx.checked_add(shift_x).ok_or("cel shift overflow")?;
                        *cy = cy.checked_add(shift_y).ok_or("cel shift overflow")?;
                    }
                    self.mark_all_dirty();
                    for f in &mut self.meta.frames {
                        if let Some(g) = f.game.as_mut() {
                            g.shift(shift_x, shift_y)?;
                        }
                    }
                    for placement in &mut placements {
                        placement.2[0] += shift_x;
                        placement.2[1] += shift_y;
                    }
                }
            }
        }

        let layer = self.add_layer(Some(part.meta.name.clone()), opts.opacity, opts.blend);
        for (frame, index, [x, y]) in placements {
            self.set_cel(layer, frame, x, y, part.flatten(index))?;
        }
        Ok(())
    }

    fn sync_timeline_for_part(
        &mut self,
        trigger: usize,
        part_ends: &[u64],
        total_part_ms: u64,
    ) -> Result<(), String> {
        let orig_frames = &self.meta.frames;
        let orig_len = orig_frames.len();
        let mut base_ends = Vec::with_capacity(orig_len - trigger);
        let mut base_tail_ms = 0u64;
        for f in &orig_frames[trigger..] {
            base_tail_ms += u64::from(f.duration_ms.max(1));
            base_ends.push(base_tail_ms);
        }

        let mut boundaries: Vec<u64> = Vec::new();
        boundaries.push(0);
        for &e in part_ends {
            boundaries.push(e);
        }
        for &e in &base_ends {
            boundaries.push(e);
        }
        let max_t = total_part_ms.max(base_tail_ms);
        boundaries.push(max_t);
        boundaries.sort_unstable();
        boundaries.dedup();

        // Build schedule of (old_base_frame_idx, new_duration_ms, keep_events).
        let mut plan: Vec<(usize, u32, bool)> = Vec::with_capacity(trigger + boundaries.len());
        for i in 0..trigger {
            plan.push((i, orig_frames[i].duration_ms, true));
        }
        let mut seen_base = vec![false; orig_len];
        for w in boundaries.windows(2) {
            let (t0, t1) = (w[0], w[1]);
            if t1 <= t0 {
                continue;
            }
            let rel = base_ends.partition_point(|end| *end <= t0);
            let base_idx = trigger + rel.min(base_ends.len().saturating_sub(1));
            let keep_events = !seen_base[base_idx];
            seen_base[base_idx] = true;
            let dt = (t1 - t0).min(u64::from(u32::MAX)) as u32;
            plan.push((base_idx, dt, keep_events));
        }

        if plan.len() > super::MAX_DOCUMENT_FRAMES {
            return Err(format!(
                "synced timeline ({} frames) exceeds MAX_DOCUMENT_FRAMES",
                plan.len()
            ));
        }

        // Map old frame index -> (first_new_idx, last_new_idx) for tag remapping.
        let mut first_new = vec![None; orig_len];
        let mut last_new = vec![None; orig_len];
        let mut new_frames = Vec::with_capacity(plan.len());
        for (new_idx, &(old_idx, dur, keep_events)) in plan.iter().enumerate() {
            if first_new[old_idx].is_none() {
                first_new[old_idx] = Some(new_idx);
            }
            last_new[old_idx] = Some(new_idx);
            let mut meta = orig_frames[old_idx].clone();
            meta.duration_ms = dur;
            if !keep_events && let Some(g) = meta.game.as_mut() {
                g.events.clear();
                if **g == FrameGame::default() {
                    meta.game = None;
                }
            }
            new_frames.push(meta);
        }

        // Clone cels onto the subdivided timeline.
        let mut new_cels: HashMap<(usize, usize), (i32, i32, image::RgbaImage)> = HashMap::new();
        let n_layers = self.meta.layers.len();
        for (new_idx, &(old_idx, _, _)) in plan.iter().enumerate() {
            for layer in 0..n_layers {
                if let Some(cel) = self.cels.get(&(layer, old_idx)) {
                    new_cels.insert((layer, new_idx), cel.clone());
                }
            }
        }
        self.meta.frames = new_frames;
        self.cels = new_cels;
        self.mark_all_dirty();

        for tag in &mut self.meta.tags {
            if let Some(f) = first_new.get(tag.from).copied().flatten() {
                tag.from = f;
            }
            if let Some(t) = last_new.get(tag.to).copied().flatten() {
                tag.to = t;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgba, RgbaImage};

    #[test]
    fn attach_part_expand_canvas_preserves_pixels_and_shifts_game_metadata() {
        let mut base = Document::new("knight", 32, 32);
        base.set_cel(0, 0, 0, 0, RgbaImage::from_pixel(32, 32, Rgba([10, 20, 30, 255])))
            .unwrap();
        let mut sockets = BTreeMap::new();
        sockets.insert("blade_tip".into(), [28, 13]);
        let mut boxes = BTreeMap::new();
        boxes.insert("body".into(), [10, 8, 10, 19]);
        base.set_frame_game(
            0,
            FrameGame {
                pivot: Some([14, 26]),
                sockets,
                boxes,
                events: vec!["hit".into()],
            },
        )
        .unwrap();

        let mut fx = Document::new("slash", 48, 48);
        fx.set_cel(0, 0, 0, 0, RgbaImage::from_pixel(48, 48, Rgba([255, 100, 0, 255])))
            .unwrap();
        fx.set_frame_game(
            0,
            FrameGame {
                pivot: Some([24, 24]),
                ..Default::default()
            },
        )
        .unwrap();

        base.attach_part_ex(
            &fx,
            None,
            Some("blade_tip"),
            [0, 0],
            AttachOptions {
                expand_canvas: true,
                ..Default::default()
            },
        )
        .unwrap();

        // placement = [28 - 24, 13 - 24] = [4, -11]; bounds = [0..52, -11..37] => 52x48 shifted (0, 11)
        assert_eq!((base.meta().w, base.meta().h), (52, 48));
        let g = base.meta().frames[0].game.as_ref().unwrap();
        assert_eq!(g.pivot, Some([14, 37]));
        assert_eq!(g.sockets.get("blade_tip"), Some(&[28, 24]));
        assert_eq!(g.boxes.get("body"), Some(&[10, 19, 10, 19]));
        // Shifted base pixel lives at (0, 11); top-right corner of VFX lives at (51, 0).
        assert_eq!(base.get_pixel(0, 0, 0, 11).unwrap(), [10, 20, 30, 255]);
        assert_eq!(base.get_pixel(1, 0, 51, 0).unwrap(), [255, 100, 0, 255]);
    }

    #[test]
    fn attach_part_on_event_with_sync_timeline_keeps_all_part_frames() {
        let mut base = Document::new("hero", 16, 16);
        base.set_frame_duration(0, 100).unwrap();
        base.add_frames(100, None, 2).unwrap(); // 3 frames: 0, 1, 2
        base.set_frame_game(
            1,
            FrameGame {
                events: vec!["hit".into()],
                ..Default::default()
            },
        )
        .unwrap();

        let mut fx = Document::new("vfx", 16, 16);
        fx.set_frame_duration(0, 33).unwrap();
        fx.add_frames(33, None, 3).unwrap(); // 4 frames: 4 * 33 = 132ms
        for f in 0..4 {
            fx.set_cel(0, f, 0, 0, RgbaImage::from_pixel(4, 4, Rgba([255, f as u8 * 40, 0, 255])))
                .unwrap();
        }

        base.attach_part_ex(
            &fx,
            None,
            None,
            [2, 2],
            AttachOptions {
                on_event: Some("hit".into()),
                sync_timeline: true,
                ..Default::default()
            },
        )
        .unwrap();

        // Trigger at frame 1: part spans 0..33..66..99..132ms across base frames [1 (0..100), 2 (100..200)]
        // Sub-intervals: 33, 33, 33, 1, 32, 68 => frame 0 (100ms) + 6 sub-frames = 7 frames total
        assert_eq!(base.meta().frames.len(), 7);
        // Frame 0 must have no VFX pixel.
        assert_eq!(base.get_pixel(1, 0, 2, 2).unwrap(), [0, 0, 0, 0]);
        // Every part frame color must appear in order starting at frame 1.
        assert_eq!(base.get_pixel(1, 1, 2, 2).unwrap()[1], 0);
        assert_eq!(base.get_pixel(1, 2, 2, 2).unwrap()[1], 40);
        assert_eq!(base.get_pixel(1, 3, 2, 2).unwrap()[1], 80);
        assert_eq!(base.get_pixel(1, 4, 2, 2).unwrap()[1], 120);
        // Event "hit" should only appear once (on frame 1), not duplicated across splits.
        let hit_frames: Vec<usize> = base
            .meta()
            .frames
            .iter()
            .enumerate()
            .filter(|(_, f)| {
                f.game
                    .as_ref()
                    .is_some_and(|g| g.events.iter().any(|e| e == "hit"))
            })
            .map(|(i, _)| i)
            .collect();
        assert_eq!(hit_frames, vec![1]);
    }
}
