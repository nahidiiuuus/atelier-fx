//! Part rasterizer, RotSprite compositor, selective outline pass, and
//! conversion to `atelier_core::Document`.

use std::collections::{BTreeMap, BTreeSet};

use atelier_core::document::{Document, FrameGame, TagDirection, rotsprite_image};
use image::{Rgba, RgbaImage};

use crate::solver::solve_animation;
use crate::spec::{PartSpec, RigOutlineSpec, RigSpec, locked_palette, parse_hex_rgba, resolve_char_color};

/// Fully rendered multi-animation rig across all frames.
#[derive(Clone, Debug)]
pub struct RenderedRig {
    pub name: String,
    pub w: u32,
    pub h: u32,
    pub palette: Vec<[u8; 4]>,
    pub frames: Vec<RgbaImage>,
    pub frame_durations_ms: Vec<u32>,
    pub pivots: Vec<[i32; 2]>,
    pub sockets: Vec<BTreeMap<String, [i32; 2]>>,
    pub boxes: Vec<BTreeMap<String, [i32; 4]>>,
    pub events: Vec<Vec<String>>,
    pub tags: Vec<(String, usize, usize)>,
    /// Names of the tags whose animation does not loop.
    pub one_shot: BTreeSet<String>,
}

impl RenderedRig {
    /// Convert rendered rig into a single `atelier_core::Document` containing
    /// every animation tagged cleanly with exact durations, ground pivot,
    /// inherited world-space sockets, boxes, and frame events.
    pub fn to_document(&self) -> Result<Document, String> {
        let mut doc = Document::new(&self.name, self.w, self.h);
        doc.set_palette(self.palette.clone())?;
        if self.frames.len() > 1 {
            for i in 1..self.frames.len() {
                doc.add_frames(self.frame_durations_ms[i], None, 1)?;
            }
        }
        if !self.frame_durations_ms.is_empty() {
            doc.set_frame_duration(0, self.frame_durations_ms[0])?;
        }
        doc.rename_layer(0, "rig".into())?;

        for (i, img) in self.frames.iter().enumerate() {
            doc.set_cel_image(0, i, 0, 0, img.clone())?;
            let game = FrameGame {
                pivot: self.pivots.get(i).copied(),
                sockets: self.sockets.get(i).cloned().unwrap_or_default(),
                boxes: self.boxes.get(i).cloned().unwrap_or_default(),
                events: self.events.get(i).cloned().unwrap_or_default(),
            };
            doc.set_frame_game(i, game)?;
        }

        for (name, from, to) in &self.tags {
            if *from <= *to && *to < self.frames.len() {
                let looping = !self.one_shot.contains(name);
                doc.add_tag_with_loop(name, *from, *to, TagDirection::Forward, looping)?;
            }
        }
        Ok(doc)
    }

    /// Build a horizontal sprite-strip PNG of all rendered frames.
    pub fn sprite_strip(&self) -> RgbaImage {
        let count = self.frames.len().max(1) as u32;
        let mut strip = RgbaImage::from_pixel(self.w * count, self.h, Rgba([0, 0, 0, 0]));
        for (i, img) in self.frames.iter().enumerate() {
            image::imageops::overlay(&mut strip, img, i64::from(i as u32 * self.w), 0);
        }
        strip
    }
}

/// Rasterize one ASCII `PartSpec` into an RGBA image once.
pub fn rasterize_part(
    part: &PartSpec,
    palette: &BTreeMap<String, String>,
) -> Result<RgbaImage, String> {
    let h = part.rows.len() as u32;
    let w = part
        .rows
        .iter()
        .map(|r| r.chars().count() as u32)
        .max()
        .unwrap_or(0);
    if w == 0 || h == 0 {
        return Ok(RgbaImage::new(1, 1));
    }
    let mut img = RgbaImage::from_pixel(w, h, Rgba([0, 0, 0, 0]));
    for (y, row) in part.rows.iter().enumerate() {
        for (x, ch) in row.chars().enumerate() {
            if let Some(rgba) = resolve_char_color(ch, part.legend.as_ref(), palette)? {
                img.put_pixel(x as u32, y as u32, Rgba(rgba));
            }
        }
    }
    Ok(img)
}

