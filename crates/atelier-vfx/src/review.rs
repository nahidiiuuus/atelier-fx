//! Pure-Rust visual review sheet generators: `color.png`, `bg.png`, `motion.png`, `curve.png`.

use image::{Rgba, RgbaImage};

use crate::compose::RenderedVfx;
use crate::spec::oklab_l;

/// Grid of all frames scaled up `scale×` on neutral mid-light canvas.
pub fn render_color_sheet(vfx: &RenderedVfx, scale: u32, cols: usize) -> RgbaImage {
    let sc = scale.clamp(1, 8);
    let cols = cols.max(1).min(vfx.frames_rgba.len().max(1));
    let rows = vfx.frames_rgba.len().div_ceil(cols).max(1);
    let cw = vfx.w * sc;
    let ch = vfx.h * sc;
    let pad = 2u32;
    let out_w = (cols as u32) * (cw + pad) + pad;
    let out_h = (rows as u32) * (ch + pad) + pad;
    let mut sheet = RgbaImage::from_pixel(out_w, out_h, Rgba([160, 162, 170, 255]));
    for (i, frame) in vfx.frames_rgba.iter().enumerate() {
        let cx = (i % cols) as u32;
        let cy = (i / cols) as u32;
        let ox = pad + cx * (cw + pad);
        let oy = pad + cy * (ch + pad);
        fill_rect(&mut sheet, ox, oy, cw, ch, Rgba([220, 222, 228, 255]));
        let up = image::imageops::resize(frame, cw, ch, image::imageops::FilterType::Nearest);
        image::imageops::overlay(&mut sheet, &up, i64::from(ox), i64::from(oy));
    }
    sheet
}

/// Peak, mid, and tail frames composited on dark, mid, and light backgrounds.
pub fn render_bg_sheet(vfx: &RenderedVfx, scale: u32, peak_frame: usize) -> RgbaImage {
    let sc = scale.clamp(1, 8);
    let n = vfx.frames_rgba.len();
    let mid = ((peak_frame + n) / 2).min(n.saturating_sub(1));
    let tail = n.saturating_sub(2).max(peak_frame).min(n.saturating_sub(1));
    let picks = [peak_frame.min(n.saturating_sub(1)), mid, tail];
    let bgs = [
        Rgba([26, 22, 38, 255]),
        Rgba([122, 122, 122, 255]),
        Rgba([216, 210, 190, 255]),
    ];
    let cw = vfx.w * sc;
    let ch = vfx.h * sc;
    let pad = 2u32;
    let out_w = (picks.len() as u32) * (cw + pad) + pad;
    let out_h = (bgs.len() as u32) * (ch + pad) + pad;
    let mut sheet = RgbaImage::from_pixel(out_w, out_h, Rgba([96, 98, 108, 255]));
    for (ri, &bg) in bgs.iter().enumerate() {
        for (ci, &fi) in picks.iter().enumerate() {
            let ox = pad + (ci as u32) * (cw + pad);
            let oy = pad + (ri as u32) * (ch + pad);
            fill_rect(&mut sheet, ox, oy, cw, ch, bg);
            let up = image::imageops::resize(
                &vfx.frames_rgba[fi],
                cw,
                ch,
                image::imageops::FilterType::Nearest,
            );
            image::imageops::overlay(&mut sheet, &up, i64::from(ox), i64::from(oy));
        }
    }
    sheet
}

/// Onion-skin motion sheet showing previous frame ghost under each active frame.
pub fn render_motion_sheet(vfx: &RenderedVfx, scale: u32, cols: usize) -> RgbaImage {
    let sc = scale.clamp(1, 8);
    let cols = cols.max(1).min(vfx.frames_rgba.len().max(1));
    let rows = vfx.frames_rgba.len().div_ceil(cols).max(1);
    let cw = vfx.w * sc;
    let ch = vfx.h * sc;
    let pad = 2u32;
    let out_w = (cols as u32) * (cw + pad) + pad;
    let out_h = (rows as u32) * (ch + pad) + pad;
    let mut sheet = RgbaImage::from_pixel(out_w, out_h, Rgba([160, 162, 170, 255]));
    for (i, frame) in vfx.frames_rgba.iter().enumerate() {
        let cx = (i % cols) as u32;
        let cy = (i / cols) as u32;
        let ox = pad + cx * (cw + pad);
        let oy = pad + cy * (ch + pad);
        fill_rect(&mut sheet, ox, oy, cw, ch, Rgba([224, 224, 232, 255]));
        if i > 0 {
            let mut ghost = vfx.frames_rgba[i - 1].clone();
            for p in ghost.pixels_mut() {
                if p.0[3] > 0 {
                    p.0 = [p.0[0], p.0[1], p.0[2], 70];
                }
            }
            let up_g = image::imageops::resize(&ghost, cw, ch, image::imageops::FilterType::Nearest);
            image::imageops::overlay(&mut sheet, &up_g, i64::from(ox), i64::from(oy));
        }
        let up = image::imageops::resize(frame, cw, ch, image::imageops::FilterType::Nearest);
        image::imageops::overlay(&mut sheet, &up, i64::from(ox), i64::from(oy));
    }
    sheet
}

