//! Curved solids and surfaces: solids of revolution, quadrics, minimal
//! surfaces, bodies of constant width, a mono-monostatic body and the gyroid.
//! Every measure comes from a closed form or from quadrature of the exact
//! surface, never from the drawn triangles.

use super::kit::{self, accent, faint, ink, TriMesh};
use super::{Built, Fact, Frame, Kind, Line, Param, Spec, P};
use glam::{DMat3, DQuat, DVec3};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

const BS: &str = "Basic solids";
const CS: &str = "Curved solids and surfaces";

// ------------------------------------------------------- special functions

/// Carlson's symmetric elliptic integral R_F(x, y, z), by duplication.
pub fn rf(x: f64, y: f64, z: f64) -> f64 {
    let (mut x, mut y, mut z) = (x, y, z);
    for _ in 0..200 {
        let a = (x + y + z) / 3.0;
        let (dx, dy, dz) = (1.0 - x / a, 1.0 - y / a, 1.0 - z / a);
        if dx.abs().max(dy.abs()).max(dz.abs()) < 1e-4 {
            let e2 = dx * dy - dz * dz;
            let e3 = dx * dy * dz;
            return (1.0 - e2 / 10.0 + e3 / 14.0 + e2 * e2 / 24.0 - 3.0 * e2 * e3 / 44.0) / a.sqrt();
        }
        let (sx, sy, sz) = (x.sqrt(), y.sqrt(), z.sqrt());
        let l = sx * sy + sy * sz + sz * sx;
        x = 0.25 * (x + l);
        y = 0.25 * (y + l);
        z = 0.25 * (z + l);
    }
    f64::NAN
}

/// Carlson's R_D(x, y, z) = R_J(x, y, z, z), by duplication.
pub fn rd(x: f64, y: f64, z: f64) -> f64 {
    let (mut x, mut y, mut z) = (x, y, z);
    let (mut sum, mut fac) = (0.0, 1.0);
    for _ in 0..200 {
        let a = 0.2 * (x + y + 3.0 * z);
        let (dx, dy, dz) = ((a - x) / a, (a - y) / a, (a - z) / a);
        if dx.abs().max(dy.abs()).max(dz.abs()) < 1e-4 {
            let (c1, c2, c3, c4) = (3.0 / 14.0, 1.0 / 6.0, 9.0 / 22.0, 3.0 / 26.0);
            let (c5, c6) = (0.25 * c1, 1.5 * c4);
            let ea = dx * dy;
            let eb = dz * dz;
            let ec = ea - eb;
            let ed = ea - 6.0 * eb;
            let ee = ed + ec + ec;
            let s = 1.0 + ed * (-c1 + c5 * ed - c6 * dz * ee) + dz * (c2 * ee + dz * (-c3 * ec + dz * c4 * ea));
            return 3.0 * sum + fac * s / (a * a.sqrt());
        }
        let (sx, sy, sz) = (x.sqrt(), y.sqrt(), z.sqrt());
        let l = sx * (sy + sz) + sy * sz;
        sum += fac / (sz * (z + l));
        fac *= 0.25;
        x = 0.25 * (x + l);
        y = 0.25 * (y + l);
        z = 0.25 * (z + l);
    }
    f64::NAN
}

/// Carlson's R_G, with the middle argument as pivot so no term cancels.
pub fn rg(x: f64, y: f64, z: f64) -> f64 {
    let mut v = [x, y, z];
    v.sort_by(|a, b| a.total_cmp(b));
    let (x, z, y) = (v[0], v[1], v[2]);
    0.5 * (z * rf(x, y, z) - (x - z) * (y - z) * rd(x, y, z) / 3.0 + (x * y / z).sqrt())
}

/// Complete elliptic integral of the first kind, parameter m = k².
pub fn ell_k(m: f64) -> f64 {
    rf(0.0, 1.0 - m, 1.0)
}

/// Complete elliptic integral of the second kind, parameter m = k².
pub fn ell_e(m: f64) -> f64 {
    rf(0.0, 1.0 - m, 1.0) - m / 3.0 * rd(0.0, 1.0 - m, 1.0)
}

/// Incomplete F(φ | m) and E(φ | m) for |φ| ≤ π/2 (m may exceed 1 while m·sin²φ < 1).
pub fn ell_fe(phi: f64, m: f64) -> (f64, f64) {
    let (s, c) = phi.sin_cos();
    let d = 1.0 - m * s * s;
    let f = s * rf(c * c, d, 1.0);
    (f, f - m / 3.0 * s * s * s * rd(c * c, d, 1.0))
}

/// Surface area of the ellipsoid with semi-axes a, b, c: 4π·abc·R_G(a⁻², b⁻², c⁻²) (DLMF 19.33.1).
pub fn ellipsoid_area(a: f64, b: f64, c: f64) -> f64 {
    4.0 * PI * a * b * c * rg(1.0 / (a * a), 1.0 / (b * b), 1.0 / (c * c))
}

/// Γ(x) for x > 0 (Lanczos, g = 7), about 15 digits.
pub fn gamma(x: f64) -> f64 {
    const C: [f64; 9] = [
        0.999_999_999_999_809_9, 676.520_368_121_885_1, -1_259.139_216_722_402_8, 771.323_428_777_653_1, -176.615_029_162_140_6,
        12.507_343_278_686_905, -0.138_571_095_265_720_12, 9.984_369_578_019_572e-6, 1.505_632_735_149_311_6e-7,
    ];
    if x < 0.5 {
        return PI / ((PI * x).sin() * gamma(1.0 - x));
    }
    let x = x - 1.0;
    let mut a = C[0];
    let t = x + 7.5;
    for (i, c) in C.iter().enumerate().skip(1) {
        a += c / (x + i as f64);
    }
    (TAU).sqrt() * t.powf(x + 0.5) * (-t).exp() * a
}

// --------------------------------------------------------------- quadrature

/// ∫ₐᵇ f by the tanh–sinh rule: near machine precision even with algebraic
/// singularities at the ends. `f(x, x − a, b − x)` receives both distances to
/// the ends exactly, so it can be evaluated next to an end without cancellation.
pub fn de(f: impl Fn(f64, f64, f64) -> f64, a: f64, b: f64) -> f64 {
    if a == b {
        return 0.0;
    }
    let h = 0.5 * (b - a);
    let term = |t: f64| -> f64 {
        let s = FRAC_PI_2 * t.sinh();
        let e = (2.0 * s).exp();
        let dl = 2.0 * h / (1.0 + 1.0 / e);
        let dr = 2.0 * h / (1.0 + e);
        let ch = s.cosh();
        let w = h * FRAC_PI_2 * t.cosh() / (ch * ch);
        if !(dl > 0.0 && dr > 0.0 && w.is_finite() && w > 0.0) {
            return 0.0;
        }
        let x = if t < 0.0 { a + dl } else { b - dr };
        w * f(x, dl, dr)
    };
    let tmax = 6.5;
    let mut sum: f64 = (-6..=6).map(|j| term(j as f64)).sum::<f64>();
    let mut step = 1.0;
    let mut prev = sum * step;
    for level in 1..=9 {
        step *= 0.5;
        let mut k = step;
        while k < tmax {
            sum += term(k) + term(-k);
            k += 2.0 * step;
        }
        let est = sum * step;
        if level >= 3 && (est - prev).abs() <= 1e-14 * est.abs().max(1e-300) {
            return est;
        }
        prev = est;
    }
    prev
}

/// Gauss–Legendre nodes and weights on [−1, 1].
pub fn gauss_legendre(n: usize) -> Vec<(f64, f64)> {
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let mut x = (PI * (i as f64 + 0.75) / (n as f64 + 0.5)).cos();
        let mut dp = 1.0;
        for _ in 0..100 {
            let (mut p0, mut p1) = (1.0, x);
            for k in 2..=n {
                let p2 = ((2 * k - 1) as f64 * x * p1 - (k - 1) as f64 * p0) / k as f64;
                p0 = p1;
                p1 = p2;
            }
            dp = n as f64 * (x * p1 - p0) / (x * x - 1.0);
            let dx = p1 / dp;
            x -= dx;
            if dx.abs() < 1e-16 {
                break;
            }
        }
        out.push((x, 2.0 / ((1.0 - x * x) * dp * dp)));
    }
    out
}

/// Area and enclosed-volume share (⅓∮ x·n dA) of a parametric patch on
/// [0, 1]², by n × n Gauss–Legendre with central-difference derivatives.
/// For the test of closed forms against the exact parametrization.
pub fn patch_measures(f: &dyn Fn(f64, f64) -> DVec3, n: usize) -> (f64, f64) {
    let gl = gauss_legendre(n);
    let h = 1e-6;
    let (mut area, mut vol) = (0.0, 0.0);
    for &(xu, wu) in &gl {
        for &(xv, wv) in &gl {
            let (u, v) = (0.5 * (xu + 1.0), 0.5 * (xv + 1.0));
            let fu = (f(u + h, v) - f(u - h, v)) / (2.0 * h);
            let fv = (f(u, v + h) - f(u, v - h)) / (2.0 * h);
            let n = fu.cross(fv);
            let w = 0.25 * wu * wv;
            area += w * n.length();
            vol += w * f(u, v).dot(n) / 3.0;
        }
    }
    (area, vol)
}

// ------------------------------------------------------------------ meshing

/// A parametric patch on [0, 1]².
pub type Pf = Box<dyn Fn(f64, f64) -> DVec3>;

/// A sheet `f(u, v)` on [0, 1]² with normals from the exact parametrization,
/// facing along ∂f/∂u × ∂f/∂v. Where the parametrization degenerates (a pole)
/// the normal is taken a hair inside the patch.
pub fn psurf(m: &mut TriMesh, nu: usize, nv: usize, f: &dyn Fn(f64, f64) -> DVec3) {
    let (nu, nv) = (nu.max(1), nv.max(1));
    let base = m.pos.len() as u32;
    let h = 1e-6;
    let normal = |u: f64, v: f64| -> DVec3 {
        let du = f((u + h).min(1.0), v) - f((u - h).max(0.0), v);
        let dv = f(u, (v + h).min(1.0)) - f(u, (v - h).max(0.0));
        let n = du.cross(dv);
        if n.length() > 1e-7 * du.length() * dv.length() && n.length() > 0.0 {
            n
        } else {
            DVec3::ZERO
        }
    };
    for j in 0..=nv {
        for i in 0..=nu {
            let (u, v) = (i as f64 / nu as f64, j as f64 / nv as f64);
            let mut n = normal(u, v);
            if n == DVec3::ZERO {
                let inward = |t: f64| if t < 0.5 { t + 1e-3 } else { t - 1e-3 };
                n = normal(inward(u), v);
                if n == DVec3::ZERO {
                    n = normal(u, inward(v));
                }
                if n == DVec3::ZERO {
                    n = normal(inward(u), inward(v));
                }
            }
            m.vertex_n(f(u, v), n);
        }
    }
    let id = |i: usize, j: usize| base + (j * (nu + 1) + i) as u32;
    for j in 0..nv {
        for i in 0..nu {
            m.quad(id(i, j), id(i + 1, j), id(i + 1, j + 1), id(i, j + 1));
        }
    }
}

/// A surface of revolution about z from a profile `t ↦ (ρ, z)`, t in [t0, t1].
/// Faces point outward when the profile runs bottom to top (or inward to the axis on a top cap).
pub fn spin(m: &mut TriMesh, prof: &dyn Fn(f64) -> (f64, f64), t0: f64, t1: f64, n: usize, segs: usize) {
    psurf(m, n, segs, &|u, v| {
        let (r, z) = prof(t0 + (t1 - t0) * u);
        let a = -TAU * v;
        DVec3::new(r * a.cos(), r * a.sin(), z)
    });
}

/// A flat disc of radius r at height z facing up (or down).
pub fn disc(m: &mut TriMesh, r: f64, z: f64, up: bool, segs: usize) {
    if up {
        spin(m, &|t| (r * (1.0 - t), z), 0.0, 1.0, 1, segs);
    } else {
        spin(m, &|t| (r * t, z), 0.0, 1.0, 1, segs);
    }
}

/// A circle of radius r about `c` in the plane spanned by e1, e2.
pub fn ring(c: DVec3, e1: DVec3, e2: DVec3, r: f64, n: usize) -> Vec<DVec3> {
    (0..n).map(|i| {
        let a = TAU * i as f64 / n as f64;
        c + (e1 * a.cos() + e2 * a.sin()) * r
    }).collect()
}

/// A horizontal circle at height z.
fn hcircle(r: f64, z: f64, n: usize) -> Vec<DVec3> {
    ring(DVec3::new(0.0, 0.0, z), DVec3::X, DVec3::Y, r, n)
}

/// Flip a patch mesh so its triangles face away from `inside` on average.
fn face_out(m: &mut TriMesh, inside: DVec3) {
    let s: f64 = m.tri.iter().map(|t| {
        let [a, b, c] = t.map(|i| m.pos[i as usize]);
        (b - a).cross(c - a).dot((a + b + c) / 3.0 - inside)
    }).sum();
    if s < 0.0 {
        m.flip();
    }
}

/// Merge vertices closer than `eps` (with neighbouring-cell lookup, so
/// points a rounding error apart always merge). Used to prove closure.
pub fn weld_near(m: &TriMesh, eps: f64) -> TriMesh {
    use std::collections::HashMap;
    let key = |p: DVec3| ((p.x / eps).floor() as i64, (p.y / eps).floor() as i64, (p.z / eps).floor() as i64);
    let mut cells: HashMap<(i64, i64, i64), Vec<u32>> = HashMap::new();
    let mut out = TriMesh::new();
    let mut remap = vec![0u32; m.pos.len()];
    for (i, p) in m.pos.iter().enumerate() {
        let k = key(*p);
        let mut found = None;
        'look: for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    if let Some(list) = cells.get(&(k.0 + dx, k.1 + dy, k.2 + dz)) {
                        for &j in list {
                            if (out.pos[j as usize] - *p).length() < eps {
                                found = Some(j);
                                break 'look;
                            }
                        }
                    }
                }
            }
        }
        remap[i] = found.unwrap_or_else(|| {
            let j = out.vertex(*p);
            cells.entry(k).or_default().push(j);
            j
        });
    }
    out.tri = m.tri.iter().map(|t| t.map(|i| remap[i as usize])).filter(|t| t[0] != t[1] && t[1] != t[2] && t[0] != t[2]).collect();
    out
}

fn tone_line(pts: Vec<DVec3>, closed: bool, tone: super::Tone) -> Line {
    Line { pts, closed, tone }
}

// ---------------------------------------------------------------- catalogue

