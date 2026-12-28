//! Visitors: the turtle, the diver and the mermaid that swim through while a script runs.
//!
//! Same model space as the fish: +X is forward, +Y up, +Z right, about one unit long. They use the
//! fish shader; arms and legs are `PART_LIMB`, which kicks around a hinge (see fish.wgsl).

use super::meshgen::{body_uv, eye_sphere, finish, tile_uv, Builder, FishMesh};
use super::species::*;
use super::texgen::Skin;
use crate::util::*;
use glam::{Vec2, Vec3};

pub fn is_critter(id: SpeciesId) -> bool {
    matches!(id, SpeciesId::Turtle | SpeciesId::Diver | SpeciesId::Mermaid)
}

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
    let mut out = Builder::default();
    match sp.id {
        SpeciesId::Turtle => turtle(&mut out, sp),
        SpeciesId::Diver => diver(&mut out),
        _ => mermaid(&mut out, sp),
    }
    finish(out, [0.0; 4])
}

// Palette tiles: every critter has eight plain materials of its own.
const T0: u32 = 0;
const T1: u32 = 1;
const T2: u32 = 2;
const T3: u32 = 3;
const T4: u32 = 4;
const T5: u32 = 5;
const T6: u32 = 6;

fn turtle(out: &mut Builder, sp: &Species) {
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
    tube(out, &[v(0.2, -0.005, 0.0), v(0.29, 0.005, 0.0), v(0.35, 0.02, 0.0)], &[r(0.06, 0.05), r(0.047, 0.043), r(0.05, 0.045)], Vec3::Y, solid(T0), 18);
    ball(out, v(0.385, 0.026, 0.0), v(0.075, 0.05, 0.052), solid(T0));
    ball(out, v(0.435, 0.013, 0.0), v(0.036, 0.025, 0.029), solid(T1));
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
            hinged(T0, PART_PECT_WING, h, (0.0, 1.0)),
            16,
        );
        let h = v(-0.3, -0.02, side * 0.12);
        tube(
            out,
            &[h, h + v(-0.06, 0.0, side * 0.06), h + v(-0.14, -0.004, side * 0.09)],
            &[r(0.036, 0.018), r(0.045, 0.011), r(0.02, 0.005)],
            Vec3::Y,
            hinged(T0, PART_PECT_WING, h, (0.5, 1.1)),
            14,
        );
    }
    tube(out, &[v(-0.36, -0.012, 0.0), v(-0.44, -0.016, 0.0)], &[r(0.022, 0.016), r(0.005, 0.004)], Vec3::Y, solid(T0), 10);
}

