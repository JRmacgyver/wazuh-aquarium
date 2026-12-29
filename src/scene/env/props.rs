//! What stands in the backgrounds: giant kelp, the wreck, the temple, the vents of the deep sea.

use super::*;

/// A box. `half`: half its size along each axis of `xf`.
pub fn block(mb: &mut Mb, xf: Mat4, half: Vec3, col: [f32; 3], mat: f32) {
    let m = Mat3::from_mat4(xf);
    for (axis, sign) in [(0, 1.0f32), (0, -1.0), (1, 1.0), (1, -1.0), (2, 1.0), (2, -1.0)] {
        let mut n = Vec3::ZERO;
        n[axis] = sign;
        let mut u = Vec3::ZERO;
        u[(axis + 1) % 3] = 1.0;
        let v = n.cross(u);
        let normal = (m * n).normalize_or_zero();
        let c = |a: f32, b: f32| xf.transform_point3((n + u * a + v * b) * half);
        let q = [c(-1.0, -1.0), c(1.0, -1.0), c(1.0, 1.0), c(-1.0, 1.0)].map(|p| mb.v(p, normal, col, mat, [0.0; 4]));
        mb.quad(q[0], q[1], q[2], q[3]);
    }
}

fn at(x: f32, y: f32, z: f32) -> Mat4 {
    Mat4::from_translation(Vec3::new(x, y, z))
}

fn beam(mb: &mut Mb, xf: Mat4, a: Vec3, b: Vec3, r0: f32, r1: f32, col: [f32; 3], mat: f32) {
    let pts: Vec<Vec3> = (0..=4).map(|i| xf.transform_point3(a.lerp(b, i as f32 / 4.0))).collect();
    let radii: Vec<f32> = (0..=4).map(|i| lerp(r0, r1, i as f32 / 4.0)).collect();
    tube(mb, &pts, &radii, 9, &|t| mul3(col, 0.85 + 0.25 * (t * 9.0).sin().abs()), mat, &|_| [0.0; 4], true);
}

// --- Kelp forest --------------------------------------------------------------------

/// Tall kelp: a stem with long leaves, each carried by a small float.
pub fn giant_kelp(mb: &mut Mb, x: f32, z: f32, height: f32, seed: u64) {
    let mut rng = Rng::new(seed);
    let base = Vec3::new(x, floor_height(x, z) - 0.1, z);
    let lean = Vec3::new(rng.sym() * 0.1, 0.0, rng.sym() * 0.08);
    let (wav, phase, speed) = (rng.range(0.0, TAU), rng.range(0.0, TAU), rng.range(0.4, 0.62));
    let stem = |t: f32| base + Vec3::Y * height * t + lean * height * t * t + Vec3::new((t * 6.0 + wav).sin() * 0.22 * t, 0.0, (t * 4.5 + wav).cos() * 0.16 * t);
    let sway = |t: f32, extra: f32| [t * t * 1.35 + extra, phase, speed, 0.0];
    let path: Vec<Vec3> = (0..=16).map(|i| stem(i as f32 / 16.0)).collect();
    let (dark, light) = (hex(0x4a4a16), hex(0xa79a34));
    tube(mb, &path, &[0.075; 17], 5, &|t| mix3(dark, light, t), PLANT, &|t| sway(t, 0.0), true);
    let tone = rng.f32();
    let (low, high) = (mix3(hex(0x39501a), hex(0x4f5212), tone), mix3(hex(0xa8b23c), hex(0xd2b23a), tone));
    let n = (height * 2.9) as u32;
    for i in 0..n {
        let t = lerp(0.1, 1.0, (i as f32 + rng.f32() * 0.6) / n as f32).min(1.0);
        let root = stem(t);
        let a = i as f32 * 2.4 + wav;
        let out = Vec3::new(a.cos(), 0.0, a.sin());
        let len = rng.range(1.7, 2.9) * (0.65 + 0.35 * (t * PI).sin());
        let rise = rng.range(0.35, 0.8);
        let leaf: Vec<Vec3> = (0..=6)
            .map(|k| {
                let s = k as f32 / 6.0;
                root + out * len * s * (1.0 - 0.18 * s) + Vec3::Y * len * (rise * s - 0.75 * s * s)
            })
            .collect();
        let float = [root, root + out * 0.09 + Vec3::Y * 0.05, root + out * 0.2 + Vec3::Y * 0.09];
        tube(mb, &float, &[0.03, 0.11, 0.04], 5, &|_| mix3(low, high, 0.75), PLANT, &|_| sway(t, 0.0), true);
        let w = rng.range(0.3, 0.46);
        ribbon(
            mb,
            &leaf,
            &|s| w * (0.18 + (s * PI).sin().max(0.0).sqrt()) * (1.0 - 0.45 * s) * (1.0 + 0.12 * (s * 26.0).sin()),
            &|s| (Vec3::Y + out * (0.5 - s)).normalize(),
            &|s| mix3(low, high, 0.2 + 0.6 * t + 0.2 * s),
            &|s| sway(t, 0.22 * s * s),
        );
    }
}

