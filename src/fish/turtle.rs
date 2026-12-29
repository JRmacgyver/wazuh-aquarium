//! The sea turtle: its mesh and its paint.
//!
//! Same model space as the fish: +X is forward, +Y up, +Z right, about one unit long. The flippers
//! are `PART_PECT_WING`, which the fish shader already beats up and down.

use super::meshgen::{body_uv, eye_sphere, finish, tile_uv, Builder, FishMesh};
use super::species::*;
use super::texgen::Skin;
use crate::util::*;
use glam::{Vec2, Vec3};

/// Palette tiles in the lower half of the texture.
const SKIN: u32 = 0;
const BEAK: u32 = 1;

/// Which part of the model a shape belongs to, and what it is painted with.
#[derive(Clone, Copy)]
struct Look {
    tile: u32,
    part: f32,
    hinge: [f32; 3],
    /// Flex at the start and at the end of the shape.
    flex: (f32, f32),
}

fn solid(tile: u32) -> Look {
    Look { tile, part: PART_BODY, hinge: [0.0; 3], flex: (0.0, 0.0) }
}

fn hinged(tile: u32, part: f32, hinge: Vec3, flex: (f32, f32)) -> Look {
    Look { tile, part, hinge: hinge.to_array(), flex }
}

/// A rounded tube through `pts`. Radii are (sideways, along `up`). Ends are closed with round caps.
fn tube(out: &mut Builder, pts: &[Vec3], radii: &[Vec2], up: Vec3, look: Look, sides: u32) {
    const CAP: usize = 4;
    let n = pts.len();
    let mut rings: Vec<(Vec3, Vec2, f32)> = Vec::new();
    let dir = |i: usize| (pts[(i + 1).min(n - 1)] - pts[i.saturating_sub(1)]).normalize_or_zero();
    let cap = |i: usize, sign: f32, rings: &mut Vec<(Vec3, Vec2, f32)>, f: f32| {
        for k in 0..CAP {
            let a = if sign < 0.0 { (k as f32 / CAP as f32) * PI * 0.5 } else { (1.0 - (k + 1) as f32 / CAP as f32) * PI * 0.5 };
            let (out_by, wide) = (a.cos(), a.sin().max(0.02));
            rings.push((pts[i] + dir(i) * sign * radii[i].min_element() * out_by, radii[i] * wide, f));
        }
    };
    cap(0, -1.0, &mut rings, 0.0);
    // Smooth curve through the points (Catmull-Rom).
    let steps = 5;
    for i in 0..n - 1 {
        let (p0, p1, p2, p3) = (pts[i.saturating_sub(1)], pts[i], pts[i + 1], pts[(i + 2).min(n - 1)]);
        for k in 0..steps {
            let t = k as f32 / steps as f32;
            let (t2, t3) = (t * t, t * t * t);
            let p = (p1 * 2.0 + (p2 - p0) * t + (p0 * 2.0 - p1 * 5.0 + p2 * 4.0 - p3) * t2 + (p1 * 3.0 - p0 - p2 * 3.0 + p3) * t3) * 0.5;
            rings.push((p, radii[i].lerp(radii[i + 1], t * t * (3.0 - 2.0 * t)), (i as f32 + t) / (n - 1) as f32));
        }
    }
    rings.push((pts[n - 1], radii[n - 1], 1.0));
    cap(n - 1, 1.0, &mut rings, 1.0);

    let base = out.verts.len() as u32;
    let m = rings.len();
    for i in 0..m {
        let t = (rings[(i + 1).min(m - 1)].0 - rings[i.saturating_sub(1)].0).normalize_or_zero();
        let mut side = t.cross(up).normalize_or_zero();
        if side == Vec3::ZERO {
            side = t.any_orthonormal_vector();
        }
        let top = side.cross(t);
        let (c, r, f) = rings[i];
        // How fast the tube narrows here tilts the normal along the axis.
        let dr = (rings[(i + 1).min(m - 1)].1 - rings[i.saturating_sub(1)].1).max_element();
        let dl = (rings[(i + 1).min(m - 1)].0 - rings[i.saturating_sub(1)].0).length().max(1e-4);
        let lean = (-dr / dl).clamp(-4.0, 4.0);
        for j in 0..=sides {
            let a = TAU * j as f32 / sides as f32;
            let (ca, sa) = (a.cos(), a.sin());
            let p = c + side * (r.x * sa) + top * (r.y * ca);
            let nrm = (side * (sa / r.x.max(1e-4)) + top * (ca / r.y.max(1e-4))).normalize_or_zero();
            let nrm = (nrm + t * lean).normalize_or_zero();
            let v = if j * 2 <= sides { 2.0 * j as f32 / sides as f32 } else { 2.0 - 2.0 * j as f32 / sides as f32 };
            out.push(p, nrm, tile_uv(look.tile, f, v), look.part, lerp(look.flex.0, look.flex.1, f), look.hinge);
        }
    }
    stitch(out, base, m as u32 - 1, sides);
}

