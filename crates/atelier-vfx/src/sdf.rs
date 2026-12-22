//! Signed distance fields (SDFs) for crisp 4×4 supersampled pixel-art VFX shapes.

use std::f32::consts::{PI, TAU};

use crate::spec::{SdfKind, ShapeSpec};

/// Wrap angle difference into `[-π, π]`.
#[inline]
fn wrap_pi(a: f32) -> f32 {
    (a + PI).rem_euclid(TAU) - PI
}

/// Normalize angle difference along `[a0, a1]` (supports sweeps > 360°).
fn sweep_param(ang_deg: f32, a0_deg: f32, a1_deg: f32) -> (f32, f32, f32) {
    let span = (a1_deg - a0_deg).max(0.001);
    let rel = (ang_deg - a0_deg).rem_euclid(360.0);
    if rel <= span {
        let s = (rel / span).clamp(0.0, 1.0);
        (s, 0.0, span)
    } else {
        // Distance in degrees to nearest endpoint.
        let d_end = rel - span;
        let d_start = 360.0 - rel;
        let out_deg = d_end.min(d_start);
        let s = if d_end < d_start { 1.0 } else { 0.0 };
        (s, out_deg, span)
    }
}

/// Thickness profile of a tapered crescent blade arc along `s` in `[0, 1]`.
pub fn crescent_thickness(s: f32, width: f32, peak: f32, sharp: f32) -> f32 {
    let p = peak.clamp(0.08, 0.92);
    let u = s.clamp(0.0, 1.0);
    let t = if u < p {
        u / p
    } else {
        (1.0 - u) / (1.0 - p)
    };
    width.max(0.0) * t.clamp(0.0, 1.0).powf(sharp.max(0.3))
}

fn rotate_pt(x: f32, y: f32, deg: f32) -> (f32, f32) {
    if deg.abs() < 1e-4 {
        return (x, y);
    }
    let rad = deg.to_radians();
    let (s, c) = rad.sin_cos();
    (x * c + y * s, -x * s + y * c)
}

fn eval_eval(opt: &Option<crate::spec::KeyedF32>, u: f32, default: f32) -> f32 {
    opt.as_ref().map_or(default, |k| k.eval(u))
}

