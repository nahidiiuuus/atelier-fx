//! Deterministic FK skeletal solver with cycle detection, eased keyframe
//! interpolation, secondary-motion lag, and rotated world-space socket inheritance.

use std::collections::BTreeMap;
use std::f64::consts::TAU;

use crate::spec::{AnimSpec, BoneSpec, KeyframeSpec, RigSpec};

/// Solved world-space transform for a single bone on a single frame.
#[derive(Clone, Debug)]
pub struct BonePose {
    pub id: String,
    pub part: Option<String>,
    pub world_pos: [f64; 2],
    pub world_angle_deg: f64,
    pub sx: f64,
    pub sy: f64,
    pub z: i32,
    pub sockets: BTreeMap<String, [f64; 2]>,
}

/// Solved pose for all bones on one animation frame.
#[derive(Clone, Debug)]
pub struct FramePose {
    pub frame: usize,
    pub bones: BTreeMap<String, BonePose>,
    pub sockets: BTreeMap<String, [i32; 2]>,
}

#[derive(Clone, Copy, Debug)]
struct LocalTransform {
    dx: f64,
    dy: f64,
    angle: f64,
    sx: f64,
    sy: f64,
    z: i32,
}

/// Return bone indices sorted parent-before-child; errors on cycles or missing parents.
pub fn topo_order(spec: &RigSpec) -> Result<Vec<usize>, String> {
    let n = spec.bones.len();
    let idx_map: BTreeMap<&str, usize> = spec
        .bones
        .iter()
        .enumerate()
        .map(|(i, b)| (b.id.as_str(), i))
        .collect();
    // 0 = unvisited, 1 = visiting, 2 = done
    let mut state = vec![0u8; n];
    let mut order = Vec::with_capacity(n);

    fn dfs(
        i: usize,
        bones: &[BoneSpec],
        idx_map: &BTreeMap<&str, usize>,
        state: &mut [u8],
        order: &mut Vec<usize>,
    ) -> Result<(), String> {
        match state[i] {
            2 => return Ok(()),
            1 => {
                return Err(format!(
                    "bone hierarchy cycle detected involving '{}'",
                    bones[i].id
                ));
            }
            _ => {}
        }
        state[i] = 1;
        if let Some(parent_id) = &bones[i].parent {
            let p_idx = idx_map
                .get(parent_id.as_str())
                .copied()
                .ok_or_else(|| format!("bone '{}' missing parent '{}'", bones[i].id, parent_id))?;
            dfs(p_idx, bones, idx_map, state, order)?;
        }
        state[i] = 2;
        order.push(i);
        Ok(())
    }

    for i in 0..n {
        if state[i] == 0 {
            dfs(i, &spec.bones, &idx_map, &mut state, &mut order)?;
        }
    }
    Ok(order)
}

fn rotate_2d(v: [f64; 2], angle_deg: f64) -> [f64; 2] {
    if angle_deg.abs() < 1e-9 {
        return v;
    }
    let rad = angle_deg.to_radians();
    let (s, c) = rad.sin_cos();
    [v[0] * c - v[1] * s, v[0] * s + v[1] * c]
}