/// Triangles of a (na+1) x (nb+1) grid, each facing the way its normals point.
fn stitch(out: &mut Builder, base: u32, na: u32, nb: u32) {
    for ia in 0..na {
        for ib in 0..nb {
            let a = base + ia * (nb + 1) + ib;
            let (b, c, d) = (a + 1, a + nb + 1, a + nb + 2);
            let want = [a, b, c, d].iter().map(|i| Vec3::from_array(out.verts[*i as usize].nrm)).sum::<Vec3>();
            out.tri_facing(a, c, b, want);
            out.tri_facing(b, c, d, want);
        }
    }
}

fn ball(out: &mut Builder, c: Vec3, r: Vec3, look: Look) {
    let base = out.verts.len() as u32;
    let (na, nb) = (12u32, 18u32);
    for i in 0..=na {
        let a = PI * i as f32 / na as f32;
        for j in 0..=nb {
            let b = TAU * j as f32 / nb as f32;
            let d = Vec3::new(a.cos(), a.sin() * b.cos(), a.sin() * b.sin());
            let v = if j * 2 <= nb { 2.0 * j as f32 / nb as f32 } else { 2.0 - 2.0 * j as f32 / nb as f32 };
            out.push(c + d * r, (d / r).normalize_or_zero(), tile_uv(look.tile, i as f32 / na as f32, v), look.part, look.flex.0, look.hinge);
        }
    }
    stitch(out, base, na, nb);
}

/// The long body painted from the upper half of the texture: rings along x given as
/// (x, centre y, half width, height above, height below), nose first.
fn hull(out: &mut Builder, rings: &[(f32, f32, f32, f32, f32)], sides: u32) {
    let base = out.verts.len() as u32;
    let m = rings.len();
    for (i, &(x, cy, w, hu, hd)) in rings.iter().enumerate() {
        let (a, b) = (rings[i.saturating_sub(1)], rings[(i + 1).min(m - 1)]);
        let dx = (a.0 - b.0).max(1e-4);
        for j in 0..=sides {
            let th = TAU * j as f32 / sides as f32;
            let (c, s) = (th.cos(), th.sin());
            let h = if c >= 0.0 { hu } else { hd };
            // Slope of the outline towards the nose.
            let (ha, hb) = if c >= 0.0 { (a.3, b.3) } else { (a.4, b.4) };
            let grow = ((b.2 - a.2) * s.abs() + (hb - ha) * c.abs()) / dx;
            let n = Vec3::new(grow, c / h.max(1e-3) * w.max(1e-3), s).normalize_or_zero();
            let v = if j * 2 <= sides { 2.0 * j as f32 / sides as f32 } else { 2.0 - 2.0 * j as f32 / sides as f32 };
            out.push(Vec3::new(x, cy + h * c, w * s), n, body_uv(i as f32 / (m - 1) as f32, v), PART_BODY, 0.0, [0.0; 3]);
        }
    }
    stitch(out, base, m as u32 - 1, sides);
}

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

fn r(a: f32, b: f32) -> Vec2 {
    Vec2::new(a, b)
}

pub fn generate(sp: &Species) -> FishMesh {
    let out = &mut Builder::default();
    // Shell: domed on top, almost flat below, with a slightly pointed back end.
    let n = 26;
    let rings: Vec<_> = (0..=n)
        .map(|i| {
            let a = PI * i as f32 / n as f32;
            let x = a.cos();
            // The sine of pi is a hair below zero in single precision.
            let up = a.sin().max(0.0);
            let k = up.powf(0.72);
            let back = 1.0 - 0.16 * saturate(-x);
            (-0.06 + x * 0.33, 0.0, 0.265 * k * back, 0.125 * up.powf(0.9), 0.055 * k)
        })
        .collect();
    hull(out, &rings, 40);
    // Neck, head and beak.
    tube(out, &[v(0.2, -0.005, 0.0), v(0.29, 0.005, 0.0), v(0.35, 0.02, 0.0)], &[r(0.06, 0.05), r(0.047, 0.043), r(0.05, 0.045)], Vec3::Y, solid(SKIN), 18);
    ball(out, v(0.385, 0.026, 0.0), v(0.075, 0.05, 0.052), solid(SKIN));
    ball(out, v(0.435, 0.013, 0.0), v(0.036, 0.025, 0.029), solid(BEAK));
    for side in [1.0f32, -1.0] {
        let axis = v(0.35, 0.25, side).normalize();
        eye_sphere(out, v(0.405, 0.036, side * 0.04), axis, sp.eye.r, 80.0, 0.92);
        // Long front flippers: they do the rowing.
        let h = v(0.13, -0.02, side * 0.18);
        tube(
            out,
            &[h, h + v(0.065, 0.0, side * 0.1), h + v(0.055, -0.005, side * 0.2), h + v(-0.03, -0.01, side * 0.3), h + v(-0.13, -0.012, side * 0.36)],
            &[r(0.042, 0.022), r(0.055, 0.016), r(0.052, 0.011), r(0.036, 0.007), r(0.012, 0.004)],
            Vec3::Y,
            hinged(SKIN, PART_PECT_WING, h, (0.0, 1.0)),
            16,
        );
        let h = v(-0.3, -0.02, side * 0.12);
        tube(
            out,
            &[h, h + v(-0.06, 0.0, side * 0.06), h + v(-0.14, -0.004, side * 0.09)],
            &[r(0.036, 0.018), r(0.045, 0.011), r(0.02, 0.005)],
            Vec3::Y,
            hinged(SKIN, PART_PECT_WING, h, (0.5, 1.1)),
            14,
        );
    }
    tube(out, &[v(-0.36, -0.012, 0.0), v(-0.44, -0.016, 0.0)], &[r(0.022, 0.016), r(0.005, 0.004)], Vec3::Y, solid(SKIN), 10);
    finish(std::mem::take(out), [0.0; 4])
}