#[allow(clippy::too_many_arguments)]
fn sp(id: &'static str, name: &'static str, family: &'static str, aka: &'static [&'static str], about: &'static str, params: Vec<Param>, build: fn(&P) -> Built) -> Spec {
    Spec { id, name, family, also: &[], aka, about, kind: Kind::Space, params, build }
}

pub fn specs() -> Vec<Spec> {
    let n = Param::num;
    vec![
        sp("sphere", "Sphere", BS, &["ball"], "Every point of its surface is the same distance r from the centre. Of all solids with a given surface area it holds the most volume.", vec![n("r", "Radius r", 0.2, 3.0, 0.01, 1.5)], sphere),
        sp("hemisphere", "Hemisphere", BS, &["half sphere"], "Half of a ball, cut by a plane through its centre: a dome on a flat disc.", vec![n("r", "Radius r", 0.2, 3.0, 0.01, 1.5)], hemisphere),
        sp("cylinder", "Cylinder", BS, &["circular cylinder"], "A right circular cylinder: a disc of radius r swept straight up through a height h.", vec![n("r", "Radius r", 0.1, 2.5, 0.01, 1.0), n("h", "Height h", 0.1, 5.0, 0.01, 2.5)], cylinder),
        sp("cone", "Cone", BS, &["circular cone"], "A right circular cone: every segment from the apex to a circle of radius r at depth h.", vec![n("r", "Base radius r", 0.1, 2.5, 0.01, 1.2), n("h", "Height h", 0.1, 5.0, 0.01, 2.5)], cone),
        sp("torus", "Torus", BS, &["donut", "doughnut", "ring torus"], "A circle of radius r swept around an axis at distance R from its centre. Pappus: volume and area are the circle's area and perimeter times the path 2πR.", vec![n("big", "Distance to the axis R", 0.6, 2.0, 0.01, 1.2), n("r", "Tube radius r", 0.05, 0.55, 0.01, 0.45)], torus),
        sp("egg", "Egg", BS, &["ovoid", "Hügelschäffer egg"], "The Hügelschäffer egg y² = b²(a² − x²)/(a² + 2dx + d²), turned about its long axis. The shift d moves the widest point toward the blunt end; d = 0 gives a spheroid.", vec![n("a", "Half-length a", 0.5, 3.0, 0.01, 1.5), n("b", "Half-width b", 0.3, 2.5, 0.01, 1.05), n("k", "Shift d / a", 0.0, 0.6, 0.01, 0.25)], egg),
        sp("capsule", "Capsule", BS, &["spherocylinder", "stadium of revolution"], "A cylinder capped by two hemispheres of the same radius: every point within r of a segment of length L.", vec![n("r", "Radius r", 0.1, 2.0, 0.01, 0.8), n("len", "Straight length L", 0.0, 4.0, 0.01, 2.0)], capsule),
        sp("oblate-spheroid", "Oblate spheroid", CS, &["oblate ellipsoid"], "An ellipse turned about its short axis: flattened at the poles, like the Earth.", vec![n("a", "Equatorial radius a", 0.3, 3.0, 0.01, 1.6), n("q", "Polar ratio c / a", 0.05, 0.99, 0.01, 0.55)], oblate),
        sp("prolate-spheroid", "Prolate spheroid", CS, &["prolate ellipsoid"], "An ellipse turned about its long axis: drawn out at the poles, like a rugby ball.", vec![n("a", "Equatorial radius a", 0.2, 2.0, 0.01, 0.85), n("q", "Polar ratio c / a", 1.01, 4.0, 0.01, 1.9)], prolate),
        sp("ellipsoid", "Ellipsoid", CS, &["triaxial ellipsoid"], "x²/a² + y²/b² + z²/c² = 1. Its area needs elliptic integrals; here through Carlson's symmetric form 4π·abc·R_G(a⁻², b⁻², c⁻²).", vec![n("a", "Semi-axis a", 0.2, 3.0, 0.01, 1.8), n("b", "Semi-axis b", 0.2, 3.0, 0.01, 1.2), n("c", "Semi-axis c", 0.2, 3.0, 0.01, 0.8)], ellipsoid),
        sp("paraboloid", "Paraboloid", CS, &["paraboloid of revolution", "elliptic paraboloid"], "z = kρ², a parabola turned about its axis, drawn up to height h. Light along the axis reflects through the focus at height 1/(4k).", vec![n("k", "Curvature k", 0.1, 3.0, 0.01, 0.6), n("h", "Height h", 0.2, 4.0, 0.01, 2.2)], paraboloid),
        sp("hyperboloid-of-one-sheet", "Hyperboloid of one sheet", CS, &["hyperboloid", "cooling tower"], "(x² + y²)/a² − z²/c² = 1. Curved everywhere, yet ruled twice over by straight lines: two families pass through every point.", vec![n("a", "Waist radius a", 0.2, 2.0, 0.01, 0.8), n("c", "Axis scale c", 0.2, 3.0, 0.01, 1.0), n("h", "Half-height h", 0.2, 3.0, 0.01, 1.4)], hyperboloid1),
        sp("hyperboloid-of-two-sheets", "Hyperboloid of two sheets", CS, &["two-sheeted hyperboloid"], "z²/c² − (x² + y²)/a² = 1: two separate bowls facing away from each other across a gap of 2c.", vec![n("a", "Radius scale a", 0.2, 2.0, 0.01, 0.8), n("c", "Vertex distance c", 0.1, 2.0, 0.01, 0.5), n("h", "Depth of each bowl h", 0.2, 3.0, 0.01, 1.3)], hyperboloid2),
        sp("hyperbolic-paraboloid", "Hyperbolic paraboloid", CS, &["saddle", "saddle surface"], "z = (x² − y²)/(2c): curving up one way and down the other, with negative curvature everywhere and two families of straight lines on it.", vec![n("c", "Scale c", 0.3, 3.0, 0.01, 1.0), n("rad", "Drawn radius R", 0.3, 3.0, 0.01, 1.7)], saddle),
        sp("double-cone", "Double cone", CS, &["bicone", "dicone"], "Two equal cones joined base to base.", vec![n("r", "Radius r", 0.1, 2.5, 0.01, 1.1), n("h", "Height of each cone h", 0.1, 3.0, 0.01, 1.3)], double_cone),
        sp("spherical-cap", "Spherical cap", CS, &["spherical dome"], "The part of a ball cut off by a plane, at height h from the plane to the top. Archimedes: its curved area is 2πRh, the same as the band of the circumscribed cylinder.", vec![n("big", "Sphere radius R", 0.2, 3.0, 0.01, 1.6), n("q", "Height h / R", 0.02, 2.0, 0.01, 0.7)], cap),
        sp("spherical-wedge", "Spherical wedge", CS, &["ungula", "spherical sector of a lune"], "The part of a ball between two half-planes through a diameter, like a segment of an orange. Its curved face is a lune.", vec![n("r", "Radius R", 0.2, 3.0, 0.01, 1.5), n("ang", "Angle α (degrees)", 5.0, 355.0, 1.0, 70.0)], wedge),
        sp("catenoid", "Catenoid", CS, &[], "A catenary turned about its directrix: the soap film between two rings. A minimal surface; the slider bends it isometrically into the helicoid through the associate family.", vec![n("c", "Waist radius c", 0.2, 2.0, 0.01, 0.8), n("v", "Extent v", 0.3, 2.0, 0.01, 1.3), n("bend", "Bend to helicoid", 0.0, 1.0, 0.01, 0.0)], catenoid),
        sp("helicoid", "Helicoid", CS, &["screw surface"], "Lines through an axis, rising as they turn: a spiral ramp. A ruled minimal surface, locally isometric to the catenoid; the slider bends it back.", vec![n("c", "Scale c", 0.2, 2.0, 0.01, 0.8), n("v", "Extent v", 0.3, 2.0, 0.01, 1.3), n("bend", "Bend to helicoid", 0.0, 1.0, 0.01, 1.0)], catenoid),
        sp("gyroid", "Gyroid", CS, &["Schoen gyroid", "G surface"], "Schoen's triply periodic minimal surface, computed exactly from its Weierstrass data: the Bonnet associate of the Schwarz D surface at θ = arctan(K(1/4)/K(3/4)). It splits space into two interwoven labyrinths.", vec![Param::int("cells", "Cubic cells per side", 1, 2, 1)], gyroid),
        sp("superellipsoid", "Superellipsoid", CS, &["superquadric"], "(|x/a|^(2/e₂) + |y/b|^(2/e₂))^(e₂/e₁) + |z/c|^(2/e₁) = 1. Small exponents square it off toward a box, 1 gives an ellipsoid, 2 an octahedron, larger ones pinch it into a star.", vec![n("e1", "Exponent e₁ (vertical)", 0.1, 3.0, 0.01, 0.4), n("e2", "Exponent e₂ (around)", 0.1, 3.0, 0.01, 0.4), n("a", "Semi-axis a", 0.3, 2.5, 0.01, 1.4), n("b", "Semi-axis b", 0.3, 2.5, 0.01, 1.4), n("c", "Semi-axis c", 0.3, 2.5, 0.01, 1.2)], superellipsoid),
        sp("superegg", "Superegg", CS, &["Piet Hein's superegg", "super-egg"], "Piet Hein's solid |ρ/R|^t + |z/H|^t = 1, here with t = 2.5 by default: a superellipse turned about its long axis. It stands on either end.", vec![n("r", "Radius R", 0.3, 2.0, 0.01, 1.0), n("h", "Half-height H", 0.3, 3.0, 0.01, 1.33), n("t", "Exponent t", 1.2, 10.0, 0.01, 2.5)], superegg),
        sp("oloid", "Oloid", CS, &[], "The convex hull of two equal circles in perpendicular planes, each through the other's centre. Its surface is developable, and it rolls with every point of it touching the floor.", vec![n("r", "Circle radius r", 0.2, 2.0, 0.01, 1.2)], oloid),
        sp("sphericon", "Sphericon", CS, &[], "A double cone with a 90° apex, cut through its axis, one half turned a quarter turn and glued back. It rolls along a wobbling path with every point of its surface touching the floor.", vec![n("r", "Radius r", 0.2, 2.5, 0.01, 1.4)], sphericon),
        sp("steinmetz-solid", "Steinmetz solid", CS, &["bicylinder", "tricylinder"], "The common part of two or three equal cylinders crossing at right angles. Archimedes and Zu Chongzhi found its volume without calculus.", vec![n("r", "Radius r", 0.2, 2.0, 0.01, 1.3), Param::choice("n", "Cylinders", &["Two cylinders", "Three cylinders"], 0)], steinmetz),
        sp("reuleaux-tetrahedron", "Reuleaux tetrahedron", CS, &[], "The common part of four balls of radius a centred at the corners of a regular tetrahedron of edge a. Despite its look its width is not quite constant.", vec![n("a", "Edge a", 0.5, 3.5, 0.01, 2.4)], reuleaux_tetrahedron),
        sp("meissner-body", "Meissner body", CS, &["Meissner tetrahedron", "Meissner solid"], "A Reuleaux tetrahedron with three edges rounded off by surfaces of revolution, which makes its width constant. Thought to hold the least volume of all bodies of a given constant width.", vec![n("a", "Width a", 0.5, 3.5, 0.01, 2.4), Param::choice("ver", "Rounded edges", &["Three meeting at a corner", "Three around a face"], 0)], meissner),
        sp("gomboc", "Gömböc", CS, &["gomboc", "mono-monostatic body"], "A convex body with exactly one stable and one unstable resting point: set down any way, it rolls to the same position. This one has a closed-form surface r = 1 + ε·sin θ·cos(φ − 2πF(θ)).", gomboc_params(), gomboc),
        sp("horn-torus", "Horn torus", CS, &[], "A torus whose tube radius equals its distance from the axis: the hole closes to a single point.", vec![n("r", "Radius r", 0.2, 1.5, 0.01, 0.8)], horn_torus),
        sp("spindle-torus", "Spindle torus", CS, &["self-intersecting torus"], "A torus whose tube radius exceeds its distance from the axis, so the surface passes through itself: an outer apple around an inner lemon.", vec![n("r", "Tube radius r", 0.3, 2.0, 0.01, 1.2), n("q", "Axis distance R / r", 0.05, 0.95, 0.01, 0.5)], spindle_torus),
        sp("gabriels-horn", "Gabriel's horn", CS, &["Torricelli's trumpet"], "y = 1/x for x ≥ 1 turned about the x axis. As the length grows its volume tends to π while its area grows without bound.", vec![n("len", "Length L", 1.5, 100.0, 0.1, 8.0).log()], gabriels_horn),
        sp("pseudosphere", "Pseudosphere", CS, &["tractricoid"], "A tractrix turned about its asymptote. Its Gaussian curvature is −1/R² at every point: the classical model of a piece of the hyperbolic plane.", vec![n("r", "Radius R", 0.3, 2.0, 0.01, 1.0), n("t", "Drawn extent", 1.0, 5.0, 0.01, 3.0)], pseudosphere),
    ]
}

// ------------------------------------------------------------- basic solids

/// Segments around a circle: enough that silhouettes stay round on a large screen.
const SEGS: usize = 192;

fn solid(m: TriMesh) -> Built {
    let mut b = Built::new(Kind::Space);
    b.mesh = m;
    b.solid = true;
    b
}

fn sheet(m: TriMesh) -> Built {
    let mut b = Built::new(Kind::Space);
    b.mesh = m;
    b
}

fn sphere(p: &P) -> Built {
    let r = p.f("r");
    let mut m = TriMesh::new();
    spin(&mut m, &|t| (r * t.sin(), -r * t.cos()), 0.0, PI, 96, SEGS);
    let mut b = solid(m);
    b.lines.push(faint(hcircle(r, 0.0, SEGS), true));
    b.fact(Fact::vol("Volume", 4.0 / 3.0 * PI * r.powi(3)).exact("4/3·π·r³"));
    b.fact(Fact::area("Surface area", 4.0 * PI * r * r).exact("4π·r²"));
    b.fact(Fact::len("Diameter", 2.0 * r).exact("2r"));
    b.fact(Fact::num("Gaussian curvature", 1.0 / (r * r)).exact("1/r²"));
    b.note("Archimedes: the sphere has two thirds of the volume and of the total area of the cylinder around it.");
    b
}

fn hemisphere(p: &P) -> Built {
    let r = p.f("r");
    let z0 = -0.5 * r;
    let mut m = TriMesh::new();
    spin(&mut m, &|t| (r * t.cos(), z0 + r * t.sin()), 0.0, FRAC_PI_2, 48, SEGS);
    disc(&mut m, r, z0, false, SEGS);
    let mut b = solid(m);
    b.lines.push(ink(hcircle(r, z0, SEGS), true));
    b.fact(Fact::vol("Volume", 2.0 / 3.0 * PI * r.powi(3)).exact("2/3·π·r³"));
    b.fact(Fact::area("Curved area", 2.0 * PI * r * r).exact("2π·r²"));
    b.fact(Fact::area("Total surface area", 3.0 * PI * r * r).exact("3π·r²"));
    b.fact(Fact::len("Centroid above the base", 3.0 * r / 8.0).exact("3r/8"));
    b
}

fn cylinder(p: &P) -> Built {
    let (r, h) = (p.f("r"), p.f("h"));
    let mut m = TriMesh::new();
    spin(&mut m, &|t| (r, t), -0.5 * h, 0.5 * h, 8, SEGS);
    disc(&mut m, r, 0.5 * h, true, SEGS);
    disc(&mut m, r, -0.5 * h, false, SEGS);
    let mut b = solid(m);
    b.lines.push(ink(hcircle(r, 0.5 * h, SEGS), true));
    b.lines.push(ink(hcircle(r, -0.5 * h, SEGS), true));
    b.fact(Fact::vol("Volume", PI * r * r * h).exact("π·r²·h"));
    b.fact(Fact::area("Lateral area", TAU * r * h).exact("2π·r·h"));
    b.fact(Fact::area("Total surface area", TAU * r * (r + h)).exact("2π·r(r + h)"));
    b
}

fn cone(p: &P) -> Built {
    let (r, h) = (p.f("r"), p.f("h"));
    let s = (r * r + h * h).sqrt();
    let mut m = TriMesh::new();
    spin(&mut m, &|t| (r * (1.0 - t), -0.5 * h + h * t), 0.0, 1.0, 48, SEGS);
    disc(&mut m, r, -0.5 * h, false, SEGS);
    let mut b = solid(m);
    b.lines.push(ink(hcircle(r, -0.5 * h, SEGS), true));
    b.fact(Fact::vol("Volume", PI * r * r * h / 3.0).exact("π·r²·h/3"));
    b.fact(Fact::len("Slant height", s).exact("√(r² + h²)"));
    b.fact(Fact::area("Lateral area", PI * r * s).exact("π·r·√(r² + h²)"));
    b.fact(Fact::area("Total surface area", PI * r * (r + s)).exact("π·r(r + √(r² + h²))"));
    b.fact(Fact::deg("Apex half-angle", (r / h).atan()).exact("arctan(r/h)"));
    b.fact(Fact::len("Centroid above the base", h / 4.0).exact("h/4"));
    b
}

/// A torus about z, outward normals, tube angle starting on the outer equator.
fn torus_mesh(m: &mut TriMesh, big: f64, r: f64, nu: usize, nv: usize) {
    psurf(m, nu, nv, &|u, v| {
        let (a, c) = (TAU * u, -TAU * v);
        let rho = big + r * a.cos();
        DVec3::new(rho * c.cos(), rho * c.sin(), r * a.sin())
    });
}

fn torus(p: &P) -> Built {
    let (big, r) = (p.f("big"), p.f("r"));
    let mut m = TriMesh::new();
    torus_mesh(&mut m, big, r, 72, SEGS);
    let mut b = solid(m);
    b.lines.push(faint(hcircle(big, 0.0, SEGS), true));
    b.fact(Fact::vol("Volume", 2.0 * PI * PI * big * r * r).exact("2π²·R·r²"));
    b.fact(Fact::area("Surface area", 4.0 * PI * PI * big * r).exact("4π²·R·r"));
    b.fact(Fact::len("Outer radius", big + r).exact("R + r"));
    b.fact(Fact::len("Hole radius", big - r).exact("R − r"));
    b.fact(Fact::count("Genus", 1));
    b.fact(Fact::count("Euler characteristic", 0));
    b.fact(Fact::num("Total Gaussian curvature", 0.0).exact("∫K dA = 0"));
    b
}

/// Hügelschäffer egg profile: (ρ, z) with z = −a·cos t, so the poles are smooth.
fn egg_profile(a: f64, b: f64, d: f64, t: f64) -> (f64, f64) {
    let x = -a * t.cos();
    (a * b * t.sin() / (a * a + d * d + 2.0 * d * x).sqrt(), x)
}

/// Volume and area of the egg by adaptive quadrature of the exact curve.
pub fn egg_measures(a: f64, b: f64, d: f64) -> (f64, f64) {
    let vol = PI * b * b * kit::integrate(|x| (a * a - x * x) / (a * a + d * d + 2.0 * d * x), -a, a);
    let area = TAU * kit::integrate(|t| {
        let (s, c) = t.sin_cos();
        let w = a * a + d * d - 2.0 * a * d * c;
        let rho = a * b * s / w.sqrt();
        let drho = a * b * (c * w - a * d * s * s) / (w * w.sqrt());
        rho * (drho * drho + a * a * s * s).sqrt()
    }, 0.0, PI);
    (vol, area)
}

fn egg(p: &P) -> Built {
    let (a, bb, d) = (p.f("a"), p.f("b"), p.f("k") * p.f("a"));
    let mut m = TriMesh::new();
    spin(&mut m, &|t| egg_profile(a, bb, d, t), 0.0, PI, 128, SEGS);
    let mut b = solid(m);
    let (vol, area) = egg_measures(a, bb, d);
    // dρ²/dx = 0 factors as (dx + a²)(x + d) = 0: the widest circle is at x = −d, radius b.
    b.lines.push(faint(hcircle(bb, -d, SEGS), true));
    b.fact(Fact::vol("Volume", vol).exact("π·b²·∫(a² − x²)/(a² + 2dx + d²) dx, by quadrature"));
    b.fact(Fact::area("Surface area", area).exact("2π∫y ds, by quadrature"));
    b.fact(Fact::len("Length", 2.0 * a).exact("2a"));
    b.fact(Fact::len("Greatest width", 2.0 * bb).exact("2b"));
    b.fact(Fact::len("Widest point below the middle", d).exact("d"));
    b.note("The widest circle sits a distance d below the middle, toward the blunt end, and is always 2b across.");
    b
}

fn capsule(p: &P) -> Built {
    let (r, l) = (p.f("r"), p.f("len"));
    let h = 0.5 * l;
    let mut m = TriMesh::new();
    spin(&mut m, &|t| (r * t.sin(), -h - r * t.cos()), 0.0, FRAC_PI_2, 40, SEGS);
    if l > 0.0 {
        spin(&mut m, &|t| (r, t), -h, h, 8, SEGS);
    }
    spin(&mut m, &|t| (r * t.cos(), h + r * t.sin()), 0.0, FRAC_PI_2, 40, SEGS);
    let mut b = solid(m);
    b.lines.push(faint(hcircle(r, h, SEGS), true));
    b.lines.push(faint(hcircle(r, -h, SEGS), true));
    b.fact(Fact::vol("Volume", PI * r * r * l + 4.0 / 3.0 * PI * r.powi(3)).exact("π·r²·L + 4/3·π·r³"));
    b.fact(Fact::area("Surface area", TAU * r * l + 4.0 * PI * r * r).exact("2π·r·L + 4π·r²"));
    b.fact(Fact::len("Overall length", l + 2.0 * r).exact("L + 2r"));
    b
}

// ------------------------------------------------------------------ quadrics

/// Ellipsoid surface (a along x, b along y, c along z), poles on z, outward.
fn ellipsoid_mesh(m: &mut TriMesh, a: f64, b: f64, c: f64) {
    psurf(m, 96, SEGS, &|u, v| {
        let (t, f) = (PI * u, -TAU * v);
        DVec3::new(a * t.sin() * f.cos(), b * t.sin() * f.sin(), -c * t.cos())
    });
}

/// Colour by Gaussian curvature K = 1/(a²b²c²(x²/a⁴ + y²/b⁴ + z²/c⁴)²), on a log scale.
fn color_ellipsoid_k(m: &mut TriMesh, a: f64, b: f64, c: f64) -> (f64, f64) {
    let k = |p: DVec3| 1.0 / ((a * b * c).powi(2) * (p.x * p.x / a.powi(4) + p.y * p.y / b.powi(4) + p.z * p.z / c.powi(4)).powi(2));
    let mut ax = [a, b, c];
    ax.sort_by(|x, y| x.total_cmp(y));
    let (kmin, kmax) = (ax[0] * ax[0] / (ax[1] * ax[2]).powi(2), ax[2] * ax[2] / (ax[0] * ax[1]).powi(2));
    let span = (kmax / kmin).ln().max(1e-9);
    m.color_by(|p| (k(p) / kmin).ln() / span);
    (kmin, kmax)
}

fn spheroid(a: f64, c: f64, oblate: bool) -> Built {
    let mut m = TriMesh::new();
    ellipsoid_mesh(&mut m, a, a, c);
    let (kmin, kmax) = color_ellipsoid_k(&mut m, a, a, c);
    let mut b = solid(m);
    b.lines.push(faint(hcircle(a, 0.0, SEGS), true));
    b.fact(Fact::vol("Volume", 4.0 / 3.0 * PI * a * a * c).exact("4/3·π·a²·c"));
    if oblate {
        let e = (1.0 - c * c / (a * a)).sqrt();
        b.fact(Fact::area("Surface area", TAU * a * a * (1.0 + (1.0 - e * e) / e * e.atanh())).exact("2π·a²·(1 + (1 − e²)/e · artanh e)"));
        b.fact(Fact::num("Eccentricity e", e).exact("√(1 − c²/a²)"));
    } else {
        let e = (1.0 - a * a / (c * c)).sqrt();
        b.fact(Fact::area("Surface area", TAU * a * a * (1.0 + c / (a * e) * e.asin())).exact("2π·a²·(1 + c/(a·e) · arcsin e)"));
        b.fact(Fact::num("Eccentricity e", e).exact("√(1 − a²/c²)"));
    }
    b.fact(Fact::num("Gaussian curvature, least", kmin));
    b.fact(Fact::num("Gaussian curvature, greatest", kmax));
    b.note("Colour shows Gaussian curvature, from least (one end of the ramp) to greatest.");
    b
}

fn oblate(p: &P) -> Built {
    spheroid(p.f("a"), p.f("a") * p.f("q"), true)
}

fn prolate(p: &P) -> Built {
    spheroid(p.f("a"), p.f("a") * p.f("q"), false)
}

fn ellipsoid(p: &P) -> Built {
    let (a, bb, c) = (p.f("a"), p.f("b"), p.f("c"));
    let mut m = TriMesh::new();
    ellipsoid_mesh(&mut m, a, bb, c);
    let (kmin, kmax) = color_ellipsoid_k(&mut m, a, bb, c);
    let mut b = solid(m);
    let n = SEGS;
    b.lines.push(faint(ring(DVec3::ZERO, DVec3::X * a, DVec3::Y * bb, 1.0, n), true));
    b.lines.push(faint(ring(DVec3::ZERO, DVec3::X * a, DVec3::Z * c, 1.0, n), true));
    b.lines.push(faint(ring(DVec3::ZERO, DVec3::Y * bb, DVec3::Z * c, 1.0, n), true));
    b.fact(Fact::vol("Volume", 4.0 / 3.0 * PI * a * bb * c).exact("4/3·π·a·b·c"));
    b.fact(Fact::area("Surface area", ellipsoid_area(a, bb, c)).exact("4π·abc·R_G(a⁻², b⁻², c⁻²)"));
    b.fact(Fact::num("Gaussian curvature, least", kmin));
    b.fact(Fact::num("Gaussian curvature, greatest", kmax));
    b.note("R_G is Carlson's symmetric elliptic integral; it reduces to the spheroid formulas when two axes are equal.");
    b.note("Colour shows Gaussian curvature.");
    b
}

fn paraboloid(p: &P) -> Built {
    let (k, h) = (p.f("k"), p.f("h"));
    let rm = (h / k).sqrt();
    let z0 = -0.5 * h;
    let mut m = TriMesh::new();
    spin(&mut m, &|t| (rm * t, z0 + k * rm * rm * t * t), 0.0, 1.0, 64, SEGS);
    let mut b = sheet(m);
    b.lines.push(ink(hcircle(rm, z0 + h, SEGS), true));
    b.lines.push(faint(vec![DVec3::new(0.0, 0.0, z0), DVec3::new(0.0, 0.0, z0 + h)], false));
    b.points.push(DVec3::new(0.0, 0.0, z0 + 0.25 / k));
    b.fact(Fact::area("Area of the drawn bowl", PI / (6.0 * k * k) * ((1.0 + 4.0 * k * h).powf(1.5) - 1.0)).exact("π/(6k²)·((1 + 4kh)^(3/2) − 1)"));
    b.fact(Fact::vol("Volume of the bowl up to the rim", PI * h * h / (2.0 * k)).exact("π·h²/(2k)"));
    b.fact(Fact::len("Rim radius", rm).exact("√(h/k)"));
    b.fact(Fact::len("Focal length", 0.25 / k).exact("1/(4k)"));
    b.note("The bowl holds half the volume of the cylinder around it (Archimedes). The point marks the focus.");
    b
}

fn hyperboloid1(p: &P) -> Built {
    let (a, c, h) = (p.f("a"), p.f("c"), p.f("h"));
    let rho = |z: f64| a * (1.0 + z * z / (c * c)).sqrt();
    let mut m = TriMesh::new();
    spin(&mut m, &|z| (rho(z), z), -h, h, 96, SEGS);
    let mut b = sheet(m);
    b.lines.push(ink(hcircle(rho(h), h, SEGS), true));
    b.lines.push(ink(hcircle(rho(-h), -h, SEGS), true));
    b.lines.push(faint(hcircle(a, 0.0, SEGS), true));
    // The two families of straight lines.
    let s = h / c;
    for fam in [1.0, -1.0] {
        for i in 0..24 {
            let f = TAU * i as f64 / 24.0;
            let (sf, cf) = f.sin_cos();
            let at = |t: f64| DVec3::new(a * (cf - fam * t * sf), a * (sf + fam * t * cf), c * t);
            b.lines.push(faint(vec![at(-s), at(s)], false));
        }
    }
    let area = TAU * kit::integrate(|z| (a * a * (1.0 + z * z / (c * c)) + (a * a * z / (c * c)).powi(2)).sqrt(), -h, h);
    b.fact(Fact::area("Area of the drawn part", area).exact("2π∫ρ√(1 + ρ′²) dz, by quadrature"));
    b.fact(Fact::vol("Volume between the end planes", PI * a * a * (2.0 * h + 2.0 * h.powi(3) / (3.0 * c * c))).exact("2π·a²·h·(1 + h²/(3c²))"));
    b.fact(Fact::len("Waist radius", a).exact("a"));
    b.fact(Fact::num("Gaussian curvature at the waist", -1.0 / (c * c)).exact("−1/c²"));
    b.fact(Fact::text("Ruled", "doubly: two straight lines through every point"));
    b
}

fn hyperboloid2(p: &P) -> Built {
    let (a, c, h) = (p.f("a"), p.f("c"), p.f("h"));
    let tm = ((c + h) / c).acosh();
    let mut m = TriMesh::new();
    spin(&mut m, &|t| (a * t.sinh(), c * t.cosh()), 0.0, tm, 64, SEGS);
    spin(&mut m, &|t| (a * t.sinh(), -c * t.cosh()), tm, 0.0, 64, SEGS);
    let mut b = sheet(m);
    let rr = a * tm.sinh();
    b.lines.push(ink(hcircle(rr, c + h, SEGS), true));
    b.lines.push(ink(hcircle(rr, -c - h, SEGS), true));
    // The asymptotic cone.
    for i in 0..12 {
        let f = TAU * i as f64 / 12.0;
        let z = c + h;
        let d = DVec3::new(a * f.cos(), a * f.sin(), c) * (z / c);
        b.lines.push(faint(vec![-d, d], false));
    }
    let one = TAU * kit::integrate(|t| a * t.sinh() * (a * a * t.cosh().powi(2) + c * c * t.sinh().powi(2)).sqrt(), 0.0, tm);
    let z1 = c + h;
    let bowl = PI * a * a * ((z1.powi(3) - c.powi(3)) / (3.0 * c * c) - h);
    b.fact(Fact::area("Area of each drawn sheet", one).exact("2π∫ρ ds, by quadrature"));
    b.fact(Fact::area("Area of both", 2.0 * one));
    b.fact(Fact::vol("Volume of each bowl up to its rim", bowl).exact("π·a²·((z₁³ − c³)/(3c²) − h), z₁ = c + h"));
    b.fact(Fact::len("Gap between the vertices", 2.0 * c).exact("2c"));
    b.fact(Fact::deg("Asymptotic cone half-angle", (a / c).atan()).exact("arctan(a/c)"));
    b.fact(Fact::num("Gaussian curvature at a vertex", c * c / a.powi(4)).exact("c²/a⁴"));
    b
}

fn saddle(p: &P) -> Built {
    let (c, rr) = (p.f("c"), p.f("rad"));
    let z = |x: f64, y: f64| (x * x - y * y) / (2.0 * c);
    let mut m = TriMesh::new();
    psurf(&mut m, 64, SEGS, &|u, v| {
        let (r, f) = (rr * u, -TAU * v);
        let (x, y) = (r * f.cos(), r * f.sin());
        DVec3::new(x, y, z(x, y))
    });
    // K = −1/(c²(1 + ρ²/c²)²): colour by its size relative to the centre.
    m.color_by(|q| 1.0 / (1.0 + (q.x * q.x + q.y * q.y) / (c * c)).powi(2));
    let mut b = sheet(m);
    let rim: Vec<DVec3> = (0..SEGS).map(|i| {
        let f = TAU * i as f64 / SEGS as f64;
        let (x, y) = (rr * f.cos(), rr * f.sin());
        DVec3::new(x, y, z(x, y))
    }).collect();
    b.lines.push(ink(rim, true));
    for fam in [1.0, -1.0] {
        for i in 1..12 {
            let k = -2f64.sqrt() * rr + 2.0 * 2f64.sqrt() * rr * i as f64 / 12.0;
            let w = (2.0 * rr * rr - k * k).max(0.0).sqrt();
            let pts = kit::sample(|t| {
                let (x, y) = (0.5 * (k + t), 0.5 * fam * (k - t));
                DVec3::new(x, y, z(x, y))
            }, -w, w, 1);
            b.lines.push(faint(pts, false));
        }
    }
    b.fact(Fact::area("Area over the disc ρ ≤ R", TAU * c * c / 3.0 * ((1.0 + rr * rr / (c * c)).powf(1.5) - 1.0)).exact("2π·c²/3·((1 + R²/c²)^(3/2) − 1)"));
    b.fact(Fact::num("Gaussian curvature at the centre", -1.0 / (c * c)).exact("−1/c²"));
    b.fact(Fact::num("Gaussian curvature at the rim", -1.0 / (c * c * (1.0 + rr * rr / (c * c)).powi(2))).exact("−1/(c²(1 + R²/c²)²)"));
    b.fact(Fact::num("Mean curvature at the centre", 0.0).exact("0"));
    b.fact(Fact::text("Ruled", "doubly: along x + y = const and x − y = const"));
    b.note("Colour shows how strongly the surface curves (|K|), greatest at the centre.");
    b
}

fn double_cone(p: &P) -> Built {
    let (r, h) = (p.f("r"), p.f("h"));
    let s = (r * r + h * h).sqrt();
    let mut m = TriMesh::new();
    spin(&mut m, &|t| (r * t, -h + h * t), 0.0, 1.0, 40, SEGS);
    spin(&mut m, &|t| (r * (1.0 - t), h * t), 0.0, 1.0, 40, SEGS);
    let mut b = solid(m);
    b.lines.push(ink(hcircle(r, 0.0, SEGS), true));
    b.fact(Fact::vol("Volume", 2.0 * PI * r * r * h / 3.0).exact("2π·r²·h/3"));
    b.fact(Fact::area("Surface area", TAU * r * s).exact("2π·r·√(r² + h²)"));
    b.fact(Fact::deg("Apex half-angle", (r / h).atan()).exact("arctan(r/h)"));
    b
}

fn cap(p: &P) -> Built {
    let big = p.f("big");
    let h = p.f("q") * big;
    let al = ((big - h) / big).clamp(-1.0, 1.0).acos();
    let zc = 0.5 * h - big;
    let base = (h * (2.0 * big - h)).max(0.0).sqrt();
    let mut m = TriMesh::new();
    spin(&mut m, &|t| {
        let a = al * (1.0 - t);
        (big * a.sin(), zc + big * a.cos())
    }, 0.0, 1.0, 64, SEGS);
    disc(&mut m, base, -0.5 * h, false, SEGS);
    let mut b = solid(m);
    b.lines.push(ink(hcircle(base, -0.5 * h, SEGS), true));
    b.fact(Fact::vol("Volume", PI * h * h * (3.0 * big - h) / 3.0).exact("π·h²(3R − h)/3"));
    b.fact(Fact::area("Curved area", TAU * big * h).exact("2π·R·h"));
    b.fact(Fact::area("Base area", PI * base * base).exact("π·h(2R − h)"));
    b.fact(Fact::area("Total surface area", TAU * big * h + PI * base * base));
    b.fact(Fact::len("Base radius", base).exact("√(h(2R − h))"));
    b
}

fn wedge(p: &P) -> Built {
    let r = p.f("r");
    let al = p.f("ang").to_radians();
    let (f0, f1) = (-0.5 * al, 0.5 * al);
    let nf = ((SEGS as f64 * al / TAU).ceil() as usize).max(8);
    let mut m = TriMesh::new();
    let mut lune = TriMesh::new();
    psurf(&mut lune, 96, nf, &|u, v| {
        let (t, f) = (PI * u, f0 + al * v);
        DVec3::new(r * t.sin() * f.cos(), r * t.sin() * f.sin(), r * t.cos())
    });
    let inside = DVec3::new(0.5 * r, 0.0, 0.0);
    face_out(&mut lune, inside);
    m.append(&lune);
    for f in [f0, f1] {
        let mut half = TriMesh::new();
        psurf(&mut half, 96, 24, &|u, s| {
            let t = PI * u;
            DVec3::new(s * r * t.sin() * f.cos(), s * r * t.sin() * f.sin(), s * r * t.cos())
        });
        face_out(&mut half, inside);
        m.append(&half);
    }
    let mut b = solid(m);
    for f in [f0, f1] {
        b.lines.push(ink(kit::sample(|t| DVec3::new(r * t.sin() * f.cos(), r * t.sin() * f.sin(), r * t.cos()), 0.0, PI, 96), false));
    }
    b.lines.push(ink(vec![DVec3::new(0.0, 0.0, -r), DVec3::new(0.0, 0.0, r)], false));
    b.fact(Fact::vol("Volume", 2.0 / 3.0 * al * r.powi(3)).exact("2/3·α·R³"));
    b.fact(Fact::area("Lune area", 2.0 * al * r * r).exact("2α·R²"));
    b.fact(Fact::area("Total surface area", 2.0 * al * r * r + PI * r * r).exact("2α·R² + π·R²"));
    b.fact(Fact::deg("Angle α", al));
    b
}

// ---------------------------------------------- catenoid and helicoid family

/// The associate family: α = π/2 is the catenoid, α = 0 the helicoid.
/// Every member has the metric c²·cosh²v·(du² + dv²), so they are isometric.
pub fn assoc(c: f64, al: f64, u: f64, v: f64) -> DVec3 {
    let (sa, ca) = al.sin_cos();
    let (su, cu) = u.sin_cos();
    DVec3::new(c * (ca * v.sinh() * su + sa * v.cosh() * cu), c * (-ca * v.sinh() * cu + sa * v.cosh() * su), c * (u * ca + v * sa))
}

fn catenoid(p: &P) -> Built {
    let (c, vm, bend) = (p.f("c"), p.f("v"), p.f("bend"));
    let al = FRAC_PI_2 * (1.0 - bend);
    let f = |u: f64, v: f64| assoc(c, al, -PI + TAU * u, -vm + 2.0 * vm * v);
    let mut m = TriMesh::new();
    psurf(&mut m, SEGS, 96, &f);
    // Gaussian curvature −1/(c²cosh⁴v): colour by its size, greatest on the waist.
    let mut val = Vec::with_capacity(m.pos.len());
    for j in 0..=96 {
        let v = -vm + 2.0 * vm * j as f64 / 96.0;
        for _ in 0..=SEGS {
            val.push(v.cosh().powi(-4) as f32);
        }
    }
    m.val = val;
    let mut b = sheet(m);
    for v in [0.0, 1.0] {
        b.lines.push(ink(kit::sample(|u| f(u, v), 0.0, 1.0, SEGS), false));
    }
    b.lines.push(faint(kit::sample(|u| f(u, 0.5), 0.0, 1.0, SEGS), false));
    b.fact(Fact::area("Area", PI * c * c * (2.0 * vm + (2.0 * vm).sinh())).exact("π·c²·(2v + sinh 2v), the same at every bend"));
    b.fact(Fact::num("Mean curvature", 0.0).exact("0 everywhere"));
    b.fact(Fact::num("Gaussian curvature on the middle line", -1.0 / (c * c)).exact("−1/(c²·cosh⁴v)"));
    b.fact(Fact::num("Total curvature of the drawn piece", -4.0 * PI * vm.tanh()).exact("∫K dA = −4π·tanh v"));
    b.fact(Fact::deg("Associate angle α", al));
    if bend < 1e-9 {
        b.fact(Fact::len("Waist radius", c).exact("c"));
        b.fact(Fact::len("Rim radius", c * vm.cosh()).exact("c·cosh v"));
    } else if bend > 1.0 - 1e-9 {
        b.fact(Fact::len("Rise per turn", TAU * c).exact("2π·c"));
    }
    b.note("x = cos α·(helicoid) + sin α·(catenoid): bending changes no lengths on the surface, so area and curvature stay put while the shape turns from one into the other.");
    b.note("Colour shows |K|, greatest along the middle line.");
    b
}

// -------------------------------------------------------------- tori, horns

fn horn_torus(p: &P) -> Built {
    let r = p.f("r");
    let mut m = TriMesh::new();
    torus_mesh(&mut m, r, r, 96, SEGS);
    let mut b = solid(m);
    b.lines.push(faint(hcircle(r, 0.0, SEGS), true));
    b.points.push(DVec3::ZERO);
    b.fact(Fact::vol("Volume", 2.0 * PI * PI * r.powi(3)).exact("2π²·r³"));
    b.fact(Fact::area("Surface area", 4.0 * PI * PI * r * r).exact("4π²·r²"));
    b.fact(Fact::len("Outer radius", 2.0 * r).exact("2r"));
    b.note("The tube touches the axis at a single point, marked: the hole has closed.");
    b
}

/// Volumes and areas of a spindle torus (R < r): outer apple and inner lemon.
pub fn spindle_measures(big: f64, r: f64) -> [f64; 4] {
    let c = (r * r - big * big).sqrt();
    let t1 = (big / r).acos();
    let t0 = PI - t1;
    let lemon_v = TAU * (r * r * c - c.powi(3) / 3.0 - big * r * r * t1);
    [2.0 * PI * PI * big * r * r + lemon_v, lemon_v, 4.0 * PI * r * (big * t0 + c), 4.0 * PI * r * (c - big * t1)]
}

fn spindle_torus(p: &P) -> Built {
    let r = p.f("r");
    let big = p.f("q") * r;
    let c = (r * r - big * big).sqrt();
    let t1 = (big / r).acos();
    let t0 = PI - t1;
    let mut m = TriMesh::new();
    // The apple with a quarter cut away so the lemon shows.
    let gap = FRAC_PI_2;
    psurf(&mut m, 96, 144, &|u, v| {
        let t = -t0 + 2.0 * t0 * u;
        let a = gap + (TAU - gap) * v;
        let rho = big + r * t.cos();
        DVec3::new(rho * a.cos(), rho * a.sin(), r * t.sin())
    });
    m.flip();
    let mut lemon = TriMesh::new();
    spin(&mut lemon, &|t| (r * t.cos() - big, r * t.sin()), -t1, t1, 64, SEGS);
    lemon.color_by(|_| 1.0);
    m.val = vec![0.0; m.pos.len()];
    m.append(&lemon);
    let mut b = sheet(m);
    for a in [gap, TAU] {
        let (s, co) = a.sin_cos();
        b.lines.push(ink(kit::sample(|t| { let rho = big + r * t.cos(); DVec3::new(rho * co, rho * s, r * t.sin()) }, -t0, t0, 96), false));
    }
    b.lines.push(faint(vec![DVec3::new(0.0, 0.0, -c), DVec3::new(0.0, 0.0, c)], false));
    let [va, vl, aa, al] = spindle_measures(big, r);
    b.fact(Fact::vol("Volume of the apple (whole body)", va).exact("2π²Rr² + 2π(r²c − c³/3 − R·r²·β)"));
    b.fact(Fact::vol("Volume of the lemon", vl).exact("2π(r²c − c³/3 − R·r²·β)"));
    b.fact(Fact::area("Area of the apple", aa).exact("4π·r·(R(π − β) + c)"));
    b.fact(Fact::area("Area of the lemon", al).exact("4π·r·(c − R·β)"));
    b.fact(Fact::len("Half-height of the spindle points c", c).exact("√(r² − R²)"));
    b.note("Here β = arccos(R/r). Pappus' 2π²Rr² and 4π²Rr are the apple minus the lemon.");
    b.note("A quarter of the apple is cut away to show the lemon inside.");
    b
}

/// Lateral area of Gabriel's horn from x = 1 to L: π[arsinh L² − √(1 + L⁴)/L² + √2 − arsinh 1].
pub fn horn_area(l: f64) -> f64 {
    PI * ((l * l).asinh() - (1.0 + l.powi(4)).sqrt() / (l * l) + 2f64.sqrt() - 1f64.asinh())
}

fn gabriels_horn(p: &P) -> Built {
    let l = p.f("len");
    let mut m = TriMesh::new();
    let n = (64.0 + 24.0 * l.ln()) as usize;
    spin(&mut m, &|t| { let x = l.powf(t); (1.0 / x, x) }, 0.0, 1.0, n, SEGS);
    disc(&mut m, 1.0, 1.0, false, SEGS);
    disc(&mut m, 1.0 / l, l, true, SEGS);
    // Lay the axis along x and centre it.
    let q = DQuat::from_mat3(&DMat3::from_cols(DVec3::Y, DVec3::Z, DVec3::X));
    let shift = DVec3::new(-0.5 * (1.0 + l), 0.0, 0.0);
    m.rigid(q, shift);
    let mut b = solid(m);
    for (x, r) in [(1.0, 1.0), (l, 1.0 / l)] {
        b.lines.push(ink(ring(DVec3::new(x, 0.0, 0.0) + shift, DVec3::Y, DVec3::Z, r, SEGS), true));
    }
    b.fact(Fact::vol("Volume", PI * (1.0 - 1.0 / l)).exact("π(1 − 1/L), tending to π"));
    b.fact(Fact::area("Lateral area", horn_area(l)).exact("π[arsinh L² − √(1 + L⁴)/L² + √2 − arsinh 1], growing without bound"));
    b.fact(Fact::area("Area of the two end discs", PI * (1.0 + 1.0 / (l * l))).exact("π(1 + 1/L²)"));
    b.fact(Fact::len("Length", l - 1.0).exact("L − 1"));
    b.note("As L grows the volume never passes π, but the area grows like 2π·ln L: paint enough to fill it could never coat it.");
    b
}

fn pseudosphere(p: &P) -> Built {
    let (r, tm) = (p.f("r"), p.f("t"));
    let (nu, nv) = (96usize, SEGS);
    let prof = |t: f64| (r / t.cosh(), r * (t - t.tanh()));
    let mut m = TriMesh::new();
    spin(&mut m, &|t| { let (a, z) = prof(t); (a, -z) }, tm, 0.0, nu, nv);
    spin(&mut m, &prof, 0.0, tm, nu, nv);
    // K from the exact profile, z′(ρ′z″ − ρ″z′)/(ρ(ρ′² + z′²)²): −1/R² at every vertex.
    let k_at = |t: f64| {
        let t = t.max(1e-3);
        let (s, th) = (1.0 / t.cosh(), t.tanh());
        let (rho, d1, d2) = (r * s, -r * s * th, r * s * (th * th - s * s));
        let (z1, z2) = (r * th * th, 2.0 * r * th * s * s);
        z1 * (d1 * z2 - d2 * z1) / (rho * (d1 * d1 + z1 * z1).powi(2))
    };
    let mut val = Vec::with_capacity(m.pos.len());
    for half in 0..2 {
        for _ in 0..=nv {
            for i in 0..=nu {
                let u = i as f64 / nu as f64;
                let t = if half == 0 { tm * (1.0 - u) } else { tm * u };
                val.push((0.5 * (1.0 - k_at(t) * r * r) - 0.5).clamp(0.0, 1.0) as f32);
            }
        }
    }
    m.val = val;
    let mut b = sheet(m);
    b.lines.push(ink(hcircle(r, 0.0, SEGS), true));
    let kmax = (0..=200).map(|i| (k_at(tm * (0.01 + 0.99 * i as f64 / 200.0)) * r * r + 1.0).abs()).fold(0.0, f64::max);
    b.fact(Fact::num("Gaussian curvature", -1.0 / (r * r)).exact("−1/R² everywhere"));
    b.fact(Fact::vol("Volume of the whole pseudosphere", TAU * r.powi(3) / 3.0).exact("2π·R³/3"));
    b.fact(Fact::area("Area of the whole pseudosphere", 4.0 * PI * r * r).exact("4π·R²"));
    b.fact(Fact::area("Area of the drawn part", 4.0 * PI * r * r * (1.0 - 1.0 / tm.cosh())).exact("4π·R²(1 − sech t)"));
    b.fact(Fact::vol("Volume of the drawn part", TAU * r.powi(3) * tm.tanh().powi(3) / 3.0).exact("2π·R³·tanh³t/3"));
    b.fact(Fact::num("Largest deviation of K·R² from −1 over the drawn part", kmax));
    b.note("Each horn has the area of a hemisphere of radius R and half its volume. Its tips run off to infinity along the axis.");
    b.note("Colour shows Gaussian curvature computed at each vertex from the exact profile: one colour, because it never changes.");
    b
}

// ----------------------------------------------------------- superquadrics

/// Signed power. Values below 1e-15 are the rounding residue of cos(π/2) and
/// the like, which a small power would blow up to ~1e-7: they count as 0.
fn spow(x: f64, e: f64) -> f64 {
    if x.abs() < 1e-15 { 0.0 } else { x.signum() * x.abs().powf(e) }
}

/// Volume of the superellipsoid: 2abc·e₁e₂·B(e₁/2 + 1, e₁)·B(e₂/2, e₂/2).
pub fn superellipsoid_volume(e1: f64, e2: f64, a: f64, b: f64, c: f64) -> f64 {
    let beta = |x: f64, y: f64| gamma(x) * gamma(y) / gamma(x + y);
    2.0 * a * b * c * e1 * e2 * beta(0.5 * e1 + 1.0, e1) * beta(0.5 * e2, 0.5 * e2)
}

/// Area by nested tanh–sinh quadrature over the octant of directions:
/// dA = r³·|∇F|/q·dΩ for the radial graph of F = (|x/a|^p + |y/b|^p)^(q/p) + |z/c|^q = 1.
pub fn superellipsoid_area(e1: f64, e2: f64, a: f64, b: f64, c: f64) -> f64 {
    let (p, q) = (2.0 / e2, 2.0 / e1);
    // sin and cos of an angle in [0, π/2], accurate next to either end.
    let sc = |x: f64, dl: f64, dr: f64| if x < 0.25 * PI { (dl.sin(), x.cos()) } else { (x.sin(), dr.sin()) };
    8.0 * de(|th, tl, tr| {
        let (st, ct) = sc(th, tl, tr);
        de(|ph, pl, pr| {
            let (sp_, cp) = sc(ph, pl, pr);
            let (x, y, z) = (st * cp / a, st * sp_ / b, ct / c);
            let s = x.powf(p) + y.powf(p);
            let f = s.powf(q / p) + z.powf(q);
            let sq = s.powf(q / p - 1.0);
            let gx = sq * x.powf(p - 1.0) / a;
            let gy = sq * y.powf(p - 1.0) / b;
            let gz = z.powf(q - 1.0) / c;
            let g = (gx * gx + gy * gy + gz * gz).sqrt();
            f.powf(-(q + 2.0) / q) * g * st
        }, 0.0, FRAC_PI_2)
    }, 0.0, FRAC_PI_2)
}

fn superellipsoid(p: &P) -> Built {
    let (e1, e2, a, bb, c) = (p.f("e1"), p.f("e2"), p.f("a"), p.f("b"), p.f("c"));
    let mut m = TriMesh::new();
    psurf(&mut m, 128, SEGS, &|u, v| {
        let (h, w) = (-FRAC_PI_2 + PI * u, -PI + TAU * v);
        let ch = spow(h.cos(), e1);
        DVec3::new(-a * ch * spow(w.cos(), e2), bb * ch * spow(w.sin(), e2), c * spow(h.sin(), e1))
    });
    let mut b = solid(m);
    b.fact(Fact::vol("Volume", superellipsoid_volume(e1, e2, a, bb, c)).exact("2abc·e₁e₂·B(e₁/2 + 1, e₁)·B(e₂/2, e₂/2)"));
    b.fact(Fact::area("Surface area", superellipsoid_area(e1, e2, a, bb, c)).exact("no closed form; by tanh–sinh quadrature of the exact surface"));
    b.fact(Fact::text("Convex", if e1 <= 2.0 && e2 <= 2.0 { "yes" } else { "no" }));
    b.note("B is Euler's beta function. e₁ = e₂ = 1 gives the ellipsoid.");
    b
}

/// Piet Hein's superegg |ρ/R|^t + |z/H|^t = 1: volume and area.
pub fn superegg_measures(r: f64, h: f64, t: f64) -> (f64, f64) {
    let vol = TAU * r * r * h * gamma(1.0 + 1.0 / t) * gamma(1.0 + 2.0 / t) / gamma(1.0 + 3.0 / t);
    let e = 2.0 / t;
    let area = 4.0 * PI * de(|s, dl, dr| {
        let (ss, cs) = if s < 0.25 * PI { (dl.sin(), s.cos()) } else { (s.sin(), dr.sin()) };
        let rho = r * cs.powf(e);
        let dr_ = r * e * cs.powf(e - 1.0) * ss;
        let dz = h * e * ss.powf(e - 1.0) * cs;
        rho * (dr_ * dr_ + dz * dz).sqrt()
    }, 0.0, FRAC_PI_2);
    (vol, area)
}

fn superegg(p: &P) -> Built {
    let (r, h, t) = (p.f("r"), p.f("h"), p.f("t"));
    let e = 2.0 / t;
    let mut m = TriMesh::new();
    spin(&mut m, &|s| (r * s.cos().powf(e), h * spow(s.sin(), e)), -FRAC_PI_2, FRAC_PI_2, 160, SEGS);
    let mut b = solid(m);
    b.lines.push(faint(hcircle(r, 0.0, SEGS), true));
    let (vol, area) = superegg_measures(r, h, t);
    b.fact(Fact::vol("Volume", vol).exact("2π·R²·H·Γ(1 + 1/t)Γ(1 + 2/t)/Γ(1 + 3/t)"));
    b.fact(Fact::area("Surface area", area).exact("4π∫ρ ds, by tanh–sinh quadrature"));
    b.fact(Fact::text("Stands on its end", if t > 2.0 { "yes: the curvature at each pole is 0" } else { "no" }));
    b
}

// ---------------------------------------------------------- patch solids

/// Mesh a list of patches, each turned to face away from `inside`.
fn patches_mesh(ps: &[(Pf, usize, usize)], inside: DVec3) -> TriMesh {
    let mut m = TriMesh::new();
    for (f, nu, nv) in ps {
        let mut one = TriMesh::new();
        psurf(&mut one, *nu, *nv, f.as_ref());
        face_out(&mut one, inside);
        m.append(&one);
    }
    m
}

/// The oloid for circles of radius 1, centred on its centre of symmetry: four
/// developable strips of segments joining k₁ = (cos α, sin α, 0) − c and
/// k₂ = (1 + cos β, 0, sin β) − c with cos β = cos α/(1 − cos α), c = (½, 0, 0).
pub fn oloid_patches(r: f64) -> Vec<(Pf, usize, usize)> {
    let mut out: Vec<(Pf, usize, usize)> = Vec::new();
    for sy in [1.0, -1.0] {
        for sz in [1.0, -1.0] {
            out.push((Box::new(move |t: f64, s: f64| {
                // α = π/3 + (2π/3)·t² spreads the points evenly on both circles.
                let al = PI / 3.0 + 2.0 * PI / 3.0 * t * t;
                let ca = al.cos();
                let be = (ca / (1.0 - ca)).clamp(-1.0, 1.0).acos();
                let p = DVec3::new(ca - 0.5, sy * al.sin(), 0.0);
                let q = DVec3::new(0.5 + be.cos(), 0.0, sz * be.sin());
                (p + (q - p) * s) * r
            }), 96, 48));
        }
    }
    out
}

/// Volume of the oloid with circles of radius 1: (2/3)(−1 + 2√3·E(π/4 | 4/3) + 2√3·F(π/4 | 4/3)).
pub fn oloid_volume() -> f64 {
    let (f, e) = ell_fe(0.25 * PI, 4.0 / 3.0);
    2.0 / 3.0 * (-1.0 + 2.0 * 3f64.sqrt() * (e + f))
}

fn oloid(p: &P) -> Built {
    let r = p.f("r");
    let mut b = solid(patches_mesh(&oloid_patches(r), DVec3::ZERO));
    let k1 = |a: f64| DVec3::new(a.cos() - 0.5, a.sin(), 0.0) * r;
    let k2 = |a: f64| DVec3::new(0.5 + a.cos(), 0.0, a.sin()) * r;
    b.lines.push(ink(kit::sample(k1, PI / 3.0, 5.0 * PI / 3.0, 128), false));
    b.lines.push(ink(kit::sample(k2, -2.0 * PI / 3.0, 2.0 * PI / 3.0, 128), false));
    b.lines.push(faint(kit::sample(k1, -PI / 3.0, PI / 3.0, 48), false));
    b.lines.push(faint(kit::sample(k2, 2.0 * PI / 3.0, 4.0 * PI / 3.0, 48), false));
    b.fact(Fact::area("Surface area", 4.0 * PI * r * r).exact("4π·r², the area of a sphere of radius r"));
    b.fact(Fact::vol("Volume", oloid_volume() * r.powi(3)).exact("⅔(−1 + 2√3·E(π/4 | 4/3) + 2√3·F(π/4 | 4/3))·r³"));
    b.fact(Fact::len("Each edge arc (240°)", 4.0 * PI * r / 3.0).exact("4π·r/3"));
    b.fact(Fact::len("Length", 3.0 * r).exact("3r"));
    b.note("E and F are incomplete elliptic integrals of the second and first kind, here in Carlson's form.");
    b.note("Faint arcs: the thirds of each circle that lie inside the hull.");
    b
}

/// The sphericon of radius r: a 90° double cone about x, its y ≥ 0 half turned
/// a quarter turn about y. Four cone patches.
pub fn sphericon_patches(r: f64) -> Vec<(Pf, usize, usize)> {
    let mut out: Vec<(Pf, usize, usize)> = Vec::new();
    for upper in [true, false] {
        for side in [1.0, -1.0] {
            out.push((Box::new(move |u: f64, v: f64| {
                let x = side * r * u;
                let rho = r - x.abs();
                let ph = if upper { PI * v } else { PI + PI * v };
                let q = DVec3::new(x, rho * ph.sin(), rho * ph.cos());
                if upper { DVec3::new(q.z, q.y, -q.x) } else { q }
            }), 48, 96));
        }
    }
    out
}

fn sphericon(p: &P) -> Built {
    let r = p.f("r");
    let mut b = solid(patches_mesh(&sphericon_patches(r), DVec3::ZERO));
    let sq = vec![DVec3::new(r, 0.0, 0.0), DVec3::new(0.0, 0.0, r), DVec3::new(-r, 0.0, 0.0), DVec3::new(0.0, 0.0, -r)];
    b.lines.push(accent(sq, true));
    b.lines.push(ink(kit::sample(|a| DVec3::new(0.0, r * a.sin(), r * a.cos()), PI, TAU, 96), false));
    b.lines.push(ink(kit::sample(|a| DVec3::new(r * a.cos(), r * a.sin(), 0.0), 0.0, PI, 96), false));
    b.fact(Fact::vol("Volume", TAU * r.powi(3) / 3.0).exact("2π·r³/3"));
    b.fact(Fact::area("Surface area", 2.0 * 2f64.sqrt() * PI * r * r).exact("2√2·π·r²"));
    b.fact(Fact::text("Seam", "a square of side √2·r, where the two halves meet"));
    b.note("The seam (amber) is the cut square; the two half-rims now lie in perpendicular planes.");
    b
}

/// Cylinder patches of the Steinmetz solid, split where the edge curve has a kink.
pub fn steinmetz_patches(r: f64, three: bool) -> Vec<(Pf, usize, usize)> {
    let mut out: Vec<(Pf, usize, usize)> = Vec::new();
    // axis k: the cylinder's own coordinates (a, b) go round it; the third runs along it.
    let place = |k: usize, a: f64, b: f64, w: f64| match k {
        0 => DVec3::new(w, a, b),
        1 => DVec3::new(a, w, b),
        _ => DVec3::new(a, b, w),
    };
    if three {
        for k in 0..3 {
            for j in 0..8 {
                out.push((Box::new(move |u: f64, v: f64| {
                    let t = (j as f64 + u) * 0.25 * PI;
                    let (s, c) = t.sin_cos();
                    place(k, r * c, r * s, (2.0 * v - 1.0) * r * c.abs().min(s.abs()))
                }), 24, 24));
            }
        }
    } else {
        for k in 0..2 {
            for j in 0..2 {
                out.push((Box::new(move |u: f64, v: f64| {
                    let t = -FRAC_PI_2 + (j as f64 + u) * PI;
                    let (s, c) = t.sin_cos();
                    place(k, r * c, r * s, (2.0 * v - 1.0) * r * c.abs())
                }), 96, 32));
            }
        }
    }
    out
}

fn steinmetz(p: &P) -> Built {
    let r = p.f("r");
    let three = p.u("n") == 1;
    let ps = steinmetz_patches(r, three);
    let mut b = solid(patches_mesh(&ps, DVec3::ZERO));
    for (f, _, _) in &ps {
        for v in [0.0, 1.0] {
            b.lines.push(ink(kit::sample(|u| f(u, v), 0.0, 1.0, 48), false));
        }
    }
    let k = 2.0 - 2f64.sqrt();
    if three {
        b.fact(Fact::vol("Volume", 8.0 * k * r.powi(3)).exact("8(2 − √2)·r³"));
        b.fact(Fact::area("Surface area", 24.0 * k * r * r).exact("24(2 − √2)·r²"));
        b.fact(Fact::count("Curved faces", 12));
        b.fact(Fact::count("Vertices", 14));
    } else {
        b.fact(Fact::vol("Volume", 16.0 * r.powi(3) / 3.0).exact("16r³/3"));
        b.fact(Fact::area("Surface area", 16.0 * r * r).exact("16r²"));
        b.fact(Fact::text("Edges", "two ellipses, in the planes x = y and x = −y"));
        b.note("Each horizontal cross-section is a square: the solid is to its inscribed sphere as a cube is to its, so V = 16r³/3.");
    }
    b
}

// ------------------------------------------------- bodies of constant width

fn slerp(a: DVec3, b: DVec3, t: f64) -> DVec3 {
    let w = a.dot(b).clamp(-1.0, 1.0).acos();
    if w < 1e-12 {
        return a;
    }
    (a * ((1.0 - t) * w).sin() + b * (t * w).sin()) / w.sin()
}

/// The regular tetrahedron of edge a and the arcs of its Reuleaux body.
#[derive(Clone, Copy)]
pub struct Rt {
    pub v: [DVec3; 4],
    pub a: f64,
}

impl Rt {
    pub fn new(a: f64) -> Rt {
        let k = a / (2.0 * 2f64.sqrt());
        let v = [DVec3::new(1.0, 1.0, 1.0), DVec3::new(1.0, -1.0, -1.0), DVec3::new(-1.0, 1.0, -1.0), DVec3::new(-1.0, -1.0, 1.0)].map(|p| p * k);
        Rt { v, a }
    }

    fn others(i: usize, j: usize) -> (usize, usize) {
        let mut o = (0..4).filter(|&k| k != i && k != j);
        (o.next().unwrap(), o.next().unwrap())
    }

    /// The curved edge from vertex i (s = 0) to vertex j (s = 1): an arc of the
    /// circle where the spheres about the other two vertices meet.
    pub fn edge(&self, i: usize, j: usize, s: f64) -> DVec3 {
        let (k, l) = Rt::others(i, j);
        let m = 0.5 * (self.v[k] + self.v[l]);
        let mut n = (self.v[l] - self.v[k]).normalize();
        let u0 = self.v[i] - m;
        if n.cross(u0).dot(self.v[j] - m) < 0.0 {
            n = -n;
        }
        let g = (1.0f64 / 3.0).acos();
        m + u0 * (s * g).cos() + n.cross(u0) * (s * g).sin()
    }

    /// The great-circle arc from vertex i to vertex j on the sphere about vertex k.
    pub fn great(&self, k: usize, i: usize, j: usize, s: f64) -> DVec3 {
        let c = self.v[k];
        c + slerp((self.v[i] - c) / self.a, (self.v[j] - c) / self.a, s) * self.a
    }

    /// Patches of the Reuleaux tetrahedron with the listed edges rounded off
    /// (none: Reuleaux; three: a Meissner body).
    pub fn patches(&self, round: &[(usize, usize)]) -> Vec<(Pf, usize, usize)> {
        let rounded = |i: usize, j: usize| round.iter().any(|&(p, q)| (p, q) == (i, j) || (p, q) == (j, i));
        let mut out: Vec<(Pf, usize, usize)> = Vec::new();
        let me = *self;
        for k in 0..4 {
            let f: Vec<usize> = (0..4).filter(|&q| q != k).collect();
            let c = -self.v[k].normalize();
            for e in 0..3 {
                let (i, j) = (f[e], f[(e + 1) % 3]);
                let sm = rounded(i, j);
                out.push((Box::new(move |t: f64, s: f64| {
                    let bnd = if sm { me.great(k, i, j, s) } else { me.edge(i, j, s) };
                    let ub = (bnd - me.v[k]) / me.a;
                    me.v[k] + slerp(c, ub, t) * me.a
                }), 28, 48));
            }
        }
        for &(i, j) in round {
            let (k, l) = Rt::others(i, j);
            // Arcs of radius a about the points x of the opposite edge sweep a surface of revolution about ij.
            out.push((Box::new(move |p: f64, s: f64| {
                let x = if p <= 0.0 { me.v[k] } else if p >= 1.0 { me.v[l] } else { me.edge(k, l, p) };
                x + slerp((me.v[i] - x) / me.a, (me.v[j] - x) / me.a, s) * me.a
            }), 32, 48));
        }
        out
    }

    /// The sharp edges that remain.
    pub fn sharp(&self, round: &[(usize, usize)]) -> Vec<(usize, usize)> {
        let mut e = Vec::new();
        for i in 0..4 {
            for j in i + 1..4 {
                if !round.iter().any(|&(p, q)| (p, q) == (i, j) || (p, q) == (j, i)) {
                    e.push((i, j));
                }
            }
        }
        e
    }
}

/// Volume and area of the Reuleaux tetrahedron of edge a.
pub fn reuleaux_measures(a: f64) -> (f64, f64) {
    let v = a.powi(3) * (3.0 * 2f64.sqrt() - 49.0 * PI + 162.0 * 2f64.sqrt().atan()) / 12.0;
    let s = a * a * (8.0 * PI - 18.0 * (1.0f64 / 3.0).acos());
    (v, s)
}

/// Volume and area of either Meissner body of width a.
pub fn meissner_measures(a: f64) -> (f64, f64) {
    let g = (1.0f64 / 3.0).acos();
    ((2.0 / 3.0 - 3f64.sqrt() / 4.0 * g) * PI * a.powi(3), (2.0 - 3f64.sqrt() / 2.0 * g) * PI * a * a)
}

pub const MEISSNER_ROUND: [[(usize, usize); 3]; 2] = [[(3, 0), (3, 1), (3, 2)], [(0, 1), (1, 2), (2, 0)]];

fn reuleaux_tetrahedron(p: &P) -> Built {
    let a = p.f("a");
    let rt = Rt::new(a);
    let mut b = solid(patches_mesh(&rt.patches(&[]), DVec3::ZERO));
    for (i, j) in rt.sharp(&[]) {
        b.lines.push(ink(kit::sample(|s| rt.edge(i, j, s), 0.0, 1.0, 64), false));
    }
    for i in 0..4 {
        for j in i + 1..4 {
            b.lines.push(faint(vec![rt.v[i], rt.v[j]], false));
        }
    }
    let (v, s) = reuleaux_measures(a);
    let w = (rt.edge(0, 1, 0.5) - rt.edge(2, 3, 0.5)).length();
    b.fact(Fact::vol("Volume", v).exact("a³·(3√2 − 49π + 162·arctan √2)/12"));
    b.fact(Fact::area("Surface area", s).exact("a²·(8π − 18·arccos(1/3))"));
    b.fact(Fact::len("Width between opposite vertex and face", a).exact("a"));
    b.fact(Fact::len("Width between midpoints of opposite edges", w).exact("(√3 − 1/√2)·a"));
    b.note("Each face is a piece of a sphere of radius a about the opposite corner. Faint: the tetrahedron inside.");
    b
}

fn meissner(p: &P) -> Built {
    let a = p.f("a");
    let round = MEISSNER_ROUND[p.u("ver").min(1)];
    let rt = Rt::new(a);
    let mut b = solid(patches_mesh(&rt.patches(&round), DVec3::ZERO));
    for (i, j) in rt.sharp(&round) {
        b.lines.push(ink(kit::sample(|s| rt.edge(i, j, s), 0.0, 1.0, 64), false));
    }
    for &(i, j) in &round {
        let (k, l) = Rt::others(i, j);
        for c in [k, l] {
            b.lines.push(faint(kit::sample(|s| rt.great(c, i, j, s), 0.0, 1.0, 48), false));
        }
    }
    let (v, s) = meissner_measures(a);
    b.fact(Fact::vol("Volume", v).exact("(2/3 − √3/4·arccos(1/3))·π·a³"));
    b.fact(Fact::area("Surface area", s).exact("(2 − √3/2·arccos(1/3))·π·a²"));
    b.fact(Fact::len("Width in every direction", a).exact("a"));
    b.fact(Fact::count("Sharp edges", 3));
    b.note("Both versions have the same volume and area. The three sharp edges (ink) are each opposite a rounded one.");
    b.note("Faint lines bound the rounded patches, which are pieces of spindle tori about the rounded edges.");
    b
}

// ------------------------------------------------------------------ jets

/// A value with its exact first and second derivatives in two variables
/// (forward-mode differentiation): `h` is [∂xx, ∂xy, ∂yy].
#[derive(Clone, Copy, Debug)]
pub struct J {
    pub v: f64,
    pub d: [f64; 2],
    pub h: [f64; 3],
}

impl J {
    pub fn c(v: f64) -> J {
        J { v, d: [0.0; 2], h: [0.0; 3] }
    }
    pub fn var(v: f64, k: usize) -> J {
        let mut j = J::c(v);
        j.d[k] = 1.0;
        j
    }
    fn chain(self, f0: f64, f1: f64, f2: f64) -> J {
        let [a, b] = self.d;
        J { v: f0, d: [f1 * a, f1 * b], h: [f2 * a * a + f1 * self.h[0], f2 * a * b + f1 * self.h[1], f2 * b * b + f1 * self.h[2]] }
    }
    pub fn sin(self) -> J {
        let (s, c) = self.v.sin_cos();
        self.chain(s, c, -s)
    }
    pub fn cos(self) -> J {
        let (s, c) = self.v.sin_cos();
        self.chain(c, -s, -c)
    }
    pub fn sqrt(self) -> J {
        let r = self.v.sqrt();
        self.chain(r, 0.5 / r, -0.25 / (r * self.v))
    }
    pub fn recip(self) -> J {
        let r = 1.0 / self.v;
        self.chain(r, -r * r, 2.0 * r * r * r)
    }
}

impl std::ops::Add for J {
    type Output = J;
    fn add(self, o: J) -> J {
        J { v: self.v + o.v, d: [self.d[0] + o.d[0], self.d[1] + o.d[1]], h: [self.h[0] + o.h[0], self.h[1] + o.h[1], self.h[2] + o.h[2]] }
    }
}
impl std::ops::Sub for J {
    type Output = J;
    fn sub(self, o: J) -> J {
        self + o * -1.0
    }
}
impl std::ops::Mul<f64> for J {
    type Output = J;
    fn mul(self, k: f64) -> J {
        J { v: self.v * k, d: [self.d[0] * k, self.d[1] * k], h: [self.h[0] * k, self.h[1] * k, self.h[2] * k] }
    }
}
impl std::ops::Mul for J {
    type Output = J;
    fn mul(self, o: J) -> J {
        let (a, b) = (self, o);
        J {
            v: a.v * b.v,
            d: [a.d[0] * b.v + a.v * b.d[0], a.d[1] * b.v + a.v * b.d[1]],
            h: [
                a.h[0] * b.v + 2.0 * a.d[0] * b.d[0] + a.v * b.h[0],
                a.h[1] * b.v + a.d[0] * b.d[1] + a.d[1] * b.d[0] + a.v * b.h[1],
                a.h[2] * b.v + 2.0 * a.d[1] * b.d[1] + a.v * b.h[2],
            ],
        }
    }
}

type V3 = [J; 3];

fn jdot(a: &V3, b: &V3) -> J {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn jconst(p: DVec3) -> V3 {
    [J::c(p.x), J::c(p.y), J::c(p.z)]
}

/// Unit vector along s + a·e1 + b·e2 (a gnomonic chart about s).
fn gnomonic(s: DVec3, e1: DVec3, e2: DVec3, a: f64, b: f64) -> V3 {
    let (ja, jb) = (J::var(a, 0), J::var(b, 1));
    let w = [ja * e1.x + jb * e2.x + J::c(s.x), ja * e1.y + jb * e2.y + J::c(s.y), ja * e1.z + jb * e2.z + J::c(s.z)];
    let k = jdot(&w, &w).sqrt().recip();
    [w[0] * k, w[1] * k, w[2] * k]
}

/// Unit vector at polar angle a from the axis `ax` (0 = z, 1 = x) and azimuth b.
fn polar(ax: usize, a: f64, b: f64) -> V3 {
    let (ja, jb) = (J::var(a, 0), J::var(b, 1));
    let (sa, ca, sb, cb) = (ja.sin(), ja.cos(), jb.sin(), jb.cos());
    if ax == 0 { [sa * cb, sa * sb, ca] } else { [ca, sa * cb, sa * sb] }
}

/// Derivatives of a scalar jet as (gradient, Hessian) in chart coordinates.
fn gh(j: &J) -> (glam::DVec2, glam::DMat2) {
    (glam::DVec2::new(j.d[0], j.d[1]), glam::DMat2::from_cols_array(&[j.h[0], j.h[1], j.h[1], j.h[2]]))
}

// ------------------------------------------------------------------ gömböc

/// The twist angle 2π·F(z), F(z) = (2 − 3z + z³)/4: 0 at the north pole, 2π at the south.
fn twist(z: f64) -> f64 {
    TAU * (2.0 - 3.0 * z + z * z * z) / 4.0
}

fn twist_j(z: J) -> J {
    (J::c(2.0) - z * 3.0 + z * z * z) * (TAU / 4.0)
}

/// f(u) = x·cos 2πF(z) + y·sin 2πF(z): the height x seen through the twist.
pub fn gomboc_f(u: DVec3) -> f64 {
    let w = twist(u.z);
    u.x * w.cos() + u.y * w.sin()
}

fn gomboc_fj(u: &V3) -> J {
    let w = twist_j(u[2]);
    u[0] * w.cos() + u[1] * w.sin()
}

/// Undo the twist: u = T⁻¹(w), with T(u) = R_z(−2πF(z))·u, so that f(u) = w_x exactly.
fn untwist(w: &V3) -> V3 {
    let ang = twist_j(w[2]);
    let (s, c) = (ang.sin(), ang.cos());
    [w[0] * c - w[1] * s, w[0] * s + w[1] * c, w[2]]
}

/// The surface point r(u)·u for the unit body (r = 1 + εf).
fn gomboc_xj(eps: f64, u: &V3) -> V3 {
    let r = gomboc_fj(u) * eps + J::c(1.0);
    [u[0] * r, u[1] * r, u[2] * r]
}

/// Volume, centre of mass and area of the unit body r = 1 + εf, by spectral
/// quadrature: Gauss–Legendre in cos θ times the trapezoid rule in φ.
pub fn gomboc_moments(eps: f64, n: usize, m: usize) -> (f64, DVec3, f64) {
    let gl = gauss_legendre(n);
    let (mut v3, mut m4, mut area) = (0.0, DVec3::ZERO, 0.0);
    for &(z, wz) in &gl {
        let s = (1.0 - z * z).sqrt();
        let w = twist(z);
        // |∇f|² = f_θ² + (f_φ/sin θ)², with f_θ = cos θ cos ψ + (3π/2)·sin⁴θ·sin ψ, f_φ/sin θ = −sin ψ.
        for k in 0..m {
            let ph = TAU * k as f64 / m as f64;
            let psi = ph - w;
            let (sp, cp) = psi.sin_cos();
            let u = DVec3::new(s * ph.cos(), s * ph.sin(), z);
            let r = 1.0 + eps * s * cp;
            let ft = z * cp + 1.5 * PI * s.powi(4) * sp;
            let g2 = eps * eps * (ft * ft + sp * sp);
            let wgt = wz * TAU / m as f64;
            v3 += wgt * r.powi(3);
            m4 += u * (wgt * r.powi(4));
            area += wgt * r * (r * r + g2).sqrt();
        }
    }
    (v3 / 3.0, m4 * (0.75 / v3), area)
}

/// D = |X − G|² and the surface point, in a chart given by its unit-vector jets.
fn gomboc_dj(eps: f64, g: DVec3, u: &V3) -> J {
    let x = gomboc_xj(eps, u);
    let gj = jconst(g);
    let d = [x[0] - gj[0], x[1] - gj[1], x[2] - gj[2]];
    jdot(&d, &d)
}

/// Basis of the tangent plane at s.
fn tangent_basis(s: DVec3) -> (DVec3, DVec3) {
    kit::plane_basis(s)
}

/// Newton's method for a critical point of D in the untwisted gnomonic chart
/// about the direction `s` of w-space. Returns the point u, chart Hessian, iterations.
fn gomboc_newton(eps: f64, g: DVec3, s: DVec3) -> Option<(DVec3, glam::DMat2)> {
    let (e1, e2) = tangent_basis(s);
    let (mut a, mut b) = (0.0, 0.0);
    for _ in 0..60 {
        let u = untwist(&gnomonic(s, e1, e2, a, b));
        let (gr, h) = gh(&gomboc_dj(eps, g, &u));
        if h.determinant().abs() < 1e-300 {
            return None;
        }
        let step = -(h.inverse() * gr);
        let k = (0.25 / step.length().max(1e-300)).min(1.0);
        a += step.x * k;
        b += step.y * k;
        if step.length() < 1e-15 {
            let u = untwist(&gnomonic(s, e1, e2, a, b));
            let (_, h) = gh(&gomboc_dj(eps, g, &u));
            return Some((DVec3::new(u[0].v, u[1].v, u[2].v), h));
        }
    }
    None
}

/// The point of the unit body with outward normal d (its support point), by
/// Newton on r(u)·u·d in a gnomonic chart about d.
pub fn gomboc_support(eps: f64, d: DVec3) -> DVec3 {
    let (e1, e2) = tangent_basis(d);
    let (mut a, mut b) = (0.0, 0.0);
    let dj = jconst(d);
    for _ in 0..50 {
        let u = gnomonic(d, e1, e2, a, b);
        let (gr, h) = gh(&jdot(&gomboc_xj(eps, &u), &dj));
        let step = -(h.inverse() * gr);
        a += step.x;
        b += step.y;
        if step.length() < 1e-15 {
            break;
        }
    }
    let u = (d + e1 * a + e2 * b).normalize();
    u * (1.0 + eps * gomboc_f(u))
}

/// What the equilibrium and convexity checks found for one ε.
#[derive(Clone, Debug)]
pub struct GombocCheck {
    pub g: DVec3,
    pub maxima: usize,
    pub minima: usize,
    pub saddles: usize,
    /// Regions where neither the gradient bound nor a definite Hessian rules out another equilibrium.
    pub uncertified: usize,
    /// Cells of the gradient certificate.
    pub cells: usize,
    /// Smallest |∇D| / (‖Hess D‖·radius + ½T·radius²) over certified cells: > 1 everywhere.
    pub margin: f64,
    pub min_k: f64,
    pub stable: DVec3,
    pub unstable: DVec3,
}

const CAP: f64 = 0.42; // angular radius of the two caps about ±x in the untwisted sphere
const RIM: f64 = 0.35; // the polar cells start here, inside the caps

/// Find and classify every equilibrium of the unit body r = 1 + εf: the critical
/// points of D(u) = |r(u)·u − G|² on the sphere. Works on the untwisted sphere
/// w = T(u), where f is the height w_x. Two caps about ±x: the Hessian of D is
/// definite at every sample, so each holds at most one critical point, found by
/// Newton. Everywhere else: cells on which |∇D| at the centre beats the largest
/// change the Hessian and third derivatives allow, so ∇D has no zero there.
pub fn gomboc_verify(eps: f64) -> GombocCheck {
    let (_, g, _) = gomboc_moments(eps, 96, 64);
    let mut out = GombocCheck { g, maxima: 0, minima: 0, saddles: 0, uncertified: 0, cells: 0, margin: f64::INFINITY, min_k: f64::INFINITY, stable: DVec3::ZERO, unstable: DVec3::ZERO };
    for s in [DVec3::X, -DVec3::X] {
        let (e1, e2) = tangent_basis(s);
        let mut sign = 0.0;
        let mut ok = true;
        for ri in 0..=48 {
            let rr = (CAP * ri as f64 / 48.0).tan();
            for ai in 0..96 {
                let a = TAU * ai as f64 / 96.0;
                let u = untwist(&gnomonic(s, e1, e2, rr * a.cos(), rr * a.sin()));
                let (_, h) = gh(&gomboc_dj(eps, g, &u));
                let tr = h.x_axis.x + h.y_axis.y;
                if ri == 0 && ai == 0 {
                    sign = tr.signum();
                }
                if h.determinant() <= 0.05 * (h.x_axis.length_squared() + h.y_axis.length_squared()) * 0.5 || tr.signum() != sign {
                    ok = false;
                }
                if ri == 0 {
                    break;
                }
            }
        }
        match gomboc_newton(eps, g, s) {
            Some((u, h)) if ok => {
                // The point must lie inside its cap, measured on the untwisted sphere w = T(u).
                let ang = twist(u.z);
                let wv = DVec3::new(u.x * ang.cos() + u.y * ang.sin(), -u.x * ang.sin() + u.y * ang.cos(), u.z);
                if wv.dot(s) < CAP.cos() {
                    out.uncertified += 1;
                }
                let tr = h.x_axis.x + h.y_axis.y;
                if h.determinant() < 0.0 {
                    out.saddles += 1;
                } else if tr < 0.0 {
                    out.maxima += 1;
                    out.unstable = u;
                } else {
                    out.minima += 1;
                    out.stable = u;
                }
            }
            _ => out.uncertified += 1,
        }
    }
    // Third-derivative bound for the polar cells, from differences of the Hessian, doubled.
    let hess = |a: f64, b: f64| gh(&gomboc_dj(eps, g, &untwist(&polar(1, a, b)))).1;
    let fro = |m: glam::DMat2| (m.x_axis.length_squared() + m.y_axis.length_squared()).sqrt();
    let mut t3: f64 = 0.0;
    let dl = 1e-4;
    for i in 0..=60 {
        let a = RIM + (PI - 2.0 * RIM) * i as f64 / 60.0;
        for j in 0..120 {
            let b = TAU * j as f64 / 120.0;
            let h0 = hess(a, b);
            t3 = t3.max(fro(hess(a + dl, b) - h0) / dl).max(fro(hess(a, b + dl) - h0) / dl);
        }
    }
    t3 *= 2.0;
    fn cell(eps: f64, g: DVec3, t3: f64, a: f64, b: f64, ha: f64, hb: f64, depth: u32, out: &mut GombocCheck) {
        let (gr, h) = gh(&gomboc_dj(eps, g, &untwist(&polar(1, a, b))));
        let rad = (ha * ha + hb * hb).sqrt();
        let fro = (h.x_axis.length_squared() + h.y_axis.length_squared()).sqrt();
        let bound = fro * rad + 0.5 * t3 * rad * rad;
        if gr.length() > bound {
            out.cells += 1;
            out.margin = out.margin.min(gr.length() / bound);
        } else if depth == 0 {
            out.uncertified += 1;
        } else {
            for (da, db) in [(-0.5, -0.5), (0.5, -0.5), (-0.5, 0.5), (0.5, 0.5)] {
                cell(eps, g, t3, a + da * ha, b + db * hb, 0.5 * ha, 0.5 * hb, depth - 1, out);
            }
        }
    }
    let (na, nb) = (24, 48);
    let (ha, hb) = (0.5 * (PI - 2.0 * RIM) / na as f64, 0.5 * TAU / nb as f64);
    for i in 0..na {
        for j in 0..nb {
            cell(eps, g, t3, RIM + (2 * i + 1) as f64 * ha, (2 * j + 1) as f64 * hb, ha, hb, 10, &mut out);
        }
    }
    out.min_k = gomboc_min_curvature(eps, 240);
    out
}

/// Gaussian curvature of the unit body at the chart point, from the exact first
/// and second fundamental forms.
fn gauss_k(eps: f64, u: &V3) -> f64 {
    let x = gomboc_xj(eps, u);
    let col = |f: &dyn Fn(&J) -> f64| DVec3::new(f(&x[0]), f(&x[1]), f(&x[2]));
    let (xa, xb) = (col(&|j| j.d[0]), col(&|j| j.d[1]));
    let (xaa, xab, xbb) = (col(&|j| j.h[0]), col(&|j| j.h[1]), col(&|j| j.h[2]));
    let n = xa.cross(xb).normalize();
    let (e, f, gg) = (xa.dot(xa), xa.dot(xb), xb.dot(xb));
    let (l, m, nn) = (xaa.dot(n), xab.dot(n), xbb.dot(n));
    (l * nn - m * m) / (e * gg - f * f)
}

/// Least Gaussian curvature over a dense grid covering the whole sphere
/// (polar chart about z away from the poles, polar charts about x over them).
pub fn gomboc_min_curvature(eps: f64, n: usize) -> f64 {
    let mut k = f64::INFINITY;
    for i in 0..=n {
        let t = 0.3 + (PI - 0.6) * i as f64 / n as f64;
        for j in 0..2 * n {
            k = k.min(gauss_k(eps, &polar(0, t, TAU * j as f64 / (2 * n) as f64)));
        }
    }
    for c in [FRAC_PI_2, -FRAC_PI_2] {
        for i in 0..=n / 4 {
            for j in 0..=n / 4 {
                let a = FRAC_PI_2 - 0.35 + 0.7 * i as f64 / (n / 4) as f64;
                let b = c - 0.35 + 0.7 * j as f64 / (n / 4) as f64;
                k = k.min(gauss_k(eps, &polar(1, a, b)));
            }
        }
    }
    k
}

/// Quasi-static rolling of the unit body on the table z = 0 from the downward
/// body direction d0: the down direction follows the gradient flow of the support
/// function about G (so G only ever sinks), the body pivoting about its contact
/// point. Returns the frames and the final down direction.
pub fn gomboc_roll(eps: f64, g: DVec3, d0: DVec3) -> (Vec<Frame>, DVec3) {
    let mut d = d0.normalize();
    let mut p = gomboc_support(eps, d);
    let mut q = DQuat::from_rotation_arc(d, -DVec3::Z);
    let mut t = DVec3::new(0.0, 0.0, -(q * p).z);
    let mut frames = vec![Frame { pos: t, rot: q }];
    // The Hessian of the support function is the radius of curvature minus the
    // support value, large where the body is nearly flat: so the step adapts, and
    // a step is taken only when G sinks (Armijo's rule).
    let height = |d: DVec3, p: DVec3| p.dot(d) - g.dot(d);
    let mut eta = 1.0 / (40.0 * eps);
    let mut turned = 0.0;
    for step in 0..60_000 {
        let gv = (p - g) - d * (p - g).dot(d);
        if gv.length() < 1e-11 * eps {
            break;
        }
        let h0 = height(d, p);
        // In the last stretch, where descent crawls along the weak direction of
        // the Hessian, take Newton steps instead, still only when G sinks.
        if gv.length() < 0.05 * eps {
            let (e1, e2) = tangent_basis(d);
            let hh = 1e-6;
            let gr = |a: f64, b: f64| {
                let dd = (d + e1 * a + e2 * b).normalize();
                let pp = gomboc_support(eps, dd);
                let v = (pp - g) - dd * (pp - g).dot(dd);
                glam::DVec2::new(v.dot(e1), v.dot(e2))
            };
            let ca = (gr(hh, 0.0) - gr(-hh, 0.0)) / (2.0 * hh);
            let cb = (gr(0.0, hh) - gr(0.0, -hh)) / (2.0 * hh);
            let off = 0.5 * (ca.y + cb.x);
            let hm = glam::DMat2::from_cols(glam::DVec2::new(ca.x, off), glam::DVec2::new(off, cb.y));
            if hm.determinant() > 0.0 && ca.x > 0.0 {
                let st = -(hm.inverse() * glam::DVec2::new(gv.dot(e1), gv.dot(e2)));
                if st.length() < 2e-3 {
                    let dn = (d + e1 * st.x + e2 * st.y).normalize();
                    let pn = gomboc_support(eps, dn);
                    if height(dn, pn) <= h0 {
                        let c = q * p + t;
                        let rel = DQuat::from_rotation_arc(q * dn, -DVec3::Z);
                        let qn = (rel * q).normalize();
                        let mut tn = rel * (t - c) + c;
                        tn.z -= (qn * pn + tn).z;
                        d = dn;
                        p = pn;
                        q = qn;
                        t = tn;
                        continue;
                    }
                }
            }
        }
        let (dn, pn) = loop {
            let mut s = -gv * eta;
            if s.length() > 0.01 {
                s *= 0.01 / s.length();
            }
            let dn = (d + s).normalize();
            let pn = gomboc_support(eps, dn);
            if height(dn, pn) <= h0 - 1e-4 * s.dot(gv).abs() || eta < 1e-12 {
                eta *= 1.25;
                break (dn, pn);
            }
            eta *= 0.5;
        };
        if height(dn, pn) > h0 {
            break;
        }
        let c = q * p + t;
        let rel = DQuat::from_rotation_arc(q * dn, -DVec3::Z);
        let qn = (rel * q).normalize();
        let mut tn = rel * (t - c) + c;
        tn.z -= (qn * pn + tn).z;
        turned += d.angle_between(dn);
        d = dn;
        p = pn;
        q = qn;
        t = tn;
        if turned > 0.6f64.to_radians() || step % 2000 == 1999 {
            frames.push(Frame { pos: t, rot: q });
            turned = 0.0;
        }
    }
    frames.push(Frame { pos: t, rot: q });
    (frames, d)
}

const GOMBOC_STEP: f64 = 0.0005;
/// The largest ε for which the tests verify one stable and one unstable equilibrium and convexity.
pub const GOMBOC_MAX: f64 = 0.0395;

fn gomboc_params() -> Vec<Param> {
    vec![
        Param::num("eps", "Twist depth ε", GOMBOC_STEP, GOMBOC_MAX, GOMBOC_STEP, 0.035),
        Param::num("tilt", "Start: tilt (degrees)", 0.0, 180.0, 1.0, 100.0),
        Param::num("turn", "Start: turn (degrees)", 0.0, 360.0, 1.0, 170.0),
    ]
}

/// ε snapped to the steps the tests verify.
pub fn gomboc_eps(x: f64) -> f64 {
    ((x / GOMBOC_STEP).round() * GOMBOC_STEP).clamp(GOMBOC_STEP, GOMBOC_MAX)
}

fn gomboc(p: &P) -> Built {
    let eps = gomboc_eps(p.f("eps"));
    let r0 = 1.5;
    let (vol, g, area) = gomboc_moments(eps, 96, 96);
    let mut m = TriMesh::new();
    psurf(&mut m, 160, 320, &|u, v| {
        let (t, f) = (PI * u, -TAU * v);
        let d = DVec3::new(t.sin() * f.cos(), t.sin() * f.sin(), -t.cos());
        d * (r0 * (1.0 + eps * gomboc_f(d)))
    });
    m.color_by(|q| 0.5 * (1.0 + gomboc_f(q.normalize())));
    let mut b = solid(m);
    let mark = |u: DVec3, tone: super::Tone, b: &mut Built| {
        let x = u * (r0 * (1.0 + eps * gomboc_f(u)));
        let n = (x - g * r0).normalize();
        let (e1, e2) = kit::plane_basis(n);
        b.lines.push(tone_line(ring(x + n * 0.004, e1, e2, 0.09, 48), true, tone));
        b.lines.push(tone_line(vec![x, x + n * 0.35], false, tone));
        b.points.push(x);
    };
    // On the untwisted sphere f is the height w_x: its minimum (the stable point) is over w = −x.
    let st = gomboc_newton(eps, g, -DVec3::X).map(|s| s.0).unwrap_or(DVec3::X);
    let un = gomboc_newton(eps, g, DVec3::X).map(|s| s.0).unwrap_or(-DVec3::X);
    mark(st, super::Tone::Accent, &mut b);
    mark(un, super::Tone::Faint, &mut b);
    let (tl, tu) = (p.f("tilt").to_radians(), p.f("turn").to_radians());
    let d0 = DVec3::new(tl.sin() * tu.cos(), tl.sin() * tu.sin(), tl.cos());
    let (frames, _) = gomboc_roll(eps, g, d0);
    b.frames = frames.into_iter().map(|f| Frame { pos: f.pos * r0, rot: f.rot }).collect();
    b.frames_mode = "body";
    b.fact(Fact::count("Stable equilibria", 1).exact("1 (verified)"));
    b.fact(Fact::count("Unstable equilibria", 1).exact("1 (verified)"));
    b.fact(Fact::count("Saddle equilibria", 0).exact("0 (verified)"));
    b.fact(Fact::num("ε", eps));
    b.fact(Fact::len("Largest departure from the sphere |r − R|", eps * r0).exact("ε·R"));
    b.fact(Fact::vol("Volume", vol * r0.powi(3)).exact("R³/3·∮r³ dΩ, by spectral quadrature"));
    b.fact(Fact::area("Surface area", area * r0 * r0).exact("R²∮r√(r² + |∇r|²) dΩ, by spectral quadrature"));
    b.fact(Fact::len("Centre of mass from the centre", g.length() * r0).exact("O(ε²): the dipole moment of f is 0"));
    b.note("Radius r = R(1 + ε·sin θ·cos(φ − 2πF(θ))), F = (2 − 3cos θ + cos³θ)/4. The twist turns the height x into a function with one maximum, one minimum and no saddle, and keeps the centre of mass at the centre to first order.");
    b.note("Colour shows the twisted height f. Amber marks the stable resting point, faint the unstable one. Play the frames to watch it roll to rest from any start.");
    b.note("The famous 2006 gömböc of Domokos and Várkonyi is a different, more exaggerated shape; this one is a smooth closed-form body with the same property, nearly spherical, as every gömböc must be: such bodies can be neither flat nor thin.");
    b
}

// ------------------------------------------------------------------ gyroid

type Cx = nalgebra::Complex<f64>;

/// The gyroid's angle in the associate family of the Schwarz D surface: arctan(K(1/4)/K(3/4)).
pub fn gyroid_angle() -> f64 {
    (ell_k(0.25) / ell_k(0.75)).atan()
}

/// The cube face about −z (face coordinates p, q in [−1, 1], corners at the cube's
/// vertices) to ω by gnomonic then stereographic projection, with ∂ω/∂p and ∂ω/∂q.
/// The cube sits turned 45° about z in the ω frame, so its vertices are the roots
/// of 1 − 14ω⁴ + ω⁸. The sine in s = sin(πp/2) makes ω − (corner) quadratic in the
/// distance to the corner, which keeps the integrand smooth there.
pub fn face_omega(p: f64, q: f64) -> (Cx, Cx, Cx) {
    let (s, ds) = ((FRAC_PI_2 * p).sin(), FRAC_PI_2 * (FRAC_PI_2 * p).cos());
    let (t, dt) = ((FRAC_PI_2 * q).sin(), FRAC_PI_2 * (FRAC_PI_2 * q).cos());
    let l = (1.0 + s * s + t * t).sqrt();
    let rot = Cx::from_polar(1.0, 0.25 * PI);
    let st = Cx::new(s, t);
    let den = 1.0 + l;
    let w = rot * st / den;
    let wp = rot * (Cx::new(den, 0.0) - st * (s / l)) / (den * den) * ds;
    let wq = rot * (Cx::new(0.0, den) - st * (t / l)) / (den * den) * dt;
    (w, wp, wq)
}

/// The Weierstrass form e^{iθ}·(1 − ω², i(1 + ω²), 2ω)·R(ω), R = 1/√(1 − 14ω⁴ + ω⁸).
/// On the face about ω = 0 the principal root is the analytic branch with R(0) = 1.
pub fn wform(w: Cx, eith: Cx) -> [Cx; 3] {
    let one = Cx::new(1.0, 0.0);
    let w2 = w * w;
    let w4 = w2 * w2;
    let r = eith / (one - w4 * 14.0 + w4 * w4).sqrt();
    [r * (one - w2), r * Cx::new(0.0, 1.0) * (one + w2), r * w * 2.0]
}

/// The unit normal of the surface where the Gauss map is ω.
pub fn gauss_normal(w: Cx) -> DVec3 {
    let n = w.norm_sqr();
    DVec3::new(2.0 * w.re, 2.0 * w.im, n - 1.0) / (n + 1.0)
}

/// The surface over one face of the cube: X(ω) = Re ∫₀^ω (form), on an n × n grid
/// of face coordinates, by Gauss–Legendre along the grid lines from the centre.
pub struct GyroFace {
    pub n: usize,
    pub pos: Vec<DVec3>,
    pub om: Vec<Cx>,
}

impl GyroFace {
    pub fn new(theta: f64, n: usize) -> GyroFace {
        let n = n + n % 2;
        let mid = n / 2;
        let node = |i: usize| -1.0 + 2.0 * i as f64 / n as f64;
        let eith = Cx::from_polar(1.0, theta);
        let gl = gauss_legendre(12);
        let seg = |fixed: f64, a: f64, b: f64, along_p: bool| -> DVec3 {
            let (c, h) = (0.5 * (a + b), 0.5 * (b - a));
            let mut acc = DVec3::ZERO;
            for &(x, w) in &gl {
                let t = c + h * x;
                let (om, wp, wq) = if along_p { face_omega(t, fixed) } else { face_omega(fixed, t) };
                let d = if along_p { wp } else { wq };
                let f = wform(om, eith);
                acc += DVec3::new((f[0] * d).re, (f[1] * d).re, (f[2] * d).re) * (w * h);
            }
            acc
        };
        let walk = |line: &mut Vec<DVec3>, fixed: f64, along_p: bool| {
            for i in mid + 1..=n {
                line[i] = line[i - 1] + seg(fixed, node(i - 1), node(i), along_p);
            }
            for i in (0..mid).rev() {
                line[i] = line[i + 1] - seg(fixed, node(i), node(i + 1), along_p);
            }
        };
        let mut row = vec![DVec3::ZERO; n + 1];
        walk(&mut row, 0.0, true);
        let mut pos = vec![DVec3::ZERO; (n + 1) * (n + 1)];
        let mut om = vec![Cx::new(0.0, 0.0); (n + 1) * (n + 1)];
        for i in 0..=n {
            let mut col = vec![DVec3::ZERO; n + 1];
            col[mid] = row[i];
            walk(&mut col, node(i), false);
            for j in 0..=n {
                pos[j * (n + 1) + i] = col[j];
                om[j * (n + 1) + i] = face_omega(node(i), node(j)).0;
            }
        }
        GyroFace { n, pos, om }
    }

    /// X at the corner over the cube vertex (p, q, −1), p, q = ±1.
    pub fn corner(&self, p: i32, q: i32) -> DVec3 {
        let (i, j) = (if p > 0 { self.n } else { 0 }, if q > 0 { self.n } else { 0 });
        self.pos[j * (self.n + 1) + i]
    }

    /// The four edge periods 2(X(b′) − X(b)) between neighbouring corners: going from
    /// b to b′ on one sheet and back on the other closes a loop on the surface.
    pub fn periods(&self) -> Vec<DVec3> {
        let c = [(1, 1), (-1, 1), (-1, -1), (1, -1)];
        (0..4).map(|k| 2.0 * (self.corner(c[(k + 1) % 4].0, c[(k + 1) % 4].1) - self.corner(c[k].0, c[k].1))).collect()
    }
}

/// From the ω frame to the cube frame, where the faces of the cube face the axes.
fn to_cube() -> DMat3 {
    DMat3::from_rotation_z(-0.25 * PI)
}

/// The six rotations (cube frame) taking the face about −z to each face.
fn face_rotations() -> [DMat3; 6] {
    [
        DMat3::IDENTITY,
        DMat3::from_rotation_y(-FRAC_PI_2),
        DMat3::from_rotation_y(FRAC_PI_2),
        DMat3::from_rotation_x(FRAC_PI_2),
        DMat3::from_rotation_x(-FRAC_PI_2),
        DMat3::from_rotation_x(PI),
    ]
}

fn ivert(v: DVec3) -> [i32; 3] {
    [v.x.round() as i32, v.y.round() as i32, v.z.round() as i32]
}

/// The twelve pieces of one primitive cell (two sheets over six faces), as affine
/// maps of the face patch in the cube frame: x ↦ L·x + t, and the rotation that
/// carries its normals. A rotation M of the cube moves the Gauss map, and the form
/// is equivariant up to the sign ±1, so ±M (with a translation) carries the patch
/// onto the piece over the turned face; the translation is fixed by a shared corner.
pub fn gyroid_pieces(face: &GyroFace) -> Vec<(DMat3, DVec3, DMat3)> {
    let q = to_cube();
    let qi = q.transpose();
    let mut known: Vec<([i32; 3], DVec3)> = Vec::new();
    for (p, r) in [(1, 1), (-1, 1), (-1, -1), (1, -1)] {
        known.push(([p, r, -1], face.corner(p, r)));
    }
    let mut out = Vec::new();
    for m in face_rotations() {
        let rot = qi * m * q; // the same rotation in the ω frame
        let verts: Vec<[i32; 3]> = [(1, 1), (-1, 1), (-1, -1), (1, -1)].iter().map(|&(p, r)| ivert(m * DVec3::new(p as f64, r as f64, -1.0))).collect();
        let (b, xb) = verts.iter().find_map(|v| known.iter().find(|(k, _)| k == v).map(|(_, x)| (*v, *x))).expect("a corner already placed");
        let c = ivert(m.transpose() * DVec3::new(b[0] as f64, b[1] as f64, b[2] as f64));
        let xc = face.corner(c[0], c[1]);
        for sign in [1.0, -1.0] {
            let l = rot * sign;
            let t = xb - l * xc;
            out.push((q * l, q * t, q * rot));
            if sign > 0.0 {
                for v in &verts {
                    if !known.iter().any(|(k, _)| k == v) {
                        let u = ivert(m.transpose() * DVec3::new(v[0] as f64, v[1] as f64, v[2] as f64));
                        known.push((*v, l * face.corner(u[0], u[1]) + t));
                    }
                }
            }
        }
    }
    out
}

/// Edge of the cubic cell: the periods form a body-centred cubic lattice, every
/// coordinate a multiple of a/2 with all three of the same parity.
pub fn gyroid_cell(face: &GyroFace) -> f64 {
    let q = to_cube();
    let half = face.periods().iter().flat_map(|p| { let v = q * *p; [v.x.abs(), v.y.abs(), v.z.abs()] }).filter(|x| *x > 1e-9).fold(f64::INFINITY, f64::min);
    2.0 * half
}

fn face_area_density(p: f64, q: f64) -> f64 {
    let (w, wp, wq) = face_omega(p, q);
    let one = Cx::new(1.0, 0.0);
    let w4 = (w * w) * (w * w);
    (1.0 + w.norm_sqr()).powi(2) * (wp.conj() * wq).im.abs() / (one - w4 * 14.0 + w4 * w4).norm()
}

/// Area of the face patch: ∬|R|²(1 + |ω|²)² dA(ω). By the face's fourfold
/// symmetry, four times the quadrant [0, 1]²; that splits at its diagonal into
/// two triangles with a vertex at the corner (1, 1), and the Duffy map
/// (s, t) ↦ (1 − s, 1 − st) (Jacobian s) turns the corner, where the integrand
/// depends on direction, into a smooth edge for Gauss–Legendre.
pub fn gyroid_face_area() -> f64 {
    let gl = gauss_legendre(32);
    let mut sum = 0.0;
    for &(xs, ws) in &gl {
        for &(xt, wt) in &gl {
            let (s, t) = (0.5 * (xs + 1.0), 0.5 * (xt + 1.0));
            let w = 0.25 * ws * wt * s;
            sum += w * (face_area_density(1.0 - s, 1.0 - s * t) + face_area_density(1.0 - s * t, 1.0 - s));
        }
    }
    4.0 * sum
}

/// The same area by nested tanh–sinh over the whole face: an independent check.
pub fn gyroid_face_area_de() -> f64 {
    de(|p, _, _| de(|q, _, _| face_area_density(p, q), -1.0, 1.0), -1.0, 1.0)
}

/// Clip a triangle (positions, normals, values) to the box and fan it into `m`;
/// edges lying on a face of the box go to `cut`.
fn clip_tri(m: &mut TriMesh, cut: &mut Vec<Line>, tri: [(DVec3, DVec3, f32); 3], lo: DVec3, hi: DVec3) {
    let mut poly: Vec<(DVec3, DVec3, f32)> = tri.to_vec();
    for k in 0..3 {
        for (bound, keep_below) in [(hi[k], true), (lo[k], false)] {
            let inside = |p: &DVec3| if keep_below { p[k] <= bound } else { p[k] >= bound };
            let mut next = Vec::with_capacity(poly.len() + 2);
            for i in 0..poly.len() {
                let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
                let (ia, ib) = (inside(&a.0), inside(&b.0));
                if ia {
                    next.push(a);
                }
                if ia != ib {
                    let t = (bound - a.0[k]) / (b.0[k] - a.0[k]);
                    let mut p = a.0 + (b.0 - a.0) * t;
                    p[k] = bound;
                    next.push((p, a.1 + (b.1 - a.1) * t, a.2 + (b.2 - a.2) * t as f32));
                }
            }
            poly = next;
            if poly.len() < 3 {
                return;
            }
        }
    }
    let base = m.pos.len() as u32;
    for (p, n, v) in &poly {
        m.vertex_n(*p, *n);
        m.val.push(*v);
    }
    for i in 1..poly.len() as u32 - 1 {
        m.tri(base, base + i, base + i + 1);
    }
    for i in 0..poly.len() {
        let (a, b) = (poly[i].0, poly[(i + 1) % poly.len()].0);
        for k in 0..3 {
            for bound in [lo[k], hi[k]] {
                if a[k] == bound && b[k] == bound {
                    cut.push(ink(vec![a, b], false));
                }
            }
        }
    }
}

/// The gyroid inside the box [−cells·a/2, cells·a/2]³ (cube frame, unscaled).
pub fn gyroid_mesh(face: &GyroFace, cells: usize) -> (TriMesh, Vec<Line>, f64) {
    let a = gyroid_cell(face);
    let h = 0.5 * a * cells as f64;
    let (lo, hi) = (DVec3::splat(-h), DVec3::splat(h));
    let n = face.n;
    // The face mesh: normals from the Gauss map, colour by |K|/16 = |P(ω)|/(1 + |ω|²)⁴.
    let kval: Vec<f32> = face.om.iter().map(|w| {
        let w4 = (*w * *w) * (*w * *w);
        ((Cx::new(1.0, 0.0) - w4 * 14.0 + w4 * w4).norm() / (1.0 + w.norm_sqr()).powi(4)) as f32
    }).collect();
    let mut tris: Vec<[usize; 3]> = Vec::new();
    for j in 0..n {
        for i in 0..n {
            let id = |i: usize, j: usize| j * (n + 1) + i;
            tris.push([id(i, j), id(i + 1, j), id(i + 1, j + 1)]);
            tris.push([id(i, j), id(i + 1, j + 1), id(i, j + 1)]);
        }
    }
    let mut m = TriMesh::new();
    let mut cut = Vec::new();
    let span = (cells as i32) + 2;
    for (l, t, nr) in gyroid_pieces(face) {
        let pts: Vec<DVec3> = face.pos.iter().map(|p| l * *p + t).collect();
        let nrm: Vec<DVec3> = face.om.iter().map(|w| nr * gauss_normal(*w)).collect();
        let (plo, phi) = kit::bounds_of(pts.iter().copied()).unwrap();
        // Wind the triangles to agree with the Gauss-map normals.
        let [x, y, z] = tris[n * n].map(|i| pts[i]);
        let flip = (y - x).cross(z - x).dot(nrm[tris[n * n][0]]) < 0.0;
        for i in -span..=span {
            for j in -span..=span {
                for k in -span..=span {
                    if (i - j) % 2 != 0 || (j - k) % 2 != 0 {
                        continue;
                    }
                    let shift = DVec3::new(i as f64, j as f64, k as f64) * (0.5 * a);
                    if (plo + shift).cmpgt(hi).any() || (phi + shift).cmplt(lo).any() {
                        continue;
                    }
                    for tr in &tris {
                        let mut v = tr.map(|q| (pts[q] + shift, nrm[q], kval[q]));
                        if flip {
                            v.swap(1, 2);
                        }
                        clip_tri(&mut m, &mut cut, v, lo, hi);
                    }
                }
            }
        }
    }
    m.weld(1e-10 * a);
    (m, cut, a)
}

fn gyroid(p: &P) -> Built {
    let cells = p.u("cells").clamp(1, 2);
    let theta = gyroid_angle();
    let face = GyroFace::new(theta, if cells == 1 { 28 } else { 14 });
    let (mut m, cut, a) = gyroid_mesh(&face, cells);
    let k = 3.2 / (a * cells as f64);
    m.scale(k);
    let mut b = sheet(m);
    b.lines = cut.into_iter().map(|mut l| { l.pts.iter_mut().for_each(|p| *p *= k); l }).collect();
    let h = 1.6;
    for (s, t) in [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)] {
        for ax in 0..3 {
            let mut p0 = DVec3::splat(0.0);
            let mut p1 = DVec3::splat(0.0);
            p0[ax] = -h;
            p1[ax] = h;
            p0[(ax + 1) % 3] = s * h;
            p1[(ax + 1) % 3] = s * h;
            p0[(ax + 2) % 3] = t * h;
            p1[(ax + 2) % 3] = t * h;
            b.lines.push(faint(vec![p0, p1], false));
        }
    }
    let ratio = 24.0 * gyroid_face_area() / (a * a);
    let edge = 3.2 / cells as f64;
    b.fact(Fact::deg("Bonnet angle θ from the D surface", theta).exact("arctan(K(1/4)/K(3/4))"));
    b.fact(Fact::num("Mean curvature", 0.0).exact("0 exactly: built from Weierstrass–Enneper data"));
    b.fact(Fact::count("Genus of the smallest repeating piece", 3));
    b.fact(Fact::count("Euler characteristic per cubic cell", -8).exact("−8 (genus 5 in the cube torus)"));
    b.fact(Fact::num("Total curvature per cubic cell", -16.0 * PI).exact("∫K dA = 2πχ = −16π"));
    b.fact(Fact::len("Edge of the cubic cell", edge));
    b.fact(Fact::area("Area per cubic cell", ratio * edge * edge).exact("A ≈ 3.0914·a², by quadrature of the exact data"));
    b.fact(Fact::num("Area per cubic cell / a²", ratio));
    b.fact(Fact::text("Sides", "two congruent labyrinths, each half the volume"));
    b.note("Each cubic cell holds 24 congruent pieces, one per face of the cube on each of the two sheets of the Gauss map, computed by integrating the Weierstrass data g = ω, f = 1/√(1 − 14ω⁴ + ω⁸) and placed by the gyroid's own symmetries and its body-centred lattice of periods.");
    b.note("Colour shows |K|: zero at the flat points over the cube's corners, greatest at the centres of the pieces. The familiar sin x cos y + sin y cos z + sin z cos x = 0 is only an approximation of this surface.");
    b
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64, tol: f64) -> bool {
        (a - b).abs() <= tol * b.abs().max(1.0)
    }

    fn fact(b: &Built, label: &str) -> f64 {
        b.facts.iter().find(|f| f.label == label).and_then(|f| f.value).unwrap_or_else(|| panic!("no fact {label}"))
    }

    fn built(id: &str, set: &[(&str, f64)]) -> Built {
        let s = specs().into_iter().find(|s| s.id == id).unwrap();
        let mut b = (s.build)(&P::with(&s, set));
        b.mesh.finish_normals();
        b
    }

    fn patch_sum(ps: &[(Pf, usize, usize)], n: usize) -> (f64, f64) {
        ps.iter().fold((0.0, 0.0), |acc, (f, _, _)| {
            let (a, v) = patch_measures(f.as_ref(), n);
            // Patches are listed in either orientation; the solids are star-shaped about the origin.
            (acc.0 + a, acc.1 + v.abs())
        })
    }

    #[test]
    fn carlson_integrals_match_published_values() {
        // Carlson (1995), Numerical Algorithms 10: test values.
        assert!(close(rf(1.0, 2.0, 0.0), 1.311_028_777_146_1, 1e-13));
        assert!(close(rf(2.0, 3.0, 4.0), 0.584_082_841_677_15, 1e-13));
        assert!(close(rd(0.0, 2.0, 1.0), 1.797_210_352_103_4, 1e-13));
        assert!(close(rd(2.0, 3.0, 4.0), 0.165_105_272_942_61, 1e-13));
        assert!(close(rg(0.0, 16.0, 16.0), PI, 1e-13));
        assert!(close(rg(2.0, 3.0, 4.0), 1.725_503_028_069_2, 1e-13));
        assert!(close(ell_k(0.5), 1.854_074_677_301_372, 1e-14));
        assert!(close(ell_e(0.5), 1.350_643_881_047_675_5, 1e-14));
        // Incomplete integrals against direct quadrature of their definitions.
        let (f, e) = ell_fe(0.25 * PI, 4.0 / 3.0);
        let m = 4.0 / 3.0;
        assert!(close(f, kit::integrate(|t| 1.0 / (1.0 - m * t.sin().powi(2)).sqrt(), 0.0, 0.25 * PI), 1e-12));
        assert!(close(e, kit::integrate(|t| (1.0 - m * t.sin().powi(2)).sqrt(), 0.0, 0.25 * PI), 1e-12));
    }

    #[test]
    fn gamma_and_tanh_sinh() {
        assert!(close(gamma(0.5), PI.sqrt(), 1e-14));
        assert!(close(gamma(5.0), 24.0, 1e-14));
        assert!(close(gamma(2.5), 0.75 * PI.sqrt(), 1e-14));
        assert!(close(de(|x, _, _| x.powf(-0.5), 0.0, 1.0), 2.0, 1e-12));
        assert!(close(de(|_, dl, _| dl.ln(), 0.0, 1.0), -1.0, 1e-12));
        assert!(close(de(|_, _, dr| dr.powf(-0.9), 0.0, 1.0), 10.0, 1e-9));
        assert!(close(de(|x, _, _| (1.0 - x * x).sqrt(), 0.0, 1.0), 0.25 * PI, 1e-13));
    }

    #[test]
    fn ellipsoid_area_against_closed_forms_and_quadrature() {
        assert!(close(ellipsoid_area(1.3, 1.3, 1.3), 4.0 * PI * 1.69, 1e-13));
        // Oblate and prolate spheroids against their elementary formulas.
        let b = built("oblate-spheroid", &[]);
        let (a, c) = (1.6, 1.6 * 0.55);
        assert!(close(fact(&b, "Surface area"), ellipsoid_area(a, a, c), 1e-12));
        let b = built("prolate-spheroid", &[]);
        let (a, c) = (0.85, 0.85 * 1.9);
        assert!(close(fact(&b, "Surface area"), ellipsoid_area(a, a, c), 1e-12));
        // Triaxial: the parametric area integral by Gauss–Legendre.
        let (a, bb, c) = (1.8, 1.2, 0.8);
        let f = |u: f64, v: f64| {
            let (t, p) = (PI * u, TAU * v);
            DVec3::new(a * t.sin() * p.cos(), bb * t.sin() * p.sin(), c * t.cos())
        };
        let (area, vol) = patch_measures(&f, 96);
        assert!(close(area, ellipsoid_area(a, bb, c), 1e-9), "{area} {}", ellipsoid_area(a, bb, c));
        assert!(close(vol.abs(), 4.0 / 3.0 * PI * a * bb * c, 1e-9));
    }

    /// Every closed solid welds shut, faces out, and its mesh volume and area
    /// approach the exact values (to the resolution of the drawing).
    #[test]
    fn closed_solids_are_closed_and_measure_right() {
        for s in specs() {
            let mut sets: Vec<Vec<(&str, f64)>> = vec![vec![]];
            if s.id == "steinmetz-solid" || s.id == "meissner-body" {
                sets.push(vec![(s.params[1].key, 1.0)]);
            }
            for set in sets {
                let b = built(s.id, &set);
                if !b.solid {
                    continue;
                }
                let w = weld_near(&b.mesh, 1e-7);
                assert_eq!(w.boundary_edges(), 0, "{} {set:?}: open", s.id);
                let v = w.volume();
                assert!(v > 0.0, "{}: faces inward", s.id);
                if let Some(ex) = b.facts.iter().find(|f| f.label == "Volume").and_then(|f| f.value) {
                    assert!((v - ex).abs() < 2e-3 * ex, "{} {set:?}: mesh volume {v} vs {ex}", s.id);
                }
                for lab in ["Surface area", "Total surface area"] {
                    if let Some(ex) = b.facts.iter().find(|f| f.label == lab).and_then(|f| f.value) {
                        let a = b.mesh.area();
                        assert!((a - ex).abs() < 3e-3 * ex, "{} {set:?}: mesh area {a} vs {ex}", s.id);
                    }
                }
            }
        }
    }

    #[test]
    fn patch_solids_match_their_closed_forms() {
        // Oloid: area 4π, volume in elliptic integrals and its published value.
        let (a, v) = patch_sum(&oloid_patches(1.0), 64);
        assert!(close(a, 4.0 * PI, 1e-9), "oloid area {a}");
        assert!(close(v, oloid_volume(), 1e-9), "oloid volume {v} vs {}", oloid_volume());
        assert!(close(oloid_volume(), 3.052_418_468_424_374_9, 1e-14));
        // Sphericon.
        let (a, v) = patch_sum(&sphericon_patches(1.0), 32);
        assert!(close(a, 2.0 * 2f64.sqrt() * PI, 1e-10) && close(v, TAU / 3.0, 1e-10), "sphericon {a} {v}");
        // Steinmetz solids.
        let (a, v) = patch_sum(&steinmetz_patches(1.0, false), 48);
        assert!(close(a, 16.0, 1e-9) && close(v, 16.0 / 3.0, 1e-9), "bicylinder {a} {v}");
        let k = 2.0 - 2f64.sqrt();
        let (a, v) = patch_sum(&steinmetz_patches(1.0, true), 32);
        assert!(close(a, 24.0 * k, 1e-9) && close(v, 8.0 * k, 1e-9), "tricylinder {a} {v}");
        // Reuleaux tetrahedron and both Meissner bodies.
        let rt = Rt::new(1.0);
        let (a, v) = patch_sum(&rt.patches(&[]), 48);
        let (ve, ae) = reuleaux_measures(1.0);
        assert!(close(a, ae, 1e-9) && close(v, ve, 1e-9), "Reuleaux {a} {v} vs {ae} {ve}");
        let (ve, ae) = meissner_measures(1.0);
        for round in MEISSNER_ROUND {
            let (a, v) = patch_sum(&rt.patches(&round), 48);
            assert!(close(a, ae, 1e-9) && close(v, ve, 1e-9), "Meissner {round:?}: {a} {v} vs {ae} {ve}");
        }
    }

    /// Support value max p·d over the patches: dense samples, then local refinement.
    fn support(ps: &[(Pf, usize, usize)], d: DVec3) -> f64 {
        let mut best = f64::NEG_INFINITY;
        for (f, _, _) in ps {
            let n = 60;
            let (mut bu, mut bv, mut bs) = (0.0, 0.0, f64::NEG_INFINITY);
            for i in 0..=n {
                for j in 0..=n {
                    let (u, v) = (i as f64 / n as f64, j as f64 / n as f64);
                    let s = f(u, v).dot(d);
                    if s > bs {
                        (bu, bv, bs) = (u, v, s);
                    }
                }
            }
            let mut h = 1.0 / n as f64;
            while h > 1e-12 {
                let mut moved = false;
                for (du, dv) in [(h, 0.0), (-h, 0.0), (0.0, h), (0.0, -h)] {
                    let (u, v) = ((bu + du).clamp(0.0, 1.0), (bv + dv).clamp(0.0, 1.0));
                    let s = f(u, v).dot(d);
                    if s > bs {
                        (bu, bv, bs, moved) = (u, v, s, true);
                    }
                }
                if !moved {
                    h *= 0.5;
                }
            }
            best = best.max(bs);
        }
        best
    }

    #[test]
    fn meissner_bodies_have_constant_width_and_reuleaux_does_not() {
        let rt = Rt::new(1.0);
        for round in MEISSNER_ROUND {
            let ps = rt.patches(&round);
            for k in 0..40 {
                // Directions spread by the golden angle.
                let z = 1.0 - 2.0 * (k as f64 + 0.5) / 40.0;
                let ph = k as f64 * 2.399_963_229_728_653;
                let d = DVec3::new((1.0 - z * z).sqrt() * ph.cos(), (1.0 - z * z).sqrt() * ph.sin(), z);
                let w = support(&ps, d) + support(&ps, -d);
                assert!((w - 1.0).abs() < 1e-7, "{round:?}: width {w} along {d}");
            }
        }
        let ps = rt.patches(&[]);
        let d = (rt.edge(0, 1, 0.5) - rt.edge(2, 3, 0.5)).normalize();
        let w = support(&ps, d) + support(&ps, -d);
        assert!(close(w, 3f64.sqrt() - 0.5f64.sqrt(), 1e-9), "{w}");
    }

    #[test]
    fn revolved_solids_match_quadrature() {
        // Egg: d = 0 is a spheroid; otherwise check against the revolved profile by Gauss–Legendre.
        let (v, a) = egg_measures(1.5, 1.05, 0.0);
        assert!(close(v, 4.0 / 3.0 * PI * 1.05 * 1.05 * 1.5, 1e-12) && close(a, ellipsoid_area(1.05, 1.05, 1.5), 1e-12));
        let (aa, bb, d) = (1.5, 1.05, 0.4);
        let f = |u: f64, s: f64| {
            let (r, z) = egg_profile(aa, bb, d, PI * u);
            DVec3::new(r * (TAU * s).cos(), r * (TAU * s).sin(), z)
        };
        let (a, v) = patch_measures(&f, 96);
        let (ve, ae) = egg_measures(aa, bb, d);
        assert!(close(a, ae, 1e-9) && close(v.abs(), ve, 1e-9), "egg {a} {v} vs {ae} {ve}");
        // The widest circle is at x = −d with radius b.
        let rho2 = |x: f64| bb * bb * (aa * aa - x * x) / (aa * aa + d * d + 2.0 * d * x);
        assert!(close(rho2(-d), bb * bb, 1e-14) && rho2(-d + 1e-4) < rho2(-d) && rho2(-d - 1e-4) < rho2(-d));
        // Superegg and superellipsoid reduce to the sphere and ellipsoid.
        let (v, a) = superegg_measures(1.2, 1.2, 2.0);
        assert!(close(v, 4.0 / 3.0 * PI * 1.728, 1e-13) && close(a, 4.0 * PI * 1.44, 1e-11), "{v} {a}");
        let (v, a) = superegg_measures(1.0, 1.6, 2.0);
        assert!(close(a, ellipsoid_area(1.0, 1.0, 1.6), 1e-11), "{v} {a}");
        assert!(close(superellipsoid_volume(1.0, 1.0, 1.8, 1.2, 0.8), 4.0 / 3.0 * PI * 1.8 * 1.2 * 0.8, 1e-13));
        assert!(close(superellipsoid_area(1.0, 1.0, 1.8, 1.2, 0.8), ellipsoid_area(1.8, 1.2, 0.8), 1e-11));
        // e₂ = 1 with e₁ = 2/t is the superegg.
        let t = 2.5;
        assert!(close(superellipsoid_area(2.0 / t, 1.0, 1.0, 1.0, 1.33), superegg_measures(1.0, 1.33, t).1, 1e-11));
        assert!(close(superellipsoid_volume(2.0 / t, 1.0, 1.0, 1.0, 1.33), superegg_measures(1.0, 1.33, t).0, 1e-13));
        // e₁ = e₂ = 2: the octahedron |x| + |y| + |z| = 1, area 4√3, volume 4/3.
        assert!(close(superellipsoid_area(2.0, 2.0, 1.0, 1.0, 1.0), 4.0 * 3f64.sqrt(), 1e-10));
        assert!(close(superellipsoid_volume(2.0, 2.0, 1.0, 1.0, 1.0), 4.0 / 3.0, 1e-13));
        // Boxy: Richardson extrapolation of mesh area at two resolutions.
        let (e1, e2) = (0.4, 0.6);
        let mesh_area = |n: usize| {
            let mut m = TriMesh::new();
            psurf(&mut m, n, 2 * n, &|u, v| {
                let (h, w) = (-FRAC_PI_2 + PI * u, -PI + TAU * v);
                let ch = spow(h.cos(), e1);
                DVec3::new(ch * spow(w.cos(), e2), ch * spow(w.sin(), e2), spow(h.sin(), e1))
            });
            m.area()
        };
        let (a1, a2) = (mesh_area(400), mesh_area(800));
        let rich = (4.0 * a2 - a1) / 3.0;
        assert!(close(rich, superellipsoid_area(e1, e2, 1.0, 1.0, 1.0), 2e-5), "{rich} vs {}", superellipsoid_area(e1, e2, 1.0, 1.0, 1.0));
    }

    #[test]
    fn tori_horns_and_pseudosphere() {
        // Spindle torus: apple and lemon by direct quadrature of their profiles.
        let (big, r): (f64, f64) = (0.6, 1.0);
        let c = (r * r - big * big).sqrt();
        let [va, vl, aa, al] = spindle_measures(big, r);
        let w = |z: f64| (r * r - z * z).sqrt();
        let va_q = PI * kit::integrate(|z| (big + w(z)).powi(2), -r, r) - PI * kit::integrate(|z| (big - w(z)).powi(2), c, r) * 2.0;
        let vl_q = PI * kit::integrate(|z| (w(z) - big).powi(2), -c, c);
        assert!(close(va, va_q, 1e-10) && close(vl, vl_q, 1e-10), "{va} {va_q} {vl} {vl_q}");
        let t1 = (big / r).acos();
        assert!(close(aa, TAU * r * kit::integrate(|t| big + r * t.cos(), -(PI - t1), PI - t1), 1e-12));
        assert!(close(al, TAU * r * kit::integrate(|t| r * t.cos() - big, -t1, t1), 1e-12));
        assert!(close(va - vl, 2.0 * PI * PI * big * r * r, 1e-12) && close(aa - al, 4.0 * PI * PI * big * r, 1e-12));
        // Gabriel's horn.
        for l in [2.0, 8.0, 100.0] {
            let q = TAU * kit::integrate(|x| (1.0 + x.powi(-4)).sqrt() / x, 1.0, l);
            assert!(close(horn_area(l), q, 1e-11), "{l}");
        }
        // Pseudosphere: drawn area and volume by quadrature; K is constant.
        let b = built("pseudosphere", &[]);
        let (r, tm) = (1.0, 3.0);
        let a_q = 2.0 * TAU * kit::integrate(|t| r / t.cosh() * r * t.tanh(), 0.0, tm);
        let v_q = 2.0 * PI * kit::integrate(|t| (r / t.cosh()).powi(2) * r * t.tanh().powi(2), 0.0, tm);
        assert!(close(fact(&b, "Area of the drawn part"), a_q, 1e-12) && close(fact(&b, "Volume of the drawn part"), v_q, 1e-12));
        assert!(fact(&b, "Largest deviation of K·R² from −1 over the drawn part") < 1e-9);
    }

    #[test]
    fn quadric_patches_match_quadrature() {
        let b = built("paraboloid", &[]);
        let (k, h): (f64, f64) = (0.6, 2.2);
        let rm = (h / k).sqrt();
        let (a, _) = patch_measures(&|u, v| { let r = rm * u; DVec3::new(r * (TAU * v).cos(), r * (TAU * v).sin(), k * r * r) }, 64);
        assert!(close(fact(&b, "Area of the drawn bowl"), a, 1e-9));
        let b = built("hyperbolic-paraboloid", &[]);
        let (c, rr) = (1.0, 1.7);
        let (a, _) = patch_measures(&|u, v| { let (x, y) = (rr * u * (TAU * v).cos(), rr * u * (TAU * v).sin()); DVec3::new(x, y, (x * x - y * y) / (2.0 * c)) }, 64);
        assert!(close(fact(&b, "Area over the disc ρ ≤ R"), a, 1e-9));
        let b = built("hyperboloid-of-one-sheet", &[]);
        let (aa, c, h) = (0.8, 1.0, 1.4);
        let (a, _) = patch_measures(&|u, v| { let z = -h + 2.0 * h * u; let r = aa * (1.0 + z * z / (c * c)).sqrt(); DVec3::new(r * (TAU * v).cos(), r * (TAU * v).sin(), z) }, 64);
        assert!(close(fact(&b, "Area of the drawn part"), a, 1e-9));
        let b = built("hyperboloid-of-two-sheets", &[]);
        let (aa, c, h): (f64, f64, f64) = (0.8, 0.5, 1.3);
        let tm = ((c + h) / c).acosh();
        let (a, _) = patch_measures(&|u, v| { let t = tm * u; DVec3::new(aa * t.sinh() * (TAU * v).cos(), aa * t.sinh() * (TAU * v).sin(), c * t.cosh()) }, 64);
        assert!(close(fact(&b, "Area of each drawn sheet"), a, 1e-9));
        // Both rulings of the hyperboloid lie on it.
        let (aa, c) = (0.8, 1.0);
        for l in built("hyperboloid-of-one-sheet", &[]).lines.iter().filter(|l| l.tone == super::super::Tone::Faint && l.pts.len() == 2) {
            for p in &l.pts {
                assert!(((p.x * p.x + p.y * p.y) / (aa * aa) - p.z * p.z / (c * c) - 1.0).abs() < 1e-9);
            }
        }
    }

    #[test]
    fn catenoid_and_helicoid_are_isometric_minimal_surfaces() {
        let (c, vm) = (0.8, 1.3);
        for al in [0.0, 0.4, 1.0, FRAC_PI_2] {
            let f = |u: f64, v: f64| assoc(c, al, -PI + TAU * u, -vm + 2.0 * vm * v);
            let (a, _) = patch_measures(&f, 64);
            assert!(close(a, PI * c * c * (2.0 * vm + (2.0 * vm).sinh()), 1e-9), "α {al}: {a}");
            // Mean curvature from the second fundamental form by finite differences.
            let h = 1e-4;
            for (u, v) in [(0.3, -0.7), (1.1, 0.2), (2.5, 1.0)] {
                let x = |du: f64, dv: f64| assoc(c, al, u + du, v + dv);
                let (xu, xv) = ((x(h, 0.0) - x(-h, 0.0)) / (2.0 * h), (x(0.0, h) - x(0.0, -h)) / (2.0 * h));
                let xuu = (x(h, 0.0) - 2.0 * x(0.0, 0.0) + x(-h, 0.0)) / (h * h);
                let xvv = (x(0.0, h) - 2.0 * x(0.0, 0.0) + x(0.0, -h)) / (h * h);
                let xuv = (x(h, h) - x(h, -h) - x(-h, h) + x(-h, -h)) / (4.0 * h * h);
                let n = xu.cross(xv).normalize();
                let (e, ff, g) = (xu.dot(xu), xu.dot(xv), xv.dot(xv));
                let (l, m, nn) = (xuu.dot(n), xuv.dot(n), xvv.dot(n));
                let hm = (e * nn - 2.0 * ff * m + g * l) / (2.0 * (e * g - ff * ff));
                assert!(hm.abs() < 1e-5, "H = {hm}");
                // The metric c²cosh²v(du² + dv²) is the same for every α.
                assert!(close(e, (c * v.cosh()).powi(2), 1e-7) && close(g, e, 1e-7) && ff.abs() < 1e-7);
            }
        }
    }

    #[test]
    fn gomboc_dipole_vanishes_and_moments_converge() {
        // ∫ f·u dΩ = 0: the reason the centre of mass stays at the centre to first order.
        let gl = gauss_legendre(64);
        let mut dip = DVec3::ZERO;
        for &(z, w) in &gl {
            for k in 0..128 {
                let ph = TAU * k as f64 / 128.0;
                let s = (1.0 - z * z).sqrt();
                let u = DVec3::new(s * ph.cos(), s * ph.sin(), z);
                dip += u * (gomboc_f(u) * w * TAU / 128.0);
            }
        }
        assert!(dip.length() < 1e-14, "{dip}");
        for eps in [0.01, GOMBOC_MAX] {
            let (v1, g1, a1) = gomboc_moments(eps, 48, 64);
            let (v2, g2, a2) = gomboc_moments(eps, 96, 128);
            assert!(close(v1, v2, 1e-14) && close(a1, a2, 1e-13) && (g1 - g2).length() < 1e-15, "{v1} {v2} {a1} {a2} {g1} {g2}");
            assert!(g2.length() < 2.0 * eps * eps, "G is second order: {}", g2.length());
        }
    }

    /// Every ε the slider allows: exactly one stable and one unstable equilibrium,
    /// no saddle, no region left uncertified, and positive Gaussian curvature.
    #[test]
    fn gomboc_every_allowed_eps_is_mono_monostatic_and_convex() {
        let steps = (GOMBOC_MAX / GOMBOC_STEP).round() as usize;
        for k in 1..=steps {
            let eps = gomboc_eps(k as f64 * GOMBOC_STEP);
            let c = gomboc_verify(eps);
            println!("ε = {eps}: max {} min {} saddles {} uncertified {} cells {} margin {:.2} least K {:.4}", c.maxima, c.minima, c.saddles, c.uncertified, c.cells, c.margin, c.min_k);
            assert_eq!((c.maxima, c.minima, c.saddles, c.uncertified), (1, 1, 0, 0), "ε = {eps}");
            assert!(c.margin > 1.0 && c.min_k > 0.0, "ε = {eps}");
        }
        // At the largest ε, a three times finer grid finds the same least curvature.
        let (k1, k3) = (gomboc_min_curvature(GOMBOC_MAX, 240), gomboc_min_curvature(GOMBOC_MAX, 720));
        assert!(k3 > 0.0 && (k1 - k3).abs() < 1e-3, "{k1} {k3}");
    }

    #[test]
    fn gomboc_rolls_to_its_one_resting_point() {
        let eps = 0.035;
        let (_, g, _) = gomboc_moments(eps, 96, 96);
        let st = gomboc_newton(eps, g, -DVec3::X).unwrap().0;
        assert!(st.x > 0.99, "the stable point is where r is least, near +x");
        let xs = st * (1.0 + eps * gomboc_f(st));
        let rest = (xs - g).normalize();
        for (tilt, turn) in [(100.0f64, 170.0f64), (10.0, 0.0), (90.0, 181.0), (170.0, 300.0), (60.0, 45.0)] {
            let (tl, tu) = (tilt.to_radians(), turn.to_radians());
            let d0 = DVec3::new(tl.sin() * tu.cos(), tl.sin() * tu.sin(), tl.cos());
            let (frames, d) = gomboc_roll(eps, g, d0);
            let heights: Vec<f64> = frames.iter().map(|f| (f.rot * g + f.pos).z).collect();
            assert!(heights.windows(2).all(|w| w[1] <= w[0] + 1e-12), "G rose ({tilt}, {turn})");
            assert!(d.angle_between(rest) < 1e-5, "({tilt}, {turn}): came to rest {} rad from the stable point", d.angle_between(rest));
            let last = frames.last().unwrap();
            assert!((last.rot * xs + last.pos).z.abs() < 1e-5, "resting on the stable point");
            assert!(frames.len() < 1500);
        }
    }

    #[test]
    fn gyroid_is_the_associate_with_a_body_centred_lattice() {
        assert!((gyroid_angle().to_degrees() - 38.014_7).abs() < 1e-4, "{}", gyroid_angle().to_degrees());
        // The form is isotropic (Φ·Φ = 0), so X is conformal and harmonic: a minimal surface.
        for w in [Cx::new(0.1, 0.2), Cx::new(-0.3, 0.05), Cx::new(0.2, -0.25)] {
            let f = wform(w, Cx::from_polar(1.0, gyroid_angle()));
            assert!((f[0] * f[0] + f[1] * f[1] + f[2] * f[2]).norm() < 1e-14);
        }
        let q = to_cube();
        let face = GyroFace::new(gyroid_angle(), 40);
        let a = gyroid_cell(&face);
        for p in face.periods() {
            let v = q * p / (0.5 * a);
            let r = v.round();
            assert!((v - r).length() < 1e-11, "period {v} is not on the lattice");
            assert!(r.x.abs() == 1.0 && r.y.abs() == 1.0 && r.z.abs() == 1.0, "{r}");
        }
        // Half a degree away the periods no longer close up on a cubic lattice.
        let off = GyroFace::new(gyroid_angle() + 0.5f64.to_radians(), 40);
        let v = q * off.periods()[0];
        assert!((v.x.abs() - v.y.abs()).abs().max((v.y.abs() - v.z.abs()).abs()) > 1e-3);
        // Area per conventional cubic cell over a²: G 3.0915, D 3.8377, P 2.3451 (Schoen; Fischer and Koch).
        let af = gyroid_face_area();
        assert!(close(af, gyroid_face_area_de(), 1e-11), "{af} {}", gyroid_face_area_de());
        let g = 24.0 * af / (a * a);
        let d_face = GyroFace::new(0.0, 40);
        let ad = d_face.periods().iter().map(|p| (q * *p).abs().max_element()).fold(0.0, f64::max) * 2.0;
        let p_face = GyroFace::new(FRAC_PI_2, 40);
        let ap = p_face.periods().iter().map(|p| (q * *p).abs().max_element()).fold(0.0, f64::max);
        let (d, pp) = (48.0 * af / (ad * ad), 12.0 * af / (ap * ap));
        println!("A/a²: G {g:.6}  D {d:.6}  P {pp:.6}");
        assert!((g - 3.0915).abs() < 1e-4 && (d - 3.8377).abs() < 1e-4 && (pp - 2.3451).abs() < 1e-4);
        // The D and P periods are the complete integrals K(1/4) and K(3/4).
        assert!(close(ad * 0.5, ell_k(0.25), 1e-12) && close(ap, ell_k(0.75), 1e-12));
    }

    #[test]
    fn gyroid_form_is_equivariant_under_the_cube_rotations() {
        let q = to_cube();
        let eith = Cx::from_polar(1.0, gyroid_angle());
        let stereo = |n: DVec3| Cx::new(n.x, n.y) / (1.0 - n.z);
        for m in face_rotations() {
            let rot = q.transpose() * m * q;
            let mob = |w: Cx| stereo(rot * gauss_normal(w));
            for w in [Cx::new(0.11, 0.07), Cx::new(-0.2, 0.13), Cx::new(0.05, -0.3)] {
                let h = 1e-6;
                let dm = (mob(w + h) - mob(w - h)) / (2.0 * h);
                let lhs = wform(mob(w), eith).map(|c| c * dm);
                let f = wform(w, eith);
                let re = rot * DVec3::new(f[0].re, f[1].re, f[2].re);
                let im = rot * DVec3::new(f[0].im, f[1].im, f[2].im);
                let rhs = [Cx::new(re.x, im.x), Cx::new(re.y, im.y), Cx::new(re.z, im.z)];
                let k = (0..3).max_by(|&i, &j| rhs[i].norm().total_cmp(&rhs[j].norm())).unwrap();
                let lam = lhs[k] / rhs[k];
                assert!((lam - 1.0).norm() < 1e-7 || (lam + 1.0).norm() < 1e-7, "phase {lam}");
                for c in 0..3 {
                    assert!((lhs[c] - rhs[c] * lam).norm() < 1e-7);
                }
            }
        }
    }

    #[test]
    fn gyroid_pieces_glue_into_one_surface() {
        let face = GyroFace::new(gyroid_angle(), 12);
        let (m, _, a) = gyroid_mesh(&face, 1);
        let w = weld_near(&m, 1e-9 * a);
        let h = 0.5 * a;
        let mut count: std::collections::HashMap<(u32, u32), i32> = std::collections::HashMap::new();
        for t in &w.tri {
            for k in 0..3 {
                let (x, y) = (t[k], t[(k + 1) % 3]);
                *count.entry((x.min(y), x.max(y))).or_insert(0) += 1;
            }
        }
        assert!(count.values().all(|&c| c <= 2), "an edge shared by three triangles");
        let on_box = |p: DVec3, k: usize| (p[k].abs() - h).abs() < 1e-12 * a;
        for (&(x, y), &c) in &count {
            if c == 1 {
                let (p, r) = (w.pos[x as usize], w.pos[y as usize]);
                assert!((0..3).any(|k| on_box(p, k) && on_box(r, k) && p[k] * r[k] > 0.0), "a gap inside the cell at {p}");
            }
        }
        // Normals from the Gauss map agree with every triangle's winding.
        for t in &m.tri {
            let [x, y, z] = t.map(|i| m.pos[i as usize]);
            let g = (y - x).cross(z - x);
            if g.length() > 1e-12 * a * a {
                assert!(g.dot(m.nrm[t[0] as usize]) > 0.0);
            }
        }
        // The cube is a fundamental domain of the cubic lattice: the mesh area is the area per cell.
        let fine = GyroFace::new(gyroid_angle(), 28);
        let (mf, _, af) = gyroid_mesh(&fine, 1);
        let want = 24.0 * gyroid_face_area();
        assert!((mf.area() - want).abs() < 3e-3 * want, "{} vs {want} (a = {af})", mf.area());
    }

    /// Default drawings stay light, and every one reports its facts (shown with --nocapture).
    #[test]
    fn default_builds_are_light() {
        for s in specs() {
            let t = std::time::Instant::now();
            let b = (s.build)(&P::defaults(&s));
            let ms = t.elapsed().as_secs_f64() * 1e3;
            println!("{:<26} {:>7} tris {:>6.0} ms  frames {}", s.id, b.mesh.tri.len(), ms, b.frames.len());
            for f in &b.facts {
                println!("    {}: {} {}", f.label, f.value.map(|v| format!("{v:.12}")).unwrap_or_default(), f.text.clone().or(f.exact.clone()).unwrap_or_default());
            }
            assert!(b.mesh.tri.len() < 150_000, "{}: {} triangles", s.id, b.mesh.tri.len());
        }
    }
}