pub fn urchin(mb: &mut Mb, x: f32, z: f32, r: f32, col: [f32; 3], seed: u64) {
    let mut rng = Rng::new(seed);
    let c = Vec3::new(x, floor_height(x, z) + r * 0.35, z);
    for _ in 0..90 {
        let mut d = rng.in_sphere().normalize_or_zero();
        d.y = d.y.abs() * 1.1 - 0.15;
        let d = d.normalize_or_zero();
        let len = r * rng.range(0.85, 1.25);
        tube(mb, &[c + d * r * 0.2, c + d * len], &[r * 0.085, r * 0.015], 4, &|t| mix3(mul3(col, 0.35), col, t), CORAL, &|_| [0.0; 4], false);
    }
}

// --- Shipwreck ----------------------------------------------------------------------

/// A point of the hull: `u` from stern (-1) to bow (1), `v` from keel (0) to rail (1).
fn hull(u: f32, v: f32, side: f32) -> Vec3 {
    let width = 2.35 * (1.0 - u.max(0.0).powf(2.6) * 0.97) * (1.0 - 0.35 * (-u).max(0.0).powi(3));
    let high = 3.0 + 1.3 * u.abs().powi(4) + 1.1 * smoothstep(-0.5, -0.62, u);
    let a = v * PI * 0.5;
    let rake = 1.3 * v * u.max(0.0).powi(3);
    Vec3::new(u * 8.5 + rake, high * (1.0 - a.cos()).powf(0.85) + 1.1 * (u - 0.55).max(0.0).powi(2) * (1.0 - v), side * width * a.sin().powf(0.62))
}