/// Pure-Rust diagnostic envelope plot: area coverage, mean OKLab lightness, and stacked colour histogram.
pub fn render_curve_sheet(vfx: &RenderedVfx) -> RgbaImage {
    let n = vfx.frames_rgba.len().max(1);
    let col_w = (420 / n as u32).clamp(14, 34);
    let pad = 20u32;
    let chart_h = 84u32;
    let out_w = pad * 2 + (n as u32) * col_w;
    let out_h = pad * 2 + chart_h * 3 + 24;
    let mut img = RgbaImage::from_pixel(out_w, out_h, Rgba([238, 234, 224, 255]));

    let areas: Vec<usize> = vfx
        .frames_rgba
        .iter()
        .map(|f| f.pixels().filter(|p| p.0[3] > 0).count())
        .collect();
    let max_area = areas.iter().copied().max().unwrap_or(1).max(1) as f32;

    let band_y = [pad, pad + chart_h + 12, pad + chart_h * 2 + 24];
    for &by in &band_y {
        fill_rect(&mut img, pad, by, (n as u32) * col_w, chart_h, Rgba([226, 222, 212, 255]));
    }
    // 0.85 flash reference line in lightness band.
    let flash_y = band_y[1] + ((1.0 - 0.85) * chart_h as f32) as u32;
    fill_rect(&mut img, pad, flash_y, (n as u32) * col_w, 1, Rgba([180, 70, 50, 255]));

    for (fi, frame) in vfx.frames_rgba.iter().enumerate() {
        let bx = pad + (fi as u32) * col_w + 1;
        let bw = col_w.saturating_sub(2).max(1);
        // Area bar
        let ah = ((areas[fi] as f32 / max_area) * (chart_h - 4) as f32).round() as u32;
        if ah > 0 {
            fill_rect(&mut img, bx, band_y[0] + chart_h - ah, bw, ah, Rgba([92, 118, 168, 255]));
        }
        // Mean OKLab L bar
        let mut l_sum = 0.0f32;
        let mut counts = vec![0usize; vfx.palette.len()];
        for px in frame.pixels() {
            if px.0[3] > 0 {
                let rgb = [px.0[0], px.0[1], px.0[2]];
                l_sum += oklab_l(rgb);
                if let Some(pos) = vfx.palette.iter().position(|c| *c == rgb) {
                    counts[pos] += 1;
                }
            }
        }
        let mean_l = if areas[fi] > 0 { l_sum / areas[fi] as f32 } else { 0.0 };
        let lh = (mean_l * (chart_h - 4) as f32).round() as u32;
        let lv = (mean_l * 240.0).clamp(30.0, 245.0) as u8;
        if lh > 0 {
            fill_rect(&mut img, bx, band_y[1] + chart_h - lh, bw, lh, Rgba([lv, lv, lv, 255]));
        }
        // Stacked colour bars
        let mut cy = band_y[2] + chart_h;
        for (ci, &cnt) in counts.iter().enumerate() {
            if cnt == 0 {
                continue;
            }
            let h_px = ((cnt as f32 / max_area) * (chart_h - 2) as f32).round().max(1.0) as u32;
            let top = cy.saturating_sub(h_px).max(band_y[2]);
            let c = vfx.palette[ci];
            fill_rect(&mut img, bx, top, bw, cy - top, Rgba([c[0], c[1], c[2], 255]));
            cy = top;
        }
    }
    img
}

fn fill_rect(img: &mut RgbaImage, x: u32, y: u32, w: u32, h: u32, color: Rgba<u8>) {
    let x1 = (x + w).min(img.width());
    let y1 = (y + h).min(img.height());
    for py in y.min(img.height())..y1 {
        for px in x.min(img.width())..x1 {
            img.put_pixel(px, py, color);
        }
    }
}