/// Render all animations defined in `spec` deterministically via RotSprite.
pub fn render_rig(spec: &RigSpec) -> Result<RenderedRig, String> {
    let palette = locked_palette(spec)?;
    let mut part_imgs: BTreeMap<String, (RgbaImage, [f64; 2])> = BTreeMap::new();
    for (pname, pspec) in &spec.parts {
        let img = rasterize_part(pspec, &spec.palette)?;
        part_imgs.insert(pname.clone(), (img, pspec.pivot));
    }

    let ground_y = spec.ground_y.unwrap_or((spec.height as i32) - 2);
    let root_pivot = [(spec.width as i32) / 2, ground_y];

    let outline_cfg = if let Some(ol) = &spec.outline {
        let dark = parse_hex_rgba(&ol.color)?;
        let light = ol
            .light_color
            .as_deref()
            .map(parse_hex_rgba)
            .transpose()?;
        Some((dark, ol.selout, light, ol))
    } else {
        None
    };

    let mut frames = Vec::new();
    let mut frame_durations_ms = Vec::new();
    let mut pivots = Vec::new();
    let mut sockets = Vec::new();
    let mut boxes = Vec::new();
    let mut events = Vec::new();
    let mut tags = Vec::new();
    let mut one_shot = BTreeSet::new();

    for (aname, anim) in &spec.animations {
        let solved = solve_animation(spec, aname)?;
        let start_idx = frames.len();
        let dur_ms = anim
            .frame_ms
            .unwrap_or_else(|| (1000 / anim.fps.max(1)).max(16));

        for fp in &solved {
            let mut canvas = RgbaImage::from_pixel(spec.width, spec.height, Rgba([0, 0, 0, 0]));
            let mut draw_list: Vec<_> = fp.bones.values().collect();
            draw_list.sort_by_key(|b| (b.z, b.id.as_str()));

            for bp in draw_list {
                let Some(part_name) = &bp.part else {
                    continue;
                };
                let (src_img, part_pivot) = &part_imgs[part_name];
                let (rot_img, off_x, off_y) = rotsprite_image(
                    src_img,
                    bp.world_angle_deg,
                    bp.sx,
                    bp.sy,
                    *part_pivot,
                )?;
                let dst_x = bp.world_pos[0].round() as i32 + off_x;
                let dst_y = bp.world_pos[1].round() as i32 + off_y;
                blit_opaque(&mut canvas, &rot_img, dst_x, dst_y);
            }

            // Apply per-frame ASCII pixel overrides (blinks, glints, expressions).
            for ov in anim.overrides.iter().filter(|o| o.frame == fp.frame) {
                for (ry, row) in ov.rows.iter().enumerate() {
                    for (rx, ch) in row.chars().enumerate() {
                        let px = ov.x + rx as i32;
                        let py = ov.y + ry as i32;
                        if px < 0 || py < 0 || px >= spec.width as i32 || py >= spec.height as i32 {
                            continue;
                        }
                        if ch == '.' {
                            continue;
                        }
                        if ch == '_' {
                            canvas.put_pixel(px as u32, py as u32, Rgba([0, 0, 0, 0]));
                            continue;
                        }
                        if let Some(rgba) =
                            resolve_char_color(ch, ov.legend.as_ref(), &spec.palette)?
                        {
                            canvas.put_pixel(px as u32, py as u32, Rgba(rgba));
                        }
                    }
                }
            }

            // Optional unified silhouette outline (with selout lit-edge option).
            if let Some((dark, selout, light, _cfg)) = outline_cfg {
                apply_rig_outline(&mut canvas, dark, selout, light, spec.light_dir);
            }

            frames.push(canvas);
            frame_durations_ms.push(dur_ms);
            pivots.push(root_pivot);
            sockets.push(fp.sockets.clone());
            boxes.push(anim.boxes.clone());
            events.push(anim.events.get(&fp.frame).cloned().unwrap_or_default());
        }

        if !solved.is_empty() {
            tags.push((aname.clone(), start_idx, frames.len() - 1));
            if !anim.loop_anim {
                one_shot.insert(aname.clone());
            }
        }
    }

    Ok(RenderedRig {
        name: spec.name.clone(),
        w: spec.width,
        h: spec.height,
        palette,
        frames,
        frame_durations_ms,
        pivots,
        sockets,
        boxes,
        events,
        tags,
        one_shot,
    })
}

fn blit_opaque(dst: &mut RgbaImage, src: &RgbaImage, dst_x: i32, dst_y: i32) {
    let dw = dst.width() as i32;
    let dh = dst.height() as i32;
    for sy in 0..src.height() as i32 {
        let py = dst_y + sy;
        if py < 0 || py >= dh {
            continue;
        }
        for sx in 0..src.width() as i32 {
            let px = dst_x + sx;
            if px < 0 || px >= dw {
                continue;
            }
            let p = *src.get_pixel(sx as u32, sy as u32);
            if p.0[3] > 0 {
                dst.put_pixel(px as u32, py as u32, Rgba([p.0[0], p.0[1], p.0[2], 255]));
            }
        }
    }
}

fn apply_rig_outline(
    img: &mut RgbaImage,
    dark: [u8; 4],
    selout: bool,
    light_color: Option<[u8; 4]>,
    light_dir: [f32; 2],
) {
    let w = img.width() as i32;
    let h = img.height() as i32;
    let orig = img.clone();
    let _keep: fn(&RigOutlineSpec) = |_| {};
    let l_len = (light_dir[0] * light_dir[0] + light_dir[1] * light_dir[1]).sqrt().max(1e-4);
    let lx = light_dir[0] / l_len;
    let ly = light_dir[1] / l_len;

    for y in 0..h {
        for x in 0..w {
            if orig.get_pixel(x as u32, y as u32).0[3] > 0 {
                continue;
            }
            let mut nx = 0.0f32;
            let mut ny = 0.0f32;
            let mut touched = false;
            for (dx, dy) in [(0, -1), (0, 1), (-1, 0), (1, 0)] {
                let qx = x + dx;
                let qy = y + dy;
                if qx >= 0 && qy >= 0 && qx < w && qy < h && orig.get_pixel(qx as u32, qy as u32).0[3] > 0 {
                    touched = true;
                    // Outward normal points away from opaque neighbor.
                    nx -= dx as f32;
                    ny -= dy as f32;
                }
            }
            if touched {
                let chosen = if selout && let Some(lc) = light_color {
                    let dot = nx * lx + ny * ly;
                    if dot > 0.35 { lc } else { dark }
                } else {
                    dark
                };
                img.put_pixel(x as u32, y as u32, Rgba(chosen));
            }
        }
    }
}