pub fn ship(mb: &mut Mb, obstacles: &mut Vec<Obstacle>, xf: Mat4) {
    let (wood, dark, moss) = (hex(0x7a5c3e), hex(0x3f3024), hex(0x5b6238));
    let (nu, nv) = (44u32, 15u32);
    for side in [-1.0f32, 1.0] {
        for i in 0..nu {
            for j in 0..nv {
                let (u0, u1) = (i as f32 / nu as f32 * 2.0 - 1.0, (i + 1) as f32 / nu as f32 * 2.0 - 1.0);
                let (v0, v1) = (j as f32 / nv as f32, (j + 1) as f32 / nv as f32);
                // Rotten holes, larger towards the middle of the side one can see.
                let rot = fbm2(u0 * 3.4 + side * 7.0 + 20.0, v0 * 3.0 + 9.0, 3, 61);
                let open = 0.615 - 0.1 * smoothstep(0.55, 0.1, (u0 - 0.12).abs()) * side.max(0.0);
                if v0 > 0.2 && rot > open {
                    continue;
                }
                let p = [hull(u0, v0, side), hull(u1, v0, side), hull(u1, v1, side), hull(u0, v1, side)].map(|p| xf.transform_point3(p));
                let mut n = (p[1] - p[0]).cross(p[3] - p[0]).normalize_or_zero();
                if n.dot(xf.transform_vector3(Vec3::new(0.0, -0.3, side))) < 0.0 {
                    n = -n;
                }
                let tone = hash2((i / 5) as i32 + if j % 2 == 0 { 3 } else { 0 }, j as i32, if side > 0.0 { 18 } else { 16 });
                let col = mul3(mix3(mix3(wood, dark, tone * 0.75), moss, smoothstep(0.45, 0.7, fbm2(u0 * 5.0, v0 * 5.0 + side, 3, 8)) * 0.7), 0.8 + 0.35 * tone);
                let q = p.map(|p| mb.v(p, n, col, WOOD, [0.0; 4]));
                mb.quad(q[0], q[1], q[2], q[3]);
            }
        }
        for k in 0..15 {
            let u = -0.93 + k as f32 * 0.125;
            let rib: Vec<Vec3> = (0..=9).map(|i| xf.transform_point3(hull(u, i as f32 / 9.0, side) * Vec3::new(1.0, 1.0, 0.95) + Vec3::Y * 0.06)).collect();
            tube(mb, &rib, &[0.1; 10], 6, &|t| mul3(dark, 1.0 + 0.4 * t), WOOD, &|_| [0.0; 4], true);
        }
        // Rail, broken in two places.
        for (a, b) in [(-0.98f32, -0.2f32), (0.02, 0.5), (0.6, 0.99)] {
            let rail: Vec<Vec3> = (0..=10).map(|i| xf.transform_point3(hull(lerp(a, b, i as f32 / 10.0), 1.0, side) + Vec3::Y * 0.05)).collect();
            tube(mb, &rail, &[0.11; 11], 6, &|_| mul3(wood, 0.9), WOOD, &|_| [0.0; 4], true);
        }
    }
    let keel: Vec<Vec3> = (0..=16).map(|i| xf.transform_point3(hull(i as f32 / 8.0 - 1.0, 0.0, 1.0) - Vec3::Y * 0.05)).collect();
    tube(mb, &keel, &[0.17; 17], 7, &|_| dark, WOOD, &|_| [0.0; 4], true);
    // What is left of the deck.
    for j in 0..11 {
        for i in 0..12 {
            let (u, z) = (i as f32 / 6.0 - 0.95, (j as f32 - 5.0) * 0.4);
            let edge = hull(u, 0.86, 1.0);
            if z.abs() > edge.z - 0.1 || hash2(i, j, 99) > 0.62 {
                continue;
            }
            let tilt = Mat4::from_rotation_z((hash2(i, j, 5) - 0.5) * 0.14);
            block(mb, xf * at(u * 8.5 + 0.7, edge.y - 0.1, z) * tilt, Vec3::new(0.7, 0.04, 0.18), mul3(mix3(wood, moss, hash2(i, j, 4) * 0.6), 0.85), WOOD);
        }
    }
    // Masts, a yard with torn canvas, ropes.
    let (foot, top) = (Vec3::new(1.2, 0.3, 0.0), Vec3::new(0.6, 9.6, 0.0));
    beam(mb, xf, foot, top, 0.24, 0.15, wood, WOOD);
    beam(mb, xf, Vec3::new(-4.6, 0.3, 0.0), Vec3::new(-5.0, 5.4, 0.1), 0.2, 0.17, wood, WOOD);
    beam(mb, xf, Vec3::new(8.3, 4.0, 0.0), Vec3::new(12.4, 6.0, 0.0), 0.17, 0.08, wood, WOOD);
    let (ya, yb) = (Vec3::new(0.55, 7.0, -3.0), Vec3::new(0.95, 7.9, 3.0));
    beam(mb, xf, ya, yb, 0.1, 0.1, wood, WOOD);
    let canvas = hex(0xb7ae90);
    for i in 0..48 {
        for j in 0..30 {
            let (a, d) = (i as f32 / 48.0, j as f32 / 30.0);
            let torn = 0.3 + 0.8 * fbm2(a * 7.0 + 2.0, 3.0, 4, 12);
            if d > torn || fbm2(a * 6.0, d * 5.0 + 4.0, 2, 71) > 0.68 {
                continue;
            }
            let p = |a: f32, d: f32| xf.transform_point3(ya.lerp(yb, a) + Vec3::new(0.35 * (d * 2.6).sin(), -3.3 * d, 0.0));
            let phase = 1.0 + a * 1.6;
            let q = [(a, d), (a + 1.0 / 48.0, d), (a + 1.0 / 48.0, d + 1.0 / 30.0), (a, d + 1.0 / 30.0)].map(|(a, d)| {
                mb.v(p(a, d), xf.transform_vector3(Vec3::X).normalize(), mul3(canvas, 0.6 + 0.4 * fbm2(a * 5.0, d * 5.0, 2, 3)), PLANT, [d * d * 0.35, phase, 0.8, 0.0])
            });
            mb.quad(q[0], q[1], q[2], q[3]);
        }
    }
    for (a, b) in [(top, hull(0.35, 1.0, 1.0)), (top, hull(0.35, 1.0, -1.0)), (top, hull(-0.25, 1.0, 1.0)), (top, hull(-0.25, 1.0, -1.0)), (top, Vec3::new(12.2, 5.9, 0.0)), (ya, hull(0.0, 1.0, -1.0))] {
        let rope: Vec<Vec3> = (0..=8).map(|i| { let t = i as f32 / 8.0; xf.transform_point3(a.lerp(b, t) - Vec3::Y * 0.7 * (t * PI).sin()) }).collect();
        tube(mb, &rope, &[0.026; 9], 4, &|_| hex(0x4d4632), WOOD, &|_| [0.0; 4], false);
    }
    for (u, y, r) in [(-0.85, 2.4, 2.9), (-0.5, 1.8, 2.7), (-0.15, 1.7, 2.7), (0.2, 1.7, 2.7), (0.55, 1.9, 2.5), (0.88, 2.8, 2.0)] {
        obstacles.push(Obstacle { pos: xf.transform_point3(Vec3::new(u * 8.5, y, 0.0)), r });
    }
}

pub fn barrel(mb: &mut Mb, x: f32, z: f32, turn: Mat4, lift: f32) {
    let xf = at(x, floor_height(x, z) + lift, z) * turn * at(0.0, -0.55, 0.0);
    let profile = [(0.0, 0.02), (0.33, 0.0), (0.37, 0.16), (0.42, 0.4), (0.44, 0.55), (0.42, 0.7), (0.37, 0.94), (0.33, 1.1), (0.0, 1.07)];
    lathe(mb, &profile, xf, &|t, a| if (0.2..0.32).contains(&t) || (0.68..0.8).contains(&t) { hex(0x4a3c34) } else { mul3(hex(0x8a6238), 0.65 + 0.45 * hash2((a * 2.6) as i32, 1, 9)) }, WOOD);
}