fn diver(out: &mut Builder) {
    // Wetsuit body, shoulders to hips.
    let prof = [
        (0.292, 0.012, 0.03, 0.028, 0.028),
        (0.275, 0.008, 0.062, 0.042, 0.042),
        (0.245, 0.004, 0.088, 0.053, 0.053),
        (0.19, 0.0, 0.09, 0.057, 0.06),
        (0.12, 0.0, 0.079, 0.052, 0.056),
        (0.05, 0.0, 0.07, 0.048, 0.05),
        (-0.01, 0.0, 0.075, 0.052, 0.05),
        (-0.05, 0.0, 0.07, 0.046, 0.044),
        (-0.075, 0.0, 0.045, 0.028, 0.028),
    ];
    // Finer rings, smoothly interpolated.
    let mut rings = Vec::new();
    for w in prof.windows(2) {
        for k in 0..4 {
            let t = smoothstep(0.0, 1.0, k as f32 / 4.0) * 0.5 + k as f32 / 8.0;
            rings.push((lerp(w[0].0, w[1].0, k as f32 / 4.0), lerp(w[0].1, w[1].1, t), lerp(w[0].2, w[1].2, t), lerp(w[0].3, w[1].3, t), lerp(w[0].4, w[1].4, t)));
        }
    }
    rings.push(prof[prof.len() - 1]);
    hull(out, &rings, 28);
    // Neck and hooded head, looking ahead.
    tube(out, &[v(0.27, 0.014, 0.0), v(0.33, 0.028, 0.0)], &[r(0.034, 0.034), r(0.032, 0.032)], Vec3::Y, solid(T0), 14);
    ball(out, v(0.365, 0.036, 0.0), v(0.056, 0.052, 0.046), solid(T0));
    // Face, mask with a bright frame, and the regulator with its hose.
    ball(out, v(0.39, 0.02, 0.0), v(0.036, 0.037, 0.036), solid(T5));
    ball(out, v(0.404, 0.036, 0.0), v(0.025, 0.026, 0.043), solid(T3));
    ball(out, v(0.413, 0.036, 0.0), v(0.021, 0.02, 0.036), solid(T4));
    ball(out, v(0.425, -0.002, 0.0), v(0.018, 0.015, 0.021), solid(T2));
    tube(out, &[v(0.42, -0.004, 0.015), v(0.38, -0.014, 0.075), v(0.3, 0.04, 0.085), v(0.235, 0.085, 0.022)], &[r(0.006, 0.006); 4], Vec3::Y, solid(T2), 8);
    // Air tank on the back.
    tube(out, &[v(0.2, 0.095, 0.0), v(0.11, 0.092, 0.0), v(0.0, 0.088, 0.0)], &[r(0.036, 0.036); 3], Vec3::Y, solid(T3), 20);
    tube(out, &[v(0.232, 0.096, 0.0), v(0.25, 0.096, 0.0)], &[r(0.012, 0.012); 2], Vec3::Y, solid(T6), 10);
    tube(out, &[v(0.245, 0.096, -0.028), v(0.245, 0.096, 0.028)], &[r(0.008, 0.008); 2], Vec3::X, solid(T2), 8);
    for side in [1.0f32, -1.0] {
        // Arms reach forward; the right one carries a lamp.
        let s = v(0.235, 0.0, side * 0.08);
        let hand = v(0.445, -0.075, side * 0.07);
        let elbow = v(0.325, -0.075, side * 0.125);
        let arm = hinged(T0, PART_LIMB_SLOW, s, (0.0, 1.0));
        tube(out, &[s, elbow, hand], &[r(0.032, 0.032), r(0.024, 0.024), r(0.018, 0.018)], Vec3::Y, arm, 14);
        ball(out, hand + v(0.018, -0.002, 0.0), v(0.026, 0.015, 0.018), Look { tile: T2, ..hinged(T2, PART_LIMB_SLOW, s, (1.0, 1.0)) });
        if side > 0.0 {
            tube(out, &[hand + v(0.0, 0.012, 0.0), hand + v(0.06, 0.012, 0.0)], &[r(0.014, 0.014), r(0.02, 0.02)], Vec3::Y, hinged(T3, PART_LIMB_SLOW, s, (1.0, 1.0)), 12);
            ball(out, hand + v(0.075, 0.012, 0.0), v(0.012, 0.018, 0.018), hinged(T6, PART_LIMB_SLOW, s, (1.0, 1.0)));
        }
        // Legs and long fins: flutter kick.
        let h = v(-0.05, 0.0, side * 0.038);
        tube(
            out,
            &[h, h + v(-0.12, -0.004, side * 0.004), h + v(-0.26, 0.004, side * 0.006), h + v(-0.31, 0.0, side * 0.006)],
            &[r(0.041, 0.043), r(0.031, 0.033), r(0.021, 0.022), r(0.023, 0.018)],
            Vec3::Y,
            hinged(T0, PART_LIMB, h, (0.0, 0.7)),
            16,
        );
        tube(
            out,
            &[h + v(-0.29, -0.004, side * 0.006), h + v(-0.35, -0.004, side * 0.008), h + v(-0.44, -0.004, side * 0.014), h + v(-0.5, -0.004, side * 0.017)],
            &[r(0.026, 0.014), r(0.036, 0.007), r(0.05, 0.004), r(0.046, 0.003)],
            Vec3::Y,
            hinged(T1, PART_LIMB, h, (0.68, 1.15)),
            14,
        );
    }
}