/// Evaluate SDF distance (negative inside) and optional sweep coordinate `s` in `[0, 1]`.
pub fn shape_sdf(shape: &ShapeSpec, u: f32, x: f32, y: f32) -> (f32, f32) {
    let rot = eval_eval(&shape.rotate, u, 0.0);
    let squash = shape.squash.unwrap_or(1.0).clamp(0.15, 4.0);
    let (rx, ry) = rotate_pt(x, y, rot);
    let py = ry / squash;
    let px = rx;

    match shape.sdf {
        SdfKind::Circle => {
            let r = eval_eval(&shape.r, u, 8.0);
            let d = (px * px + py * py).sqrt() - r;
            let s = (1.0 - ((px * px + py * py).sqrt() / r.max(0.5))).clamp(0.0, 1.0);
            (d, s)
        }
        SdfKind::Ellipse => {
            let ex = eval_eval(&shape.rx, u, eval_eval(&shape.r, u, 8.0)).max(0.5);
            let ey = eval_eval(&shape.ry, u, eval_eval(&shape.r, u, 6.0)).max(0.5);
            let k = ((px / ex).powi(2) + (py / ey).powi(2)).sqrt();
            let d = (k - 1.0) * ex.min(ey);
            (d, (1.0 - k).clamp(0.0, 1.0))
        }
        SdfKind::Ring => {
            let r = eval_eval(&shape.r, u, 10.0);
            let w = eval_eval(&shape.width, u, 2.5).max(0.5);
            let dist = (px * px + py * py).sqrt();
            let d = (dist - r).abs() - w * 0.5;
            let s = (1.0 - (dist - r).abs() / (w * 0.5)).clamp(0.0, 1.0);
            (d, s)
        }
        SdfKind::Arc => {
            let r = eval_eval(&shape.r, u, 14.0).max(0.5);
            let w = eval_eval(&shape.width, u, 3.0).max(0.5);
            let a0 = eval_eval(&shape.from, u, 0.0);
            let a1 = eval_eval(&shape.to, u, 90.0);
            let taper = shape.taper.unwrap_or(0.0).clamp(0.0, 1.0);
            let ang_deg = py.atan2(px).to_degrees();
            let (s, out_deg, _span) = sweep_param(ang_deg, a0, a1);
            let local_w = w * (1.0 - taper * (1.0 - (s * PI).sin()));
            let rad_dist = (px * px + py * py).sqrt() - r;
            let arc_dist = out_deg.to_radians() * r;
            let d = (rad_dist * rad_dist + arc_dist * arc_dist).sqrt() - local_w * 0.5;
            (d, s)
        }
        SdfKind::Crescent => {
            let r = eval_eval(&shape.r, u, 15.0).max(0.5);
            let w = eval_eval(&shape.width, u, 6.0).max(0.5);
            let a0 = eval_eval(&shape.from, u, 210.0);
            let a1 = eval_eval(&shape.to, u, 360.0);
            let peak = shape.peak.unwrap_or(0.7);
            let sharp = shape.sharp.unwrap_or(1.3);
            let ang_deg = py.atan2(px).to_degrees();
            let (s, out_deg, _span) = sweep_param(ang_deg, a0, a1);
            if out_deg > 0.0 {
                let end_ang = if s < 0.5 { a0 } else { a1 }.to_radians();
                let (es, ec) = end_ang.sin_cos();
                let ex = ec * r;
                let ey = es * r;
                return (((px - ex).powi(2) + (py - ey).powi(2)).sqrt(), s);
            }
            let local_w = crescent_thickness(s, w, peak, sharp);
            let dist = (px * px + py * py).sqrt();
            // Outer edge stays anchored at `r`, inner edge carves inward by `local_w`.
            let outer = dist - r;
            let inner = (r - local_w) - dist;
            let d = outer.max(inner);
            (d, s)
        }
        SdfKind::Star => {
            let pts = shape.points.unwrap_or(4).clamp(3, 12) as f32;
            let r_out = eval_eval(&shape.r, u, 10.0).max(0.2);
            let inner = shape.inner.unwrap_or(0.25).clamp(0.05, 0.95);
            let r_in = r_out * inner;
            let sector = TAU / pts;
            let ang = py.atan2(px);
            let local = (ang + sector * 0.5).rem_euclid(sector) - sector * 0.5;
            let dist = (px * px + py * py).sqrt();
            let edge_r = lerp_star_radius(local.abs(), sector * 0.5, r_out, r_in);
            let d = (dist - edge_r) * 0.8;
            (d, (1.0 - dist / r_out).clamp(0.0, 1.0))
        }
        SdfKind::Box => {
            let hx = eval_eval(&shape.width, u, eval_eval(&shape.r, u, 8.0) * 2.0) * 0.5;
            let hy = eval_eval(&shape.height, u, hx * 2.0) * 0.5;
            let qx = px.abs() - hx;
            let qy = py.abs() - hy;
            let out = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
            let inside = qx.max(qy).min(0.0);
            let d = out + inside;
            let norm = ((px / hx.max(0.5)).abs().max((py / hy.max(0.5)).abs())).clamp(0.0, 1.0);
            (d, 1.0 - norm)
        }
        SdfKind::Beam => {
            let len = eval_eval(&shape.length, u, 28.0) * 0.5;
            let w = eval_eval(&shape.width, u, 6.0) * 0.5;
            let qx = px.abs() - len;
            let qy = py.abs() - w;
            let d = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0);
            (d, (1.0 - py.abs() / w.max(0.5)).clamp(0.0, 1.0))
        }
        SdfKind::Capsule => {
            let a = shape.a.unwrap_or([-6.0, 0.0]);
            let b = shape.b.unwrap_or([6.0, 0.0]);
            let r = eval_eval(&shape.r, u, 2.5);
            let (d, t) = segment_dist(px, py, a, b);
            (d - r, t)
        }
        SdfKind::Polygon => {
            let verts = shape.verts.as_deref().unwrap_or(&[]);
            if verts.len() < 3 {
                return (1e3, 0.0);
            }
            let d = polygon_sdf(px, py, verts);
            let max_r = verts
                .iter()
                .map(|v| (v[0] * v[0] + v[1] * v[1]).sqrt())
                .fold(1.0f32, f32::max);
            let s = (1.0 - (px * px + py * py).sqrt() / max_r).clamp(0.0, 1.0);
            (d, s)
        }
        SdfKind::Rays => {
            let count = shape.points.unwrap_or(8).clamp(2, 24) as f32;
            let len = eval_eval(&shape.length, u, eval_eval(&shape.r, u, 14.0)).max(1.0);
            let w = eval_eval(&shape.width, u, 2.0).max(0.4);
            let inner = shape.inner.unwrap_or(0.15) * len;
            let dist = (px * px + py * py).sqrt();
            let ang = py.atan2(px);
            let sector = TAU / count;
            let rel = wrap_pi((ang + sector * 0.5).rem_euclid(sector) - sector * 0.5).abs();
            let perp = dist * rel.sin();
            let in_len = (inner - dist).max(dist - len);
            let d = (perp - w * 0.5).max(in_len);
            (d, (1.0 - dist / len).clamp(0.0, 1.0))
        }
        SdfKind::Heart => {
            let r = eval_eval(&shape.r, u, 8.0).max(1.0);
            let hx = (px / r).abs();
            let hy = 0.5 - py / r;
            let d_unit = if hy + hx > 1.0 {
                ((hx - 0.25).powi(2) + (hy - 0.75).powi(2)).sqrt() - std::f32::consts::SQRT_2 / 4.0
            } else {
                let d1 = hx * hx + (hy - 1.0).powi(2);
                let t = (0.5 * (hx + hy)).max(0.0);
                let d2 = (hx - t).powi(2) + (hy - t).powi(2);
                d1.min(d2).sqrt() * (hx - hy).signum()
            };
            let d = d_unit * r;
            (d, (1.0 - (px * px + py * py).sqrt() / r).clamp(0.0, 1.0))
        }
        SdfKind::Ripple => {
            let rx = eval_eval(&shape.rx, u, eval_eval(&shape.r, u, 12.0)).max(1.0);
            let ry = eval_eval(&shape.ry, u, rx * 0.45).max(1.0);
            let w = eval_eval(&shape.width, u, 2.0).max(0.5);
            let k = ((px / rx).powi(2) + (py / ry).powi(2)).sqrt();
            let d = ((k - 1.0) * rx.min(ry)).abs() - w * 0.5;
            (d, (1.0 - (k - 1.0).abs() * 4.0).clamp(0.0, 1.0))
        }
    }
}