fn eval_channel(
    kfs: &[&KeyframeSpec],
    frame: f64,
    total_frames: usize,
    loop_anim: bool,
    default_val: f64,
    extract: impl Fn(&KeyframeSpec) -> Option<f64>,
) -> f64 {
    let samples: Vec<(f64, f64, crate::spec::Ease)> = kfs
        .iter()
        .filter_map(|k| extract(k).map(|v| (k.frame, v, k.ease)))
        .collect();
    if samples.is_empty() {
        return default_val;
    }
    if samples.len() == 1 {
        return samples[0].1;
    }
    let n = total_frames.max(1) as f64;
    let f = if loop_anim { frame.rem_euclid(n) } else { frame };
    if !loop_anim {
        if f <= samples[0].0 {
            return samples[0].1;
        }
        let last = samples[samples.len() - 1];
        if f >= last.0 {
            return last.1;
        }
    }
    for w in samples.windows(2) {
        if f >= w[0].0 && f <= w[1].0 {
            let span = (w[1].0 - w[0].0).max(1e-6);
            let t = w[1].2.apply((f - w[0].0) / span);
            return w[0].1 + (w[1].1 - w[0].1) * t;
        }
    }
    // Wrap segment for looping clips: last keyframe -> first keyframe + total_frames
    let last = samples[samples.len() - 1];
    let first = samples[0];
    let wrapped_f = if f < first.0 { f + n } else { f };
    let span = ((first.0 + n) - last.0).max(1e-6);
    let t = first.2.apply((wrapped_f - last.0) / span);
    last.1 + (first.1 - last.1) * t
}

fn eval_z_channel(
    kfs: &[&KeyframeSpec],
    frame: f64,
    total_frames: usize,
    loop_anim: bool,
    default_z: i32,
) -> i32 {
    let samples: Vec<(f64, i32)> = kfs
        .iter()
        .filter_map(|k| k.z.map(|v| (k.frame, v)))
        .collect();
    if samples.is_empty() {
        return default_z;
    }
    let f = if loop_anim {
        frame.rem_euclid(total_frames.max(1) as f64)
    } else {
        frame
    };
    let mut active = samples[0].1;
    for (kf, z) in samples {
        if kf <= f {
            active = z;
        }
    }
    active
}

fn sample_bone_local(
    bone: &BoneSpec,
    anim: &AnimSpec,
    frame: f64,
) -> LocalTransform {
    let mut kfs: Vec<&KeyframeSpec> = anim
        .keyframes
        .iter()
        .filter(|k| k.bone == bone.id)
        .collect();
    kfs.sort_by(|a, b| a.frame.total_cmp(&b.frame));

    let dx = eval_channel(&kfs, frame, anim.frames, anim.loop_anim, 0.0, |k| k.dx);
    let dy = eval_channel(&kfs, frame, anim.frames, anim.loop_anim, 0.0, |k| k.dy);
    let angle = eval_channel(&kfs, frame, anim.frames, anim.loop_anim, 0.0, |k| k.angle);
    let sx = eval_channel(&kfs, frame, anim.frames, anim.loop_anim, 1.0, |k| k.sx).clamp(0.25, 4.0);
    let sy = eval_channel(&kfs, frame, anim.frames, anim.loop_anim, 1.0, |k| k.sy).clamp(0.25, 4.0);
    let z = eval_z_channel(&kfs, frame, anim.frames, anim.loop_anim, bone.z);
    LocalTransform {
        dx,
        dy,
        angle,
        sx,
        sy,
        z,
    }
}