pub fn cannon(mb: &mut Mb, x: f32, z: f32, yaw: f32) {
    let xf = at(x, floor_height(x, z) + 0.26, z) * Mat4::from_rotation_y(yaw) * Mat4::from_rotation_z(-1.45);
    let profile = [(0.0, -0.16), (0.09, -0.14), (0.1, -0.05), (0.26, 0.0), (0.27, 0.2), (0.24, 0.25), (0.22, 0.9), (0.24, 0.93), (0.19, 1.0), (0.16, 1.9), (0.21, 1.98), (0.2, 2.1), (0.1, 2.1), (0.09, 1.6)];
    lathe(mb, &profile, xf, &|t, a| mix3(hex(0x3c4646), hex(0x7a4a2c), smoothstep(0.45, 0.65, fbm2(a, t * 7.0, 3, 4))), STONE);
}

pub fn chest(mb: &mut Mb, x: f32, z: f32, yaw: f32) -> Vec3 {
    let ground = floor_height(x, z);
    let xf = at(x, ground + 0.3, z) * Mat4::from_rotation_y(yaw) * Mat4::from_rotation_z(0.08);
    let (wood, iron, gold) = (hex(0x7c4f2a), hex(0x4b4f50), hex(0xffc23a));
    let (w, h, d) = (0.72, 0.36, 0.46);
    for (p, s) in [(Vec3::new(0.0, 0.0, d), Vec3::new(w, h, 0.05)), (Vec3::new(0.0, 0.0, -d), Vec3::new(w, h, 0.05)), (Vec3::new(w, 0.0, 0.0), Vec3::new(0.05, h, d)), (Vec3::new(-w, 0.0, 0.0), Vec3::new(0.05, h, d))] {
        block(mb, xf * Mat4::from_translation(p), s, wood, WOOD);
    }
    for bx in [-0.45f32, 0.45] {
        block(mb, xf * at(bx, 0.0, d + 0.03), Vec3::new(0.06, h + 0.02, 0.04), iron, STONE);
    }
    // The open lid: half a barrel on the back edge.
    let lid = xf * at(0.0, h, -d) * Mat4::from_rotation_x(-1.25) * at(0.0, 0.0, d);
    let sides = 10u32;
    let start = mb.verts.len() as u32;
    for i in 0..=sides {
        let a = i as f32 / sides as f32 * PI;
        let n = Vec3::new(0.0, a.sin(), a.cos());
        for sx in [-1.0f32, 1.0] {
            mb.v(lid.transform_point3(Vec3::new(sx * (w + 0.03), a.sin() * 0.36, a.cos() * (d + 0.03))), lid.transform_vector3(n).normalize(), mul3(if i % 5 == 0 { iron } else { wood }, 0.95), WOOD, [0.0; 4]);
        }
    }
    for i in 0..sides {
        let a = start + i * 2;
        mb.quad(a, a + 1, a + 3, a + 2);
    }
    let mut rng = Rng::new(77);
    for i in 0..150 {
        // Coins: a heap in the chest, a few beside it.
        let (p, r) = if i < 125 {
            let (px, pz) = (rng.sym() * 0.64, rng.sym() * 0.4);
            (xf.transform_point3(Vec3::new(px, h * 0.55 + 0.3 * (1.0 - (px / 0.7).powi(2)) * (1.0 - (pz / 0.46).powi(2)) + rng.f32() * 0.04, pz)), 0.075)
        } else {
            let (cx, cz) = (x + rng.sym() * 1.3, z + 0.75 + rng.f32() * 0.6);
            (Vec3::new(cx, floor_height(cx, cz) + 0.03, cz), 0.065)
        };
        let n = (Vec3::Y + rng.in_sphere() * 0.7).normalize();
        let (u, v) = n.any_orthonormal_pair();
        let c = mb.v(p + n * 0.012, n, mul3(gold, 1.0), GOLD, [0.0; 4]);
        let ring: Vec<u32> = (0..8).map(|k| { let a = k as f32 / 8.0 * TAU; mb.v(p + (u * a.cos() + v * a.sin()) * r, (n + (u * a.cos() + v * a.sin()) * 0.5).normalize(), mul3(gold, 0.75), GOLD, [0.0; 4]) }).collect();
        for k in 0..8 {
            mb.tri(c, ring[k], ring[(k + 1) % 8]);
        }
    }
    Vec3::new(x, ground + 0.75, z)
}