fn plain(col: u32, rough: f32, silver: f32) -> Skin {
    let mut s = Skin::new(hex(col));
    s.rough = rough;
    s.silver = silver;
    s
}

/// Distance to the nearest and to the second nearest point of a jittered grid.
fn cells(x: f32, y: f32, seed: u32) -> (f32, f32) {
    let (ix, iy) = (x.floor() as i32, y.floor() as i32);
    let (mut a, mut b) = (9.0f32, 9.0f32);
    for dy in -1..=1 {
        for dx in -1..=1 {
            let (cx, cy) = (ix + dx, iy + dy);
            let px = cx as f32 + 0.5 + (hash2(cx, cy, seed) - 0.5) * 0.7;
            let py = cy as f32 + 0.5 + (hash2(cx, cy, seed + 9) - 0.5) * 0.7;
            let d = ((x - px).powi(2) + (y - py).powi(2)).sqrt();
            if d < a {
                b = a;
                a = d;
            } else if d < b {
                b = d;
            }
        }
    }
    (a, b)
}

/// Upper half of the texture, the shell: u from nose to tail, v from the back (0) to the belly (1).
pub(super) fn body_skin(u: f32, v: f32, seed: u32) -> Skin {
    let noise = fbm2(u * 14.0, v * 9.0, 4, seed);
    if v > 0.56 {
        let mut s = plain(0xd8c48a, 0.5, 0.0);
        s.shade(0.85 + 0.25 * noise);
        return s;
    }
    // Scutes: a middle row of large plates, one row beside it, and a row of small ones at the rim.
    let rim = smoothstep(0.42, 0.44, v);
    let (x, y) = if v < 0.13 { (u * 5.2 + 0.2, 0.0) } else if v < 0.43 { (u * 4.6 + 0.65, 1.0) } else { (u * 13.0, 2.0) };
    let f = x - x.floor();
    let across = if y == 0.0 { 1.0 } else { 0.8 };
    let seam_u = 1.0 - smoothstep(0.015, 0.05, f.min(1.0 - f) * across / if y == 2.0 { 2.4 } else { 1.0 });
    let seam_v = (1.0 - smoothstep(0.004, 0.014, (v - 0.13).abs())).max(1.0 - smoothstep(0.004, 0.012, (v - 0.43).abs()));
    let seam = seam_u.max(seam_v);
    let mid = 1.0 - ((f - 0.5).abs() * 2.0);
    let mut s = plain(0x5b3c1c, 0.36, 0.0);
    // Golden rays inside every plate.
    let ray = (noise * 7.0 + (f - 0.5) * 9.0 * (y * 2.0 - 1.0) + v * 26.0).sin() * 0.5 + 0.5;
    s.tint(hex(0xb8873a), ray * 0.55 * (0.35 + 0.65 * mid));
    s.tint(hex(0x2a1c0d), 0.35 * (1.0 - mid));
    s.tint(hex(0xc9a95e), rim * 0.25);
    s.tint(hex(0x1a120a), seam * 0.85);
    s.height = 0.6 * mid.sqrt() - 0.8 * seam;
    s
}

/// Lower half: plain materials, one per tile. `a` runs along the shape, `b` around it.
pub(super) fn tile_skin(tile: u32, a: f32, b: f32, seed: u32) -> Skin {
    if tile != SKIN {
        return plain(0x8a7a48, 0.4, 0.0);
    }
    let noise = fbm2(a * 9.0, b * 9.0, 3, seed);
    // Leathery skin: dark patches divided by pale lines.
    let (d1, d2) = cells(a * 9.0, b * 5.0, seed);
    let gap = 1.0 - smoothstep(0.05, 0.2, d2 - d1);
    let mut s = plain(0x4a5a2c, 0.45, 0.0);
    s.tint(hex(0xd9cf96), gap * 0.75);
    s.tint(hex(0xd8c894), smoothstep(0.62, 0.9, b) * 0.7);
    s.height = 0.5 * (1.0 - gap);
    s.shade(0.9 + 0.2 * noise);
    s
}
