//! Procedural layer engines: `shape`, `field`, `particles`, `bolt`, and `trail`.

use std::collections::BTreeMap;
use std::f32::consts::TAU;

use crate::noise::{Rng, sample_noise};
use crate::sdf::shape_sdf;
use crate::spec::{
    AngleSpec, AreaKind, BoltSpec, CountSpec, EmitMode, ErodeKind, LayerKind, LayerSpec,
    NoiseKind, SpeedSpec, StampKind, Timeline,
};

/// Single-layer pixel output before quantization.
#[derive(Clone, Debug)]
pub struct LayerOut {
    pub w: usize,
    pub h: usize,
    pub coverage: Vec<bool>,
    pub value: Vec<f32>,
    pub sparks: Vec<bool>,
}

impl LayerOut {
    pub fn empty(w: usize, h: usize) -> Self {
        let n = w * h;
        Self {
            w,
            h,
            coverage: vec![false; n],
            value: vec![0.0; n],
            sparks: vec![false; n],
        }
    }

    #[inline]
    pub fn set(&mut self, x: i32, y: i32, val: f32, spark: bool) {
        if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 {
            return;
        }
        let idx = (y as usize) * self.w + (x as usize);
        let v = val.clamp(0.0, 1.0);
        if !self.coverage[idx] || v >= self.value[idx] {
            self.coverage[idx] = true;
            self.value[idx] = v;
        }
        if spark {
            self.sparks[idx] = true;
        }
    }
}

/// Pre-simulated particle trajectory for deterministic frame evaluation.
#[derive(Clone, Debug)]
pub struct ParticleState {
    spawn_tick: usize,
    life: f32,
    positions: Vec<[f32; 2]>,
    velocities: Vec<[f32; 2]>,
}

pub enum LayerEngine {
    Shape,
    Field,
    Particles {
        items: Vec<ParticleState>,
    },
    Bolt,
    Trail {
        target: String,
        frames: usize,
        decay: f32,
    },
}

impl LayerEngine {
    pub fn build(spec: &LayerSpec, timeline: &Timeline, seed: u64) -> Self {
        match spec.kind {
            LayerKind::Shape => Self::Shape,
            LayerKind::Field => Self::Field,
            LayerKind::Bolt => Self::Bolt,
            LayerKind::Trail => {
                let t = spec.trail.as_ref();
                Self::Trail {
                    target: t.map(|x| x.target.clone()).unwrap_or_default(),
                    frames: t.map_or(3, |x| x.frames.clamp(1, 12)),
                    decay: t.map_or(0.55, |x| x.decay.clamp(0.05, 0.95)),
                }
            }
            LayerKind::Particles => {
                let items = simulate_particles(spec, timeline, seed);
                Self::Particles { items }
            }
        }
    }

    pub fn render(
        &self,
        spec: &LayerSpec,
        w: usize,
        h: usize,
        origin: [f32; 2],
        tick: usize,
        u: f32,
        span: (usize, usize),
        layer_seed: u64,
        timeline: &Timeline,
        current_frame_others: &BTreeMap<String, LayerOut>,
        history: &[BTreeMap<String, LayerOut>],
    ) -> LayerOut {
        match self {
            Self::Shape => render_shape(spec, w, h, origin, u, layer_seed),
            Self::Field => render_field(spec, w, h, origin, tick, u, layer_seed, timeline),
            Self::Particles { items } => {
                render_particles(spec, items, w, h, origin, tick, span, layer_seed)
            }
            Self::Bolt => render_bolt(spec, w, h, origin, tick, u, layer_seed),
            Self::Trail {
                target,
                frames,
                decay,
            } => render_trail(
                target,
                *frames,
                *decay,
                w,
                h,
                current_frame_others,
                history,
            ),
        }
    }
}