pub fn anchor(mb: &mut Mb, x: f32, z: f32) {
    let xf = at(x, floor_height(x, z) + 0.75, z) * Mat4::from_rotation_y(0.5) * Mat4::from_rotation_z(0.62) * Mat4::from_rotation_x(-0.35);
    let iron = hex(0x5d4636);
    beam(mb, xf, Vec3::new(0.0, -1.0, 0.0), Vec3::new(0.0, 1.5, 0.0), 0.1, 0.08, iron, STONE);
    beam(mb, xf, Vec3::new(0.0, 1.2, -0.7), Vec3::new(0.0, 1.2, 0.7), 0.08, 0.08, hex(0x6d5034), WOOD);
    let arc = |r: f32, a0: f32, a1: f32, c: Vec3| -> Vec<Vec3> { (0..=14).map(|i| { let a = lerp(a0, a1, i as f32 / 14.0); xf.transform_point3(c + Vec3::new(a.cos() * r, a.sin() * r, 0.0)) }).collect() };
    tube(mb, &arc(1.05, PI * 1.08, PI * 1.92, Vec3::new(0.0, 0.05, 0.0)), &[0.1; 15], 8, &|_| iron, STONE, &|_| [0.0; 4], true);
    tube(mb, &arc(0.2, 0.0, TAU, Vec3::new(0.0, 1.7, 0.0)), &[0.045; 15], 6, &|_| iron, STONE, &|_| [0.0; 4], false);
    for s in [-1.0f32, 1.0] {
        block(mb, xf * at(s * 0.98, -0.2, 0.0) * Mat4::from_rotation_z(s * 0.5), Vec3::new(0.05, 0.24, 0.17), iron, STONE);
    }
}

// --- Sunken temple --------------------------------------------------------------------

/// A fluted shaft standing on the origin of `xf`; `broken`: how ragged its upper end is.
fn shaft(mb: &mut Mb, xf: Mat4, h: f32, r0: f32, r1: f32, broken: f32, col: [f32; 3], seed: u32) {
    let (sides, rings) = (48u32, 12u32);
    let m = Mat3::from_mat4(xf);
    let start = mb.verts.len() as u32;
    for i in 0..=rings {
        let t = i as f32 / rings as f32;
        for s in 0..sides {
            let a = s as f32 / sides as f32 * TAU;
            let flute = (a * 12.0).cos();
            let r = lerp(r0, r1, t.powf(1.3)) * (1.0 + 0.045 * flute) * (1.0 - 0.1 * smoothstep(0.62, 0.8, fbm2(a.cos() * 2.0 + 5.0, a.sin() * 2.0 + t * h, 3, seed)));
            let jag = if i == rings { broken * (fbm2(a.cos() * 1.6 + 9.0, a.sin() * 1.6 + 4.0, 3, seed + 3) - 0.8) } else { 0.0 };
            let n = Vec3::new(a.cos(), 0.0, a.sin()) + Vec3::new(-a.sin(), 0.0, a.cos()) * (a * 12.0).sin() * 0.55;
            let stain = 0.72 + 0.4 * fbm2(a * 1.5, t * h * 0.6, 3, seed + 7);
            mb.v(xf.transform_point3(Vec3::new(a.cos() * r, t * h + jag, a.sin() * r)), (m * n).normalize_or_zero(), mul3(col, stain * (0.9 + 0.1 * flute)), STONE, [0.0; 4]);
        }
    }
    for i in 0..rings {
        for s in 0..sides {
            let (a, b) = (start + i * sides + s, start + i * sides + (s + 1) % sides);
            mb.quad(a, b, b + sides, a + sides);
        }
    }
    let up = (m * Vec3::Y).normalize();
    let cap: Vec<u32> = (0..sides).map(|s| { let v = mb.verts[(start + rings * sides + s) as usize]; mb.v(Vec3::from_array(v.pos), up, mul3(col, 0.9), STONE, [0.0; 4]) }).collect();
    let mid = mb.v(xf.transform_point3(Vec3::new(0.0, h - broken * 0.45, 0.0)), up, mul3(col, 0.8), STONE, [0.0; 4]);
    for s in 0..sides as usize {
        mb.tri(mid, cap[s], cap[(s + 1) % sides as usize]);
    }
}

fn capital(mb: &mut Mb, xf: Mat4, r: f32, col: [f32; 3]) {
    lathe(mb, &[(r, 0.0), (r * 1.08, 0.04), (r * 1.05, 0.1), (r * 1.45, 0.34)], xf, &|_, _| col, STONE);
    block(mb, xf * at(0.0, 0.42, 0.0), Vec3::new(r * 1.5, 0.1, r * 1.5), col, STONE);
}

