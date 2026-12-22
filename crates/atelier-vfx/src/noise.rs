//! Deterministic SplitMix64 RNG and 2D/angular/Worley procedural noise.

use crate::spec::NoiseKind;

/// Fast, cross-platform deterministic PRNG (`SplitMix64`).
#[derive(Clone, Debug)]
pub struct Rng {
    state: u64,
}

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    pub fn layer_rng(base_seed: u64, layer_index: usize) -> Self {
        let mixed = base_seed
            .wrapping_mul(0x9E37_79B9_7F4A_7C15)
            .wrapping_add((layer_index as u64 + 1).wrapping_mul(0xBF58_476D_1CE4_E5B9));
        Self::new(mixed)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform float in `[0.0, 1.0)`.
    pub fn f32(&mut self) -> f32 {
        ((self.next_u64() >> 40) as f32) / ((1u64 << 24) as f32)
    }

    pub fn range_f32(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.f32()
    }

    pub fn range_usize(&mut self, lo: usize, hi: usize) -> usize {
        if hi <= lo {
            return lo;
        }
        lo + (self.next_u64() as usize) % (hi - lo + 1)
    }
}

#[inline]
fn hash2(ix: i32, iy: i32, seed: u64) -> f32 {
    let mut h = seed
        .wrapping_add((ix as u64).wrapping_mul(0x27D4_EB2F_1656_67C5))
        .wrapping_add((iy as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
    h = (h ^ (h >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h = (h ^ (h >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    h ^= h >> 31;
    ((h >> 40) as f32) / ((1u64 << 24) as f32)
}

#[inline]
fn smooth(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

/// Smooth 2D value noise in `[0.0, 1.0]`.
pub fn value_noise(x: f32, y: f32, seed: u64) -> f32 {
    let ix = x.floor() as i32;
    let iy = y.floor() as i32;
    let fx = smooth(x - ix as f32);
    let fy = smooth(y - iy as f32);
    let a = hash2(ix, iy, seed);
    let b = hash2(ix + 1, iy, seed);
    let c = hash2(ix, iy + 1, seed);
    let d = hash2(ix + 1, iy + 1, seed);
    let ab = a + (b - a) * fx;
    let cd = c + (d - c) * fx;
    ab + (cd - ab) * fy
}

/// Tileable/loop-periodic value noise with optional integer period in X and Y.
pub fn value_noise_periodic(x: f32, y: f32, px: i32, py: i32, seed: u64) -> f32 {
    let ix = x.floor() as i32;
    let iy = y.floor() as i32;
    let fx = smooth(x - ix as f32);
    let fy = smooth(y - iy as f32);
    let wx = |v: i32| if px > 0 { v.rem_euclid(px) } else { v };
    let wy = |v: i32| if py > 0 { v.rem_euclid(py) } else { v };
    let a = hash2(wx(ix), wy(iy), seed);
    let b = hash2(wx(ix + 1), wy(iy), seed);
    let c = hash2(wx(ix), wy(iy + 1), seed);
    let d = hash2(wx(ix + 1), wy(iy + 1), seed);
    let ab = a + (b - a) * fx;
    let cd = c + (d - c) * fx;
    ab + (cd - ab) * fy
}

/// Fractional Brownian Motion value noise in `[0.0, 1.0]`.
pub fn fbm(x: f32, y: f32, octaves: usize, seed: u64) -> f32 {
    let oct = octaves.clamp(1, 6);
    let mut sum = 0.0f32;
    let mut amp = 0.5f32;
    let mut norm = 0.0f32;
    let mut freq = 1.0f32;
    for i in 0..oct {
        sum += amp * value_noise(x * freq, y * freq, seed.wrapping_add(i as u64 * 101));
        norm += amp;
        amp *= 0.5;
        freq *= 2.0;
    }
    if norm > 0.0 { sum / norm } else { 0.0 }
}

/// Worley cellular distance noise in `[0.0, 1.0]`.
pub fn worley(x: f32, y: f32, seed: u64) -> f32 {
    let ix = x.floor() as i32;
    let iy = y.floor() as i32;
    let mut min_d2 = 9.0f32;
    for dy in -1..=1 {
        for dx in -1..=1 {
            let cx = ix + dx;
            let cy = iy + dy;
            let px = cx as f32 + hash2(cx, cy, seed);
            let py = cy as f32 + hash2(cx, cy, seed.wrapping_add(0x5555_AAAA));
            let ddx = x - px;
            let ddy = y - py;
            let d2 = ddx * ddx + ddy * ddy;
            if d2 < min_d2 {
                min_d2 = d2;
            }
        }
    }
    min_d2.sqrt().clamp(0.0, 1.0)
}

/// Angular noise periodic over `2π` radians, ideal for radial slash break-up.
pub fn angular_noise(x: f32, y: f32, scale: f32, seed: u64) -> f32 {
    let ang = y.atan2(x); // -pi..pi
    let s = scale.max(1.0);
    let u = ang.cos() * (s / std::f32::consts::TAU);
    let v = ang.sin() * (s / std::f32::consts::TAU);
    value_noise(u * 2.1 + 7.3, v * 2.1 - 4.1, seed)
}

/// Sample any configured `NoiseKind` in `[0.0, 1.0]`.
pub fn sample_noise(kind: NoiseKind, x: f32, y: f32, scale: f32, octaves: usize, seed: u64) -> f32 {
    let s = scale.max(0.5);
    match kind {
        NoiseKind::Value => value_noise(x / s, y / s, seed),
        NoiseKind::Fbm => fbm(x / s, y / s, octaves, seed),
        NoiseKind::Worley => worley(x / s, y / s, seed),
        NoiseKind::Angular => angular_noise(x, y, s, seed),
    }
}