/// Solve world-space FK transforms for every frame of `anim_name`.
pub fn solve_animation(spec: &RigSpec, anim_name: &str) -> Result<Vec<FramePose>, String> {
    let anim = spec
        .animations
        .get(anim_name)
        .ok_or_else(|| format!("unknown rig animation '{anim_name}'"))?;
    let order = topo_order(spec)?;
    let n_frames = anim.frames.max(1);
    let mut frames_out = Vec::with_capacity(n_frames);

    // Precompute base FK positions without secondary motion so lag velocity is deterministic.
    let mut base_poses: Vec<BTreeMap<String, BonePose>> = Vec::with_capacity(n_frames);
    for f in 0..n_frames {
        let mut map: BTreeMap<String, BonePose> = BTreeMap::new();
        for &bi in &order {
            let bone = &spec.bones[bi];
            let local = sample_bone_local(bone, anim, f as f64);
            let (world_pos, world_angle) = if let Some(pid) = &bone.parent {
                let p = &map[pid];
                let off = rotate_2d([bone.offset[0] + local.dx, bone.offset[1] + local.dy], p.world_angle_deg);
                ([p.world_pos[0] + off[0], p.world_pos[1] + off[1]], p.world_angle_deg + local.angle)
            } else {
                ([bone.offset[0] + local.dx, bone.offset[1] + local.dy], local.angle)
            };
            map.insert(
                bone.id.clone(),
                BonePose {
                    id: bone.id.clone(),
                    part: bone.part.clone(),
                    world_pos,
                    world_angle_deg: world_angle,
                    sx: local.sx,
                    sy: local.sy,
                    z: local.z,
                    sockets: BTreeMap::new(),
                },
            );
        }
        base_poses.push(map);
    }

    // Second pass: add deterministic secondary lag / sway and compute world sockets.
    for f in 0..n_frames {
        let mut map: BTreeMap<String, BonePose> = BTreeMap::new();
        let mut world_sockets = BTreeMap::new();
        for &bi in &order {
            let bone = &spec.bones[bi];
            let local = sample_bone_local(bone, anim, f as f64);

            let mut sec_angle = 0.0;
            if let Some(sec) = &bone.secondary {
                let lag = sec.lag_frames.round() as isize;
                let prev_idx = if anim.loop_anim {
                    ((f as isize) - lag.max(1)).rem_euclid(n_frames as isize) as usize
                } else {
                    (f as isize - lag.max(1)).max(0) as usize
                };
                if let Some(pid) = &bone.parent {
                    let cur_p = &base_poses[f][pid];
                    let prev_p = &base_poses[prev_idx][pid];
                    let vel_x = cur_p.world_pos[0] - prev_p.world_pos[0];
                    let vel_ang = cur_p.world_angle_deg - prev_p.world_angle_deg;
                    let damp = (1.0 - sec.damping.clamp(0.0, 0.95)).max(0.05);
                    let cyclic = if anim.loop_anim {
                        ((f as f64 / n_frames as f64) * TAU + sec.phase).sin()
                    } else {
                        ((f as f64 * 0.9) + sec.phase).sin()
                    };
                    sec_angle = (vel_x * -3.5 + vel_ang * -0.45) * damp
                        + cyclic * sec.sway_amp_deg * damp;
                } else {
                    let cyclic = ((f as f64 / n_frames as f64) * TAU + sec.phase).sin();
                    sec_angle = cyclic * sec.sway_amp_deg;
                }
            }

            let (world_pos, world_angle) = if let Some(pid) = &bone.parent {
                let p = &map[pid];
                let off = rotate_2d([bone.offset[0] + local.dx, bone.offset[1] + local.dy], p.world_angle_deg);
                (
                    [p.world_pos[0] + off[0], p.world_pos[1] + off[1]],
                    p.world_angle_deg + local.angle + sec_angle,
                )
            } else {
                (
                    [bone.offset[0] + local.dx, bone.offset[1] + local.dy],
                    local.angle + sec_angle,
                )
            };

            let mut bone_sockets = BTreeMap::new();
            for (sname, sloc) in &bone.sockets {
                let scaled = [sloc[0] * local.sx, sloc[1] * local.sy];
                let rot = rotate_2d(scaled, world_angle);
                let wp = [world_pos[0] + rot[0], world_pos[1] + rot[1]];
                bone_sockets.insert(sname.clone(), wp);
                world_sockets.insert(sname.clone(), [wp[0].round() as i32, wp[1].round() as i32]);
            }

            map.insert(
                bone.id.clone(),
                BonePose {
                    id: bone.id.clone(),
                    part: bone.part.clone(),
                    world_pos,
                    world_angle_deg: world_angle,
                    sx: local.sx,
                    sy: local.sy,
                    z: local.z,
                    sockets: bone_sockets,
                },
            );
        }
        frames_out.push(FramePose {
            frame: f,
            bones: map,
            sockets: world_sockets,
        });
    }

    Ok(frames_out)
}