fn mermaid(out: &mut Builder, sp: &Species) {
    // One smooth body: bodice, waist and the long tail, painted by `body_skin`.
    let prof: &[(f32, f32, f32, f32, f32)] = &[
        (0.292, 0.02, 0.022, 0.02, 0.02),
        (0.275, 0.016, 0.048, 0.032, 0.032),
        (0.25, 0.012, 0.068, 0.039, 0.041),
        (0.2, 0.006, 0.064, 0.04, 0.044),
        (0.14, 0.002, 0.05, 0.036, 0.036),
        (0.08, 0.0, 0.056, 0.042, 0.04),
        (0.03, 0.0, 0.067, 0.05, 0.046),
        (-0.04, 0.0, 0.062, 0.048, 0.044),
        (-0.13, 0.0, 0.046, 0.037, 0.034),
        (-0.23, 0.0, 0.03, 0.025, 0.023),
        (-0.32, 0.0, 0.018, 0.015, 0.014),
        (-0.38, 0.0, 0.016, 0.009, 0.009),
    ];
    let mut rings = Vec::new();
    for w in prof.windows(2) {
        for k in 0..5 {
            let t = k as f32 / 5.0;
            rings.push((lerp(w[0].0, w[1].0, t), lerp(w[0].1, w[1].1, t), lerp(w[0].2, w[1].2, t), lerp(w[0].3, w[1].3, t), lerp(w[0].4, w[1].4, t)));
        }
    }
    rings.push(prof[prof.len() - 1]);
    // Take the corners out of the straight pieces.
    for _ in 0..3 {
        let old = rings.clone();
        for i in 1..rings.len() - 1 {
            let (a, b, c) = (old[i - 1], old[i], old[i + 1]);
            rings[i] = (b.0, (a.1 + b.1 * 2.0 + c.1) / 4.0, (a.2 + b.2 * 2.0 + c.2) / 4.0, (a.3 + b.3 * 2.0 + c.3) / 4.0, (a.4 + b.4 * 2.0 + c.4) / 4.0);
        }
    }
    hull(out, &rings, 28);
    // Tail fluke: two broad lobes, flat like a dolphin's, that lag behind the tail.
    for side in [1.0f32, -1.0] {
        tube(
            out,
            &[v(-0.355, 0.0, side * 0.004), v(-0.4, 0.0, side * 0.045), v(-0.455, 0.0, side * 0.105), v(-0.53, 0.0, side * 0.15)],
            &[r(0.02, 0.009), r(0.045, 0.006), r(0.043, 0.004), r(0.008, 0.002)],
            Vec3::Y,
            hinged(T1, PART_CAUDAL, Vec3::ZERO, (0.0, 1.0)),
            14,
        );
    }
    // Little hip fins.
    for side in [1.0f32, -1.0] {
        let h = v(0.01, -0.005, side * 0.06);
        tube(out, &[h, h + v(-0.04, -0.01, side * 0.035), h + v(-0.09, -0.015, side * 0.05)], &[r(0.018, 0.005), r(0.022, 0.003), r(0.004, 0.002)], Vec3::Y, hinged(T1, PART_PECT_WING, h, (0.0, 1.0)), 10);
    }
    // Neck, face, and hair.
    tube(out, &[v(0.27, 0.018, 0.0), v(0.325, 0.04, 0.0)], &[r(0.02, 0.02), r(0.019, 0.019)], Vec3::Y, solid(T0), 14);
    ball(out, v(0.362, 0.052, 0.0), v(0.043, 0.047, 0.036), solid(T0));
    ball(out, v(0.352, 0.064, 0.0), v(0.045, 0.046, 0.043), solid(T2));
    ball(out, v(0.404, 0.046, 0.0), v(0.007, 0.006, 0.006), solid(T0));
    ball(out, v(0.399, 0.029, 0.0), v(0.006, 0.0035, 0.011), solid(T4));
    for side in [1.0f32, -1.0] {
        eye_sphere(out, v(0.392, 0.056, side * 0.0165), v(1.0, 0.05, side * 0.55).normalize(), sp.eye.r, 78.0, 0.92);
    }
    // Long strands trailing over the back. They sway with the body wave and a little on their own.
    for (k, z) in [-0.034f32, -0.018, 0.0, 0.018, 0.034].into_iter().enumerate() {
        let w = (k as f32 * 2.4).sin();
        let len = 1.0 - 0.18 * (z / 0.034).abs();
        let root = v(0.352, 0.088 - 0.35 * z.abs(), z * 0.85);
        tube(
            out,
            &[
                root,
                root + v(-0.055, 0.004, z * 0.35),
                root + v(-0.13 * len, 0.008 + 0.008 * w, z * 0.8),
                root + v(-0.21 * len, 0.0 - 0.01 * w, z * 1.5),
                root + v(-0.3 * len, 0.012 + 0.012 * w, z * 2.0),
            ],
            &[r(0.02, 0.018), r(0.021, 0.017), r(0.019, 0.014), r(0.014, 0.01), r(0.003, 0.003)],
            Vec3::Y,
            hinged(T2, PART_LIMB_SLOW, root, (0.0, 1.3)),
            12,
        );
    }
    // A starfish hair clip.
    ball(out, v(0.362, 0.093, 0.026), v(0.014, 0.008, 0.014), solid(T5));
    // Arms: one reaches ahead, the other trails.
    for side in [1.0f32, -1.0] {
        let s = v(0.25, 0.012, side * 0.062);
        let (elbow, hand) = if side > 0.0 { (v(0.345, -0.02, 0.1), v(0.45, 0.012, 0.085)) } else { (v(0.17, -0.03, -0.115), v(0.075, -0.035, -0.115)) };
        tube(out, &[s, elbow, hand], &[r(0.0185, 0.0185), r(0.0135, 0.0135), r(0.0095, 0.0095)], Vec3::Y, hinged(T0, PART_LIMB_SLOW, s, (0.0, 1.0)), 12);
        let along = (hand - elbow).normalize();
        ball(out, hand + along * 0.014, v(0.022, 0.0065, 0.0125), hinged(T0, PART_LIMB_SLOW, s, (1.0, 1.0)));
    }
}