/// `base`: height of the ground it stands on.
#[allow(clippy::too_many_arguments)]
pub fn column(mb: &mut Mb, obstacles: &mut Vec<Obstacle>, x: f32, z: f32, base: f32, h: f32, r: f32, whole: bool, solid: bool, seed: u32) {
    let col = mul3(hex(0xd8cfb4), 0.9 + 0.15 * hash2(seed as i32, 1, 3));
    let tilt = if whole { 0.0 } else { (hash2(seed as i32, 2, 3) - 0.5) * 0.1 };
    let xf = at(x, base, z) * Mat4::from_rotation_z(tilt);
    block(mb, xf * at(0.0, 0.08, 0.0), Vec3::new(r * 1.45, 0.14, r * 1.45), col, STONE);
    lathe(mb, &[(r * 1.35, 0.2), (r * 1.42, 0.28), (r * 1.3, 0.38), (r * 1.08, 0.42)], xf, &|_, _| col, STONE);
    shaft(mb, xf * at(0.0, 0.4, 0.0), h - 0.4, r, r * 0.84, if whole { 0.0 } else { 1.3 }, col, seed);
    if whole {
        capital(mb, xf * at(0.0, h, 0.0), r * 0.84, col);
    }
    if solid {
        let mut y = 0.6;
        while y < h {
            obstacles.push(Obstacle { pos: Vec3::new(x, base + y, z), r: r * 1.7 });
            y += r * 2.6;
        }
    }
}

pub fn temple(mb: &mut Mb, obstacles: &mut Vec<Obstacle>, x: f32, z: f32) {
    let col = hex(0xd3c9ac);
    let ground = floor_height(x, z) - 0.25;
    for i in 0..4 {
        let (w, d) = (9.6 - i as f32 * 0.45, 5.2 - i as f32 * 0.45);
        block(mb, at(x, ground + 0.2 + i as f32 * 0.36, z), Vec3::new(w, 0.2, d), mul3(col, 0.86 + 0.05 * i as f32), STONE);
    }
    let base = ground + 1.48;
    let h = 6.6;
    for i in 0..6 {
        let cx = x - 7.0 + i as f32 * 2.8;
        // The right corner has fallen.
        column(mb, obstacles, cx, z + 3.0, base, [h, h, h, h, 4.4, 2.1][i], 0.52, i < 4, false, 200 + i as u32);
        column(mb, obstacles, cx, z - 3.0, base, if i == 5 { 5.0 } else { h }, 0.52, i < 5, false, 220 + i as u32);
    }
    let top = base + h + 0.52;
    block(mb, at(x - 2.95, top + 0.35, z + 3.0), Vec3::new(4.85, 0.35, 0.7), col, STONE);
    block(mb, at(x - 1.5, top + 0.35, z - 3.0), Vec3::new(6.3, 0.35, 0.7), mul3(col, 0.9), STONE);
    for i in 0..13 {
        block(mb, at(x - 7.5 + i as f32 * 0.75, top + 0.88, z + 3.05), Vec3::new(0.2, 0.17, 0.72), mul3(col, 0.95), STONE);
    }
    block(mb, at(x - 2.95, top + 1.12, z + 3.0), Vec3::new(5.0, 0.09, 0.9), col, STONE);
    // The gable, broken off where the corner fell.
    let (gx, gy) = (x - 7.9, top + 1.2);
    for (dz, k) in [(3.75f32, 1.0f32), (2.4, 0.8)] {
        let pts: Vec<Vec3> = [(0.0, 0.0), (9.4, 0.0), (9.0, 1.35), (8.2, 1.75), (7.6, 2.3), (7.2, 2.25)].iter().map(|&(a, b)| Vec3::new(gx + a, gy + b, z + dz)).collect();
        let ids: Vec<u32> = pts.iter().map(|p| mb.v(*p, Vec3::Z, mul3(col, 0.86 * k), STONE, [0.0; 4])).collect();
        for i in 1..ids.len() - 1 {
            mb.tri(ids[0], ids[i], ids[i + 1]);
        }
    }
    let slope = (2.3f32).atan2(7.6);
    block(mb, at(gx + 3.75, gy + 1.22, z + 3.05) * Mat4::from_rotation_z(slope), Vec3::new(4.05, 0.12, 0.95), col, STONE);
    for dx in [-7.0f32, -3.5, 0.0, 3.5, 7.0] {
        obstacles.push(Obstacle { pos: Vec3::new(x + dx, base + 2.6, z), r: 4.6 });
    }
}