fn render_shape(
    spec: &LayerSpec,
    w: usize,
    h: usize,
    origin: [f32; 2],
    u: f32,
    layer_seed: u64,
) -> LayerOut {
    let mut out = LayerOut::empty(w, h);
    let Some(shape) = spec.shape.as_ref() else {
        return out;
    };
    let at = spec.at.unwrap_or([0.0, 0.0]);
    let layer_val = spec.value.eval(u);
    let edge = spec.edge.clamp(0.0, 1.0);
    let tail = spec.tail.clamp(0.0, 0.99);
    let break_up = spec.break_up.as_ref();

    // 4x4 supersampling for crisp pixel-art coverage & organic curved edges.
    let sub_offsets = [-0.375f32, -0.125, 0.125, 0.375];
    for py in 0..h {
        for px in 0..w {
            let cx = px as f32 + 0.5 - origin[0] - at[0];
            let cy = py as f32 + 0.5 - origin[1] - at[1];
            let mut hits = 0u32;
            let mut sum_s = 0.0f32;
            let mut min_d = f32::INFINITY;
            for oy in sub_offsets {
                for ox in sub_offsets {
                    let (d, s) = shape_sdf(shape, u, cx + ox, cy + oy);
                    if d <= 0.0 {
                        hits += 1;
                        sum_s += s;
                    }
                    if d < min_d {
                        min_d = d;
                    }
                }
            }
            if hits < 6 {
                continue;
            }
            let s = sum_s / hits as f32;

            // Optional procedural break-up erosion (e.g. angular shatter on slash tail).
            if let Some(bu) = break_up
                && u >= bu.after
            {
                let progress = ((u - bu.after) / (1.0 - bu.after).max(1e-4)).clamp(0.0, 1.0);
                let erode_t = bu.ease.apply(progress) * bu.amount;
                let n = sample_noise(bu.noise, cx, cy, bu.scale, 2, layer_seed);
                let thresh = erode_t * (1.0 + bu.bias) - bu.bias * 0.5;
                if n < thresh {
                    continue;
                }
            }

            let raw_val = match spec.value_mode {
                crate::spec::ValueMode::Flat => layer_val,
                crate::spec::ValueMode::Radial => {
                    let core = (-min_d / 4.5).clamp(0.0, 1.0);
                    let base = edge + (1.0 - edge) * core.max(s * 0.85);
                    base * layer_val
                }
                crate::spec::ValueMode::Sweep => {
                    let sweep_t = ((s - tail) / (1.0 - tail).max(1e-4)).clamp(0.0, 1.0);
                    let rim = edge + (1.0 - edge) * sweep_t;
                    rim * layer_val
                }
            };
            let idx = py * w + px;
            out.coverage[idx] = true;
            out.value[idx] = raw_val.clamp(0.02, 1.0);
        }
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn render_field(
    spec: &LayerSpec,
    w: usize,
    h: usize,
    origin: [f32; 2],
    tick: usize,
    u: f32,
    layer_seed: u64,
    timeline: &Timeline,
) -> LayerOut {
    let mut out = LayerOut::empty(w, h);
    let at = spec.at.unwrap_or([0.0, 0.0]);
    let layer_val = spec.value.eval(u);
    let threshold = spec.threshold.as_ref().map_or(0.28, |k| k.eval(u));
    let falloff = spec.radial_falloff.unwrap_or(0.75);
    let flow = spec.flow.unwrap_or([0.0, -0.8]);
    let swirl = spec.swirl.unwrap_or(0.0);
    let noise = spec.noise.as_ref();
    let kind = noise.map_or(NoiseKind::Fbm, |n| n.kind);
    let scale = noise.map_or(5.0, |n| n.scale);
    let speed = noise.map_or(0.18, |n| n.speed);
    let invert = noise.is_some_and(|n| n.invert);
    let octaves = noise.map_or(3, |n| n.octaves);

    let phase = if timeline.loop_anim && timeline.total_ticks > 0 {
        (tick as f32 / timeline.total_ticks as f32) * TAU
    } else {
        tick as f32 * speed * 1.4
    };
    let (loop_ox, loop_oy) = if timeline.loop_anim {
        (phase.cos() * 2.2 * scale.max(1.0) * speed * 4.0, phase.sin() * 2.2 * scale.max(1.0) * speed * 4.0)
    } else {
        (tick as f32 * flow[0] * speed * 6.0, tick as f32 * flow[1] * speed * 6.0)
    };

    for py in 0..h {
        for px in 0..w {
            let cx = px as f32 + 0.5 - origin[0] - at[0];
            let cy = py as f32 + 0.5 - origin[1] - at[1];

            let mask_val = if let Some(mask) = spec.mask.as_ref() {
                let up = if flow[1] <= -0.6 {
                    (-cy / 14.0).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let (d, s) = shape_sdf(mask, u, cx * (1.0 + up * 1.35), cy);
                if d > 0.5 {
                    continue;
                }
                let inside = (-d / 6.0).clamp(0.0, 1.0);
                // Keep fire hottest near base if flowing upward.
                let heat = if flow[1] < -0.2 {
                    let y_norm = ((cy + 12.0) / 22.0).clamp(0.0, 1.0);
                    (inside * (1.0 - falloff) + s * falloff * 0.75 + y_norm * 0.45 - up * 0.38)
                        .clamp(0.0, 1.2)
                } else {
                    (inside * (1.0 - falloff) + s * falloff + 0.25).clamp(0.0, 1.2)
                };
                heat
            } else {
                let r = (cx * cx + cy * cy).sqrt();
                (1.0 - r / (w.min(h) as f32 * 0.45)).clamp(0.0, 1.0)
            };

            let (sx, sy) = if spec.polar {
                let r = (cx * cx + cy * cy).sqrt();
                let ang = cy.atan2(cx) + swirl * r * 0.12 + if timeline.loop_anim { phase } else { tick as f32 * 0.25 };
                (ang.cos() * r + loop_ox * 0.35, ang.sin() * r + loop_oy * 0.35)
            } else {
                let rot_ang = swirl * (cx * cx + cy * cy).sqrt() * 0.06;
                let (rs, rc) = rot_ang.sin_cos();
                (
                    cx * rc - cy * rs + loop_ox,
                    cx * rs + cy * rc + loop_oy,
                )
            };

            let mut n = sample_noise(kind, sx, sy, scale, octaves, layer_seed);
            if invert {
                n = 1.0 - n;
            }
            let density = mask_val * 0.72 + n * 0.58 - threshold;
            if density <= 0.0 {
                continue;
            }
            let val = (density * 1.15 * layer_val).clamp(0.04, 1.0);
            let idx = py * w + px;
            out.coverage[idx] = true;
            out.value[idx] = val;
        }
    }
    out
}

fn simulate_particles(spec: &LayerSpec, timeline: &Timeline, seed: u64) -> Vec<ParticleState> {
    let mut rng = Rng::new(seed ^ 0xA1B2_C3D4_E5F6_0718);
    let Some(emit) = spec.emit.as_ref() else {
        return Vec::new();
    };
    let (start_tick, end_tick) = if spec.during.is_empty() {
        (0, timeline.total_ticks)
    } else {
        let mut s = usize::MAX;
        let mut e = 0usize;
        for p in &timeline.phases {
            if spec.during.iter().any(|n| n == &p.name) {
                s = s.min(p.start);
                e = e.max(p.end);
            }
        }
        if s >= e {
            return Vec::new();
        }
        (s, e)
    };

    let count = match &emit.count {
        CountSpec::Fixed(n) => *n,
        CountSpec::Range([lo, hi]) => rng.range_usize(*lo, *hi),
    }
    .min(256);
    let [life_lo, life_hi] = spec.life.unwrap_or([5.0, 9.0]);
    let drag = spec.drag.unwrap_or(0.05).clamp(0.0, 0.95);
    let gravity = spec.gravity.unwrap_or(0.0);
    let wind = spec.wind.unwrap_or([0.0, 0.0]);
    let area = &emit.from;
    let at = area.at.unwrap_or([0.0, 0.0]);
    let vel = spec.velocity.as_ref();

    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let spawn_tick = match emit.mode {
            EmitMode::Burst => start_tick,
            EmitMode::Stream => {
                if timeline.loop_anim {
                    start_tick + ((i * (end_tick - start_tick).max(1)) / count.max(1))
                } else {
                    let span = (end_tick - start_tick).max(1);
                    start_tick + (i * span) / (count * 2).max(1)
                }
            }
        };
        let (ox, oy) = match area.area {
            AreaKind::Point => (at[0], at[1]),
            AreaKind::Circle => {
                let r = area.r.unwrap_or(2.0) * rng.f32().sqrt();
                let a = rng.f32() * TAU;
                (at[0] + a.cos() * r, at[1] + a.sin() * r)
            }
            AreaKind::Ring => {
                let r = area.r.unwrap_or(6.0);
                let a = rng.f32() * TAU;
                (at[0] + a.cos() * r, at[1] + a.sin() * r)
            }
            AreaKind::Box => {
                let rx = area.rx.unwrap_or(area.r.unwrap_or(3.0));
                let ry = area.ry.unwrap_or(area.r.unwrap_or(3.0));
                (at[0] + rng.range_f32(-rx, rx), at[1] + rng.range_f32(-ry, ry))
            }
        };
        let speed = match vel.and_then(|v| v.speed.as_ref()) {
            Some(SpeedSpec::Fixed(s)) => *s,
            Some(SpeedSpec::Range([lo, hi])) => rng.range_f32(*lo, *hi),
            None => rng.range_f32(0.4, 1.4),
        };
        let spread = vel.and_then(|v| v.spread).unwrap_or(35.0);
        let base_ang = match vel.and_then(|v| v.angle.as_ref()) {
            Some(AngleSpec::Deg(d)) => *d,
            Some(AngleSpec::Dir(s)) if s == "out" => (oy - at[1]).atan2(ox - at[0]).to_degrees(),
            _ => -90.0,
        };
        let ang = (base_ang + rng.range_f32(-spread * 0.5, spread * 0.5)).to_radians();
        let mut vx = ang.cos() * speed;
        let mut vy = ang.sin() * speed;
        let mut px = ox;
        let mut py = oy;
        let life = rng.range_f32(life_lo, life_hi).max(2.0);
        let steps = (life.ceil() as usize) + 1;
        let mut positions = Vec::with_capacity(steps);
        let mut velocities = Vec::with_capacity(steps);
        for _ in 0..steps {
            positions.push([px, py]);
            velocities.push([vx, vy]);
            vx = vx * (1.0 - drag) + wind[0];
            vy = vy * (1.0 - drag) + gravity + wind[1];
            px += vx;
            py += vy;
        }
        out.push(ParticleState {
            spawn_tick,
            life,
            positions,
            velocities,
        });
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn render_particles(
    spec: &LayerSpec,
    items: &[ParticleState],
    w: usize,
    h: usize,
    origin: [f32; 2],
    tick: usize,
    span: (usize, usize),
    layer_seed: u64,
) -> LayerOut {
    let mut out = LayerOut::empty(w, h);
    let stamp = spec.stamp.as_ref();
    let kind = stamp.map_or(StampKind::Dot, |s| s.kind);
    let span_len = (span.1 - span.0).max(1);
    let is_spark_role = spec.role == crate::spec::LayerRole::Spark;

    for (idx, p) in items.iter().enumerate() {
        let age = if tick >= p.spawn_tick {
            (tick - p.spawn_tick) as f32
        } else if spec.emit.as_ref().is_some_and(|e| e.mode == EmitMode::Stream) {
            // Wrap for seamless looping streams.
            let wrapped = (tick + span_len).saturating_sub(p.spawn_tick);
            if (wrapped as f32) < p.life {
                wrapped as f32
            } else {
                continue;
            }
        } else {
            continue;
        };
        if age >= p.life {
            continue;
        }
        let age_i = (age as usize).min(p.positions.len() - 1);
        let u = (age / p.life.max(1.0)).clamp(0.0, 1.0);
        let pos = p.positions[age_i];
        let vel = p.velocities[age_i];
        let sx = (origin[0] + pos[0]).round() as i32;
        let sy = (origin[1] + pos[1]).round() as i32;
        let val = spec
            .value_over_life
            .as_ref()
            .map_or(1.0 - u * 0.7, |k| k.eval(u));
        if val <= 0.01 {
            continue;
        }

        match kind {
            StampKind::Dot => {
                let sz = stamp
                    .and_then(|s| s.size.as_ref())
                    .map_or(1.0, |k| k.eval(u))
                    .round() as i32;
                let r = (sz / 2).max(0);
                for dy in -r..=r {
                    for dx in -r..=r {
                        if dx * dx + dy * dy <= r * r + r {
                            out.set(sx + dx, sy + dy, val, is_spark_role || sz <= 1);
                        }
                    }
                }
            }
            StampKind::Plus => {
                let arm = stamp
                    .and_then(|s| s.size.as_ref())
                    .map_or(1.5, |k| k.eval(u))
                    .round() as i32;
                let a = (arm / 2).max(0);
                out.set(sx, sy, val, is_spark_role);
                for d in 1..=a {
                    out.set(sx + d, sy, val * 0.9, is_spark_role);
                    out.set(sx - d, sy, val * 0.9, is_spark_role);
                    out.set(sx, sy + d, val * 0.9, is_spark_role);
                    out.set(sx, sy - d, val * 0.9, is_spark_role);
                }
            }
            StampKind::Streak => {
                let len = stamp
                    .and_then(|s| s.size.as_ref())
                    .map_or(2.5, |k| k.eval(u))
                    .round()
                    .max(1.0) as i32;
                let vlen = (vel[0] * vel[0] + vel[1] * vel[1]).sqrt().max(1e-4);
                let dx = vel[0] / vlen;
                let dy = vel[1] / vlen;
                for s_i in 0..len {
                    let tx = (sx as f32 - dx * s_i as f32).round() as i32;
                    let ty = (sy as f32 - dy * s_i as f32).round() as i32;
                    let falloff = 1.0 - (s_i as f32 / len as f32) * 0.35;
                    out.set(tx, ty, val * falloff, true);
                }
            }
            StampKind::Puff => {
                let r = stamp
                    .and_then(|s| s.r.as_ref())
                    .map_or(3.0, |k| k.eval(u))
                    .max(1.0);
                let erode = stamp.and_then(|s| s.erode);
                let erode_ang = stamp.and_then(|s| s.erode_angle).unwrap_or(135.0).to_radians();
                let (es, ec) = erode_ang.sin_cos();
                let ir = r.ceil() as i32;
                for dy in -ir..=ir {
                    for dx in -ir..=ir {
                        let fx = dx as f32;
                        let fy = dy as f32;
                        let d = (fx * fx + fy * fy).sqrt();
                        if d > r {
                            continue;
                        }
                        if let Some(ek) = erode {
                            match ek {
                                ErodeKind::Crescent => {
                                    if d > r * (1.0 - u * 0.35) {
                                        continue;
                                    }
                                    let cx = fx - ec * r * 0.88;
                                    let cy = fy - es * r * 0.88;
                                    let cut_d = (cx * cx + cy * cy).sqrt();
                                    if u > 0.25 && cut_d < (u - 0.25) * r * 1.45 {
                                        continue;
                                    }
                                }
                                ErodeKind::Circle => {
                                    let n = sample_noise(
                                        NoiseKind::Value,
                                        fx + idx as f32 * 5.0,
                                        fy,
                                        2.5,
                                        1,
                                        layer_seed,
                                    );
                                    let eff_r = r * (1.0 - u * 0.85);
                                    if d + (n - 0.5) * r * 0.55 > eff_r {
                                        continue;
                                    }
                                }
                            }
                        }
                        let shade = (1.0 - (d / r) * 0.35) * val;
                        out.set(sx + dx, sy + dy, shade, false);
                    }
                }
            }
        }
    }
    out
}

fn render_bolt(
    spec: &LayerSpec,
    w: usize,
    h: usize,
    origin: [f32; 2],
    tick: usize,
    u: f32,
    layer_seed: u64,
) -> LayerOut {
    let mut out = LayerOut::empty(w, h);
    let Some(bolt) = spec.bolt.as_ref() else {
        return out;
    };
    let bucket = tick / bolt.reseed.max(1);
    let mut rng = Rng::new(layer_seed ^ (bucket as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
    let thick = bolt.thickness.eval(u).max(0.5);
    let val = spec.value.eval(u);
    draw_bolt_chain(&mut out, origin, bolt, bolt.from, bolt.to, thick, val, &mut rng, true);
    out
}

#[allow(clippy::too_many_arguments)]
fn draw_bolt_chain(
    out: &mut LayerOut,
    origin: [f32; 2],
    spec: &BoltSpec,
    from: [f32; 2],
    to: [f32; 2],
    thick: f32,
    val: f32,
    rng: &mut Rng,
    allow_branches: bool,
) {
    let segs = spec.segments.clamp(3, 24);
    let dx = to[0] - from[0];
    let dy = to[1] - from[1];
    let len = (dx * dx + dy * dy).sqrt().max(1.0);
    let nx = -dy / len;
    let ny = dx / len;
    let mut pts = Vec::with_capacity(segs + 1);
    for i in 0..=segs {
        let t = i as f32 / segs as f32;
        let disp = if i == 0 || i == segs {
            0.0
        } else {
            rng.range_f32(-spec.jitter, spec.jitter)
        };
        pts.push([from[0] + dx * t + nx * disp, from[1] + dy * t + ny * disp]);
    }
    for w_pair in pts.windows(2) {
        let a = w_pair[0];
        let b = w_pair[1];
        draw_thick_segment(out, origin, a, b, thick, val);
    }
    if allow_branches {
        for _ in 0..spec.branches.min(5) {
            let pick = 1 + (rng.next_u64() as usize) % (pts.len().saturating_sub(2).max(1));
            let p = pts[pick];
            let side = if rng.f32() < 0.5 { -1.0 } else { 1.0 };
            let b_ang = dy.atan2(dx) + side * rng.range_f32(0.45, 0.95);
            let b_len = len * rng.range_f32(0.25, 0.48);
            let b_to = [p[0] + b_ang.cos() * b_len, p[1] + b_ang.sin() * b_len];
            draw_bolt_chain(out, origin, spec, p, b_to, (thick * 0.6).max(0.5), val * 0.85, rng, false);
        }
    }
}

fn draw_thick_segment(
    out: &mut LayerOut,
    origin: [f32; 2],
    a: [f32; 2],
    b: [f32; 2],
    thick: f32,
    val: f32,
) {
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let steps = (dx.abs().max(dy.abs()) * 2.0).ceil().max(1.0) as i32;
    let r = (thick * 0.5).floor() as i32;
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let cx = (origin[0] + a[0] + dx * t).round() as i32;
        let cy = (origin[1] + a[1] + dy * t).round() as i32;
        for oy in -r..=r {
            for ox in -r..=r {
                let d = (ox * ox + oy * oy) as f32;
                if d <= (thick * 0.55).powi(2) {
                    let core = if d < 0.5 { 1.0 } else { 0.72 };
                    out.set(cx + ox, cy + oy, (val * core).clamp(0.1, 1.0), true);
                }
            }
        }
    }
}

fn render_trail(
    target: &str,
    frames_back: usize,
    decay: f32,
    w: usize,
    h: usize,
    current_others: &BTreeMap<String, LayerOut>,
    history: &[BTreeMap<String, LayerOut>],
) -> LayerOut {
    let mut out = LayerOut::empty(w, h);
    let mut weight = 1.0f32;
    if let Some(cur) = current_others.get(target) {
        blend_trail(&mut out, cur, weight);
    }
    for step in 1..=frames_back {
        weight *= decay;
        if let Some(prev_map) = history.len().checked_sub(step).and_then(|i| history.get(i))
            && let Some(prev) = prev_map.get(target)
        {
            blend_trail(&mut out, prev, weight);
        }
    }
    out
}

fn blend_trail(out: &mut LayerOut, src: &LayerOut, weight: f32) {
    for i in 0..out.coverage.len() {
        if src.coverage[i] {
            let v = src.value[i] * weight;
            if !out.coverage[i] || v > out.value[i] {
                out.coverage[i] = true;
                out.value[i] = v.clamp(0.05, 1.0);
            }
        }
    }
}