// ---------------------------------------------------------------------------
// Paint
// ---------------------------------------------------------------------------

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

/// Upper half of the texture: u from nose to tail, v from the back (0) to the belly (1).
pub(super) fn body_skin(id: SpeciesId, u: f32, v: f32, seed: u32) -> Skin {
    let noise = fbm2(u * 14.0, v * 9.0, 4, seed);
    match id {
        SpeciesId::Turtle => {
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
        SpeciesId::Diver => {
            let mut s = plain(0x15191f, 0.55, 0.0);
            s.shade(0.9 + 0.3 * noise);
            // Buoyancy vest over the chest, with straps, and a stripe down the side.
            let vest = smoothstep(0.1, 0.13, u) * (1.0 - smoothstep(0.6, 0.63, u));
            s.tint(hex(0x1f4f8c), vest * 0.9);
            let strap = (1.0 - smoothstep(0.018, 0.024, (u - 0.36).abs())).max(1.0 - smoothstep(0.018, 0.024, (u - 0.56).abs()));
            s.tint(hex(0x0b0d10), strap * vest);
            let stripe = 1.0 - smoothstep(0.03, 0.045, (v - 0.5).abs());
            s.tint(hex(0xffb11f), stripe * (0.35 + 0.65 * (1.0 - vest)));
            s.height = vest * 0.3 - strap * 0.2;
            s
        }
        _ => {
            // Bodice (0 .. waist), then the tail with overlapping scales.
            let waist = 0.4 + 0.02 * (v * TAU * 2.0).cos();
            if u < waist {
                let mut s = plain(0x7a3f9d, 0.42, 0.12);
                s.shade(0.85 + 0.3 * noise);
                // A little skin at the shoulders and neck.
                s.tint(hex(0xe2ab86), 1.0 - smoothstep(0.045, 0.06, u));
                let trim = (1.0 - smoothstep(0.004, 0.01, (u - 0.064).abs())).max(1.0 - smoothstep(0.008, 0.016, (u - waist + 0.012).abs()));
                s.tint(hex(0xf2c94c), trim * 0.85);
                s.silver += trim * 0.35;
                s
            } else {
                let (a, b) = (u * 54.0, v * 20.0);
                let row = a.floor();
                let off = if row as i32 & 1 != 0 { 0.5 } else { 0.0 };
                let (fx, fy) = (a - row, (b + off).fract() - 0.5);
                let edge = fx - (1.0 - 3.0 * fy * fy);
                let line = 1.0 - smoothstep(0.03, 0.16, edge.abs());
                let k = smoothstep(waist, 1.0, u);
                let mut s = Skin::new(mix3(hex(0x12a89a), hex(0x2b5fd0), k));
                let jitter = hash2(row as i32, (b + off).floor() as i32, seed);
                s.shade(0.78 + 0.45 * jitter);
                s.tint(hex(0x9ff5d8), smoothstep(0.62, 0.95, v) * 0.35);
                s.tint(hex(0x063a4a), line * 0.55);
                s.height = fx * 0.8 - line * 0.4;
                s.silver = 0.4 + 0.35 * jitter;
                s.rough = 0.26 + 0.12 * jitter;
                s
            }
        }
    }
}

/// Lower half: plain materials, one per tile. `a` runs along the shape, `b` around it.
pub(super) fn tile_skin(id: SpeciesId, tile: u32, a: f32, b: f32, seed: u32) -> Skin {
    let noise = fbm2(a * 9.0, b * 9.0, 3, seed + tile * 31);
    let mut s = match (id, tile) {
        (SpeciesId::Turtle, 0) => {
            // Leathery skin: dark patches divided by pale lines.
            let (d1, d2) = cells(a * 9.0, b * 5.0, seed);
            let gap = 1.0 - smoothstep(0.05, 0.2, d2 - d1);
            let mut s = plain(0x4a5a2c, 0.45, 0.0);
            s.tint(hex(0xd9cf96), gap * 0.75);
            s.tint(hex(0xd8c894), smoothstep(0.62, 0.9, b) * 0.7);
            s.height = 0.5 * (1.0 - gap);
            s
        }
        (SpeciesId::Turtle, _) => plain(0x8a7a48, 0.4, 0.0),
        (SpeciesId::Diver, 0) => {
            let mut s = plain(0x14181e, 0.55, 0.0);
            s.tint(hex(0xffb11f), 1.0 - smoothstep(0.04, 0.06, (b - 0.5).abs()));
            s
        }
        (SpeciesId::Diver, 1) => {
            // Fins with ribs.
            let mut s = plain(0xff7a1a, 0.4, 0.0);
            let rib = 1.0 - smoothstep(0.02, 0.05, (b - 0.5).abs().min((b - 0.25).abs()).min((b - 0.75).abs()));
            s.tint(hex(0x7a2f05), rib * 0.6);
            s
        }
        (SpeciesId::Diver, 2) => plain(0x0a0b0d, 0.4, 0.1),
        (SpeciesId::Diver, 3) => {
            let mut s = plain(0xffd21f, 0.28, 0.12);
            s.tint(hex(0x20242a), 1.0 - smoothstep(0.03, 0.04, (a - 0.5).abs()));
            s
        }
        (SpeciesId::Diver, 4) => plain(0x3f8fb0, 0.07, 0.6),
        (SpeciesId::Diver, 5) => plain(0xdda37d, 0.5, 0.0),
        (SpeciesId::Diver, _) => plain(0xeef4f6, 0.16, 0.7),
        (_, 0) => plain(0xe2ab86, 0.5, 0.0),
        (_, 1) => {
            let mut s = Skin::new(mix3(hex(0x2b5fd0), hex(0xb18cf5), a));
            let ray = ((b - 0.5) * 60.0).sin() * 0.5 + 0.5;
            s.shade(0.75 + 0.4 * ray);
            s.silver = 0.35;
            s.rough = 0.3;
            s.height = ray * 0.4;
            s
        }
        (_, 2) => {
            // Copper-red hair: fine strands along the length.
            let strand = fbm2(a * 2.0, b * 46.0, 3, seed + 5);
            let mut s = plain(0xb8361a, 0.34, 0.08);
            s.shade(0.55 + 0.95 * strand);
            s.height = strand;
            s
        }
        (_, 4) => plain(0xc4413f, 0.35, 0.0),
        (_, 5) => plain(0xffc93c, 0.35, 0.1),
        _ => plain(0xe2ab86, 0.5, 0.0),
    };
    s.shade(0.9 + 0.2 * noise);
    s
}