fn lerp_star_radius(a: f32, half_sector: f32, r_out: f32, r_in: f32) -> f32 {
    let t = (a / half_sector.max(1e-4)).clamp(0.0, 1.0);
    // Linear segment in polar coordinates from (r_out, 0) to (r_in, half_sector).
    let (s, c) = half_sector.sin_cos();
    let x1 = r_in * c;
    let y1 = r_in * s;
    let dx = x1 - r_out;
    let dy = y1;
    let (sa, ca) = a.sin_cos();
    let denom = ca * dy - sa * dx;
    if denom.abs() < 1e-5 {
        return r_out + (r_in - r_out) * t;
    }
    let ray_t = (-r_out * dy) / (-denom);
    ray_t.clamp(r_in * 0.85, r_out * 1.05)
}

fn segment_dist(px: f32, py: f32, a: [f32; 2], b: [f32; 2]) -> (f32, f32) {
    let pax = px - a[0];
    let pay = py - a[1];
    let bax = b[0] - a[0];
    let bay = b[1] - a[1];
    let denom = (bax * bax + bay * bay).max(1e-6);
    let h = ((pax * bax + pay * bay) / denom).clamp(0.0, 1.0);
    let dx = pax - bax * h;
    let dy = pay - bay * h;
    ((dx * dx + dy * dy).sqrt(), h)
}

fn polygon_sdf(px: f32, py: f32, verts: &[[f32; 2]]) -> f32 {
    let mut d = (px - verts[0][0]).powi(2) + (py - verts[0][1]).powi(2);
    let mut s = 1.0f32;
    let n = verts.len();
    for i in 0..n {
        let j = (i + n - 1) % n;
        let vi = verts[i];
        let vj = verts[j];
        let (dist, _) = segment_dist(px, py, vj, vi);
        d = d.min(dist * dist);
        let c1 = py >= vi[1];
        let c2 = py < vj[1];
        let c3 = (vj[0] - vi[0]) * (py - vi[1]) > (vj[1] - vi[1]) * (px - vi[0]);
        if (c1 && c2 && c3) || (!c1 && !c2 && !c3) {
            s = -s;
        }
    }
    s * d.sqrt()
}

/// Conservative radial extent for `canvas: "auto"` sizing.
pub fn shape_extent(shape: &ShapeSpec) -> f32 {
    let r = shape.r.as_ref().map_or(0.0, |k| k.max_value());
    let rx = shape.rx.as_ref().map_or(0.0, |k| k.max_value());
    let ry = shape.ry.as_ref().map_or(0.0, |k| k.max_value());
    let w = shape.width.as_ref().map_or(0.0, |k| k.max_value());
    let len = shape.length.as_ref().map_or(0.0, |k| k.max_value());
    let poly_r = shape
        .verts
        .as_deref()
        .unwrap_or(&[])
        .iter()
        .map(|v| (v[0] * v[0] + v[1] * v[1]).sqrt())
        .fold(0.0f32, f32::max);
    let cap_r = shape
        .a
        .iter()
        .chain(shape.b.iter())
        .map(|v| (v[0] * v[0] + v[1] * v[1]).sqrt() + r)
        .fold(0.0f32, f32::max);
    (r + w * 0.6).max(rx).max(ry).max(len * 0.6).max(poly_r).max(cap_r).max(4.0)
}