/// Pieces of a fallen column in a row on the sand.
pub fn fallen_column(mb: &mut Mb, obstacles: &mut Vec<Obstacle>, x: f32, z: f32, yaw: f32) {
    let col = hex(0xd8cfb4);
    let dir = Vec3::new(yaw.cos(), 0.0, -yaw.sin());
    for (i, len) in [1.9f32, 1.2, 1.5].iter().enumerate() {
        let p = Vec3::new(x, 0.0, z) + dir * [0.0, 2.35, 4.1][i];
        let turn = yaw + [0.0, 0.14, -0.2][i];
        let xf = at(p.x, floor_height(p.x, p.z) + 0.3, p.z) * Mat4::from_rotation_y(turn) * Mat4::from_rotation_z(-PI * 0.5 + 0.04);
        shaft(mb, xf, *len, 0.52, 0.5, 0.25, col, 300 + i as u32);
        obstacles.push(Obstacle { pos: p + dir * len * 0.5 + Vec3::Y * (floor_height(p.x, p.z) + 0.3), r: 1.0 });
    }
    let c = Vec3::new(x, 0.0, z) + dir * 6.6 + Vec3::Z * 0.4;
    capital(mb, at(c.x, floor_height(c.x, c.z) + 0.15, c.z) * Mat4::from_rotation_z(0.5) * Mat4::from_rotation_x(0.3), 0.46, col);
}

pub fn arch(mb: &mut Mb, obstacles: &mut Vec<Obstacle>, x: f32, z: f32, yaw: f32) {
    let col = hex(0xc9bea0);
    let xf = at(x, floor_height(x, z) - 0.2, z) * Mat4::from_rotation_y(yaw);
    let (r, foot) = (2.3, 3.4);
    for s in [-1.0f32, 1.0] {
        for k in 0..4 {
            let shift = (hash2(k, s as i32, 6) - 0.5) * 0.1;
            block(mb, xf * at(s * r + shift, 0.43 + k as f32 * 0.86, 0.0), Vec3::new(0.52, 0.415, 0.6), mul3(col, 0.85 + 0.25 * hash2(k, s as i32, 8)), STONE);
        }
        obstacles.push(Obstacle { pos: xf.transform_point3(Vec3::new(s * r, 1.8, 0.0)), r: 1.5 });
    }
    for k in 0..11 {
        if k == 8 {
            continue;
        }
        let a = (k as f32 + 0.5) / 11.0 * PI;
        block(mb, xf * at(a.cos() * r, foot + a.sin() * r, 0.0) * Mat4::from_rotation_z(a), Vec3::new(0.48, 0.31, 0.56), mul3(col, 0.85 + 0.25 * hash2(k, 3, 8)), STONE);
    }
}

pub fn paving(mb: &mut Mb, x: f32, z0: f32, z1: f32) {
    let mut rng = Rng::new(91);
    let mut z = z0;
    while z > z1 {
        for i in -2..=2 {
            if rng.chance(0.3) {
                continue;
            }
            let px = x + i as f32 * 1.32 + rng.sym() * 0.05;
            let xf = at(px, floor_height(px, z) - 0.04 + rng.f32() * 0.05, z) * Mat4::from_rotation_y(rng.sym() * 0.05) * Mat4::from_rotation_z(rng.sym() * 0.05) * Mat4::from_rotation_x(rng.sym() * 0.05);
            block(mb, xf, Vec3::new(0.62, 0.09, 0.62), mul3(hex(0xcabf9f), rng.range(0.75, 1.0)), STONE);
        }
        z -= 1.32;
    }
}

// --- Deep sea -----------------------------------------------------------------------

/// The cracks lava shines through: broken lines on the sea floor.
pub fn lava_lines(seed: u64) -> Vec<Vec<Vec3>> {
    let starts = [(-13.0, -8.0, 0.1), (3.0, -13.0, 0.35), (12.5, -7.0, 2.8), (-4.0, -4.2, -0.25), (6.5, -2.4, 0.5), (-9.0, -17.0, 0.0)];
    let mut rng = Rng::new(seed);
    starts
        .iter()
        .map(|&(x, z, a)| {
            let (mut p, mut a) = (Vec3::new(x, 0.0, z), a);
            (0..15)
                .map(|_| {
                    let here = Vec3::new(p.x, floor_height(p.x, p.z) + 0.07, p.z);
                    a += rng.sym() * 0.55;
                    p += Vec3::new(f32::cos(a), 0.0, f32::sin(a) * 0.6) * rng.range(0.25, 0.6);
                    here
                })
                .collect()
        })
        .collect()
}

/// How strongly the lava warms this spot of the floor (0..0.45).
pub fn heat_at(lines: &[Vec<Vec3>], x: f32, z: f32) -> f32 {
    let d = lines.iter().flatten().map(|p| (p.x - x).powi(2) + (p.z - z).powi(2)).fold(f32::MAX, f32::min);
    0.4 * (-d * 1.7).exp()
}

pub fn lava(mb: &mut Mb, lines: &[Vec<Vec3>]) {
    for line in lines {
        ribbon_of(mb, line, &|t| 0.17 * (t * PI).sin().max(0.0).powf(0.6) * (0.6 + 0.4 * (t * 40.0).sin().abs()), &|_| Vec3::Y, &|_| hex(0xffa040), GLOW, &|_| [0.0; 4]);
    }
}

/// A black smoker: a rough chimney with glowing cracks. Returns its mouth.
pub fn chimney(mb: &mut Mb, obstacles: &mut Vec<Obstacle>, x: f32, z: f32, h: f32, r: f32, seed: u32) -> Vec3 {
    let (sides, rings) = (40u32, 44u32);
    let ground = floor_height(x, z) - 0.4;
    let off = seed as f32 * 3.7;
    let lean = Vec3::new(hash2(seed as i32, 1, 1) - 0.5, 0.0, hash2(seed as i32, 2, 1) - 0.5) * 0.22;
    let point = |t: f32, a: f32| {
        let d = Vec3::new(a.cos(), 0.0, a.sin());
        let q = d * 1.3 + Vec3::new(off, t * h * 0.75, 0.0);
        let k = 0.55 + 0.9 * fbm3(q, 4, seed);
        let w = lerp(1.0, 0.3, t.powf(0.6)) + 0.35 * (-t * 9.0).exp();
        let lip = smoothstep(0.85, 1.0, t) * r * 1.1 * (fbm3(d * 1.6 + Vec3::splat(off), 3, seed + 9) - 0.6);
        Vec3::new(x, ground, z) + Vec3::Y * (h * t + lip) + lean * h * t * t + d * r * w * k
    };
    let start = mb.verts.len() as u32;
    let rust = [hex(0x35302f), hex(0x6a4326), hex(0x8a7a3a)];
    for i in 0..=rings {
        let t = i as f32 / rings as f32;
        for s in 0..sides {
            let a = s as f32 / sides as f32 * TAU;
            let p = point(t, a);
            let n = (point(t, a + 0.08) - point(t, a - 0.08)).cross(point((t - 0.012).max(0.0), a) - point((t + 0.012).min(1.0), a)).normalize_or_zero();
            let n = if n.dot(Vec3::new(a.cos(), 0.0, a.sin())) < 0.0 { -n } else { n };
            let q = Vec3::new(a.cos(), t * h * 0.5, a.sin()) + Vec3::splat(off);
            let c = mix3(mix3(rust[0], rust[1], smoothstep(0.45, 0.65, fbm3(q * 1.7, 3, seed + 1))), rust[2], smoothstep(0.58, 0.72, fbm3(q * 2.3, 3, seed + 2)) * 0.8);
            let crack = 1.0 - (fbm3(q * 1.5, 3, seed + 4) * 2.0 - 1.0).abs();
            let heat = (smoothstep(0.8, 0.98, crack) * (1.0 - 0.8 * t)).max(smoothstep(0.93, 1.0, t) * 0.8) * 0.36 * smoothstep(0.03, 0.3, t);
            mb.v(p, n, c, ROCK + heat, [0.0; 4]);
        }
    }
    for i in 0..rings {
        for s in 0..sides {
            let (a, b) = (start + i * sides + s, start + i * sides + (s + 1) % sides);
            mb.quad(a, b, b + sides, a + sides);
        }
    }
    let mut y = r * 0.5;
    while y < h {
        obstacles.push(Obstacle { pos: Vec3::new(x, ground + y, z) + lean * y, r: r * (1.35 - 0.7 * y / h) });
        y += r * 1.1;
    }
    Vec3::new(x, ground + h, z) + lean * h
}

pub fn tube_worms(mb: &mut Mb, x: f32, z: f32, count: u32, seed: u64) {
    let mut rng = Rng::new(seed);
    for _ in 0..count {
        let (px, pz) = (x + rng.sym() * 0.75, z + rng.sym() * 0.5);
        let base = Vec3::new(px, floor_height(px, pz) - 0.05, pz);
        let h = rng.range(0.5, 1.5);
        let lean = Vec3::new(rng.sym(), 0.0, rng.sym()) * 0.3;
        let pts: Vec<Vec3> = (0..=5).map(|i| { let t = i as f32 / 5.0; base + (Vec3::Y + lean * t) * h * t }).collect();
        tube(mb, &pts, &[0.06; 6], 7, &|t| mix3(hex(0x8d8a80), hex(0xe9e6da), t), CORAL, &|t| [t * t * 0.06, h, 1.0, 0.0], false);
        let tip = pts[5];
        for k in 0..7 {
            let a = k as f32 / 7.0 * TAU;
            let d = (Vec3::new(a.cos(), 0.0, a.sin()) * 0.55 + Vec3::Y).normalize();
            let plume = [tip, tip + d * 0.16, tip + (d + Vec3::Y * 0.6) * 0.2];
            tube(mb, &plume, &[0.035, 0.045, 0.01], 5, &|t| mix3(hex(0x8f0f16), hex(0xff3b3a), t), GLOW_SOFT, &|t| [0.06 + t * 0.08, h, 1.4, 0.0], true);
        }
    }
}
