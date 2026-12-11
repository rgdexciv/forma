//! Flat shapes: everyday shapes, triangles, quadrilaterals, polygons, curved
//! flat shapes, star polygons and symbols. Boundaries made of circular arcs
//! are kept as exact arcs: areas come from Green's theorem applied to each
//! piece in closed form, lengths from exact arc lengths. Curves are
//! tessellated only to draw them.

use super::kit::{self, accent, faint, ink, lift};
use super::{Built, Fact, Kind, Param, Spec, P};
use glam::{DVec2, DVec3};
use std::f64::consts::{FRAC_PI_2, PI, TAU};
use std::rc::Rc;

pub(super) const EVERYDAY: &str = "Everyday flat shapes";
pub(super) const TRIANGLES: &str = "Triangles";
pub(super) const QUADS: &str = "Quadrilaterals";
pub(super) const POLYGONS: &str = "Polygons";
pub(super) const CURVED: &str = "Curved flat shapes";
pub(super) const STARS: &str = "Star polygons";
pub(super) const SYMBOLS: &str = "Symbols and everyday forms";
pub(super) const CONICS: &str = "Conic sections and classic curves";
pub(super) const SPIRALS: &str = "Spirals";

pub fn specs() -> Vec<Spec> {
    let mut v = Vec::new();
    v.extend(everyday_specs());
    v.extend(triangle_specs());
    v.extend(quad_specs());
    v.extend(polygon_specs());
    v.extend(curved_specs());
    v.extend(star_specs());
    v.extend(symbol_specs());
    v
}

/// A flat spec.
#[allow(clippy::too_many_arguments)]
pub(super) fn spec(id: &'static str, name: &'static str, family: &'static str, also: &'static [&'static str], aka: &'static [&'static str], about: &'static str, params: Vec<Param>, build: fn(&P) -> Built) -> Spec {
    Spec { id, name, family, also, aka, about, kind: Kind::Flat, params, build }
}

// ------------------------------------------------------------ exact boundaries

/// One piece of a boundary.
#[derive(Clone)]
pub(super) enum Piece {
    Seg(DVec2, DVec2),
    /// Arc of the circle with centre `c` and radius `r` from angle `a0` to
    /// `a1`; `a1 < a0` runs clockwise.
    Arc { c: DVec2, r: f64, a0: f64, a1: f64 },
    /// Involute of the circle of radius `rb`, `rb(cos t + t sin t, sin t − t cos t)`
    /// for `t` from `t0` to `t1`, mirrored in the x axis when `mirror`, then
    /// turned by `rot` about the origin.
    Inv { rb: f64, rot: f64, mirror: bool, t0: f64, t1: f64 },
    /// A smooth curve given as point and derivative; measured by quadrature.
    Curve(Rc<dyn Fn(f64) -> (DVec2, DVec2)>, f64, f64),
}

pub(super) fn rot(v: DVec2, a: f64) -> DVec2 {
    let (s, c) = a.sin_cos();
    DVec2::new(c * v.x - s * v.y, s * v.x + c * v.y)
}

pub(super) fn polar(r: f64, a: f64) -> DVec2 {
    DVec2::new(r * a.cos(), r * a.sin())
}

fn involute_pt(rb: f64, rot_a: f64, mirror: bool, t: f64) -> DVec2 {
    let (s, c) = t.sin_cos();
    let mut p = DVec2::new(rb * (c + t * s), rb * (s - t * c));
    if mirror {
        p.y = -p.y;
    }
    rot(p, rot_a)
}

impl Piece {
    /// The point a fraction `s` of the way along the parameter.
    pub fn at(&self, s: f64) -> DVec2 {
        match self {
            Piece::Seg(a, b) => a.lerp(*b, s),
            Piece::Arc { c, r, a0, a1 } => *c + polar(*r, a0 + (a1 - a0) * s),
            Piece::Inv { rb, rot, mirror, t0, t1 } => involute_pt(*rb, *rot, *mirror, t0 + (t1 - t0) * s),
            Piece::Curve(f, t0, t1) => f(t0 + (t1 - t0) * s).0,
        }
    }
    pub fn end(&self) -> DVec2 {
        self.at(1.0)
    }
    /// ½∫(x dy − y dx) along the piece; summed round a loop this is the area.
    pub fn green(&self) -> f64 {
        match self {
            Piece::Seg(a, b) => 0.5 * a.perp_dot(*b),
            Piece::Arc { c, r, a0, a1 } => 0.5 * (r * r * (a1 - a0) + r * c.x * (a1.sin() - a0.sin()) - r * c.y * (a1.cos() - a0.cos())),
            // x y' − y x' = rb² t² for the involute; turning keeps it, mirroring flips it.
            Piece::Inv { rb, mirror, t0, t1, .. } => (if *mirror { -1.0 } else { 1.0 }) * rb * rb * (t1.powi(3) - t0.powi(3)) / 6.0,
            Piece::Curve(f, t0, t1) => quad(
                |t| {
                    let (p, d) = f(t);
                    0.5 * p.perp_dot(d)
                },
                *t0,
                *t1,
            ),
        }
    }
    pub fn length(&self) -> f64 {
        match self {
            Piece::Seg(a, b) => (*b - *a).length(),
            Piece::Arc { r, a0, a1, .. } => r * (a1 - a0).abs(),
            Piece::Inv { rb, t0, t1, .. } => 0.5 * rb * (t1 * t1 - t0 * t0).abs(),
            Piece::Curve(f, t0, t1) => quad(|t| f(t).1.length(), t0.min(*t1), t0.max(*t1)),
        }
    }
    pub fn reversed(&self) -> Piece {
        match self.clone() {
            Piece::Seg(a, b) => Piece::Seg(b, a),
            Piece::Arc { c, r, a0, a1 } => Piece::Arc { c, r, a0: a1, a1: a0 },
            Piece::Inv { rb, rot, mirror, t0, t1 } => Piece::Inv { rb, rot, mirror, t0: t1, t1: t0 },
            Piece::Curve(f, t0, t1) => Piece::Curve(f, t1, t0),
        }
    }
    /// Push points from the start up to, not including, the end.
    pub fn tess(&self, out: &mut Vec<DVec2>) {
        match self {
            Piece::Seg(a, _) => out.push(*a),
            Piece::Arc { a0, a1, .. } => {
                // 1024 chords per full turn: far below a pixel at any normal framing.
                let n = (((a1 - a0).abs() / TAU) * 1024.0).ceil().max(6.0) as usize;
                out.extend((0..n).map(|i| self.at(i as f64 / n as f64)));
            }
            Piece::Inv { rb, rot, mirror, t0, t1 } => {
                // Even steps in t² are even steps in arc length.
                let n = 48;
                let (q0, q1) = (t0 * t0, t1 * t1);
                for i in 0..n {
                    let t = (q0 + (q1 - q0) * i as f64 / n as f64).sqrt();
                    out.push(involute_pt(*rb, *rot, *mirror, t));
                }
            }
            Piece::Curve(f, t0, t1) => {
                let g = |t: f64| f(t).0;
                let mut pts = adapt(&g, *t0, *t1, 128, 1e-4);
                pts.pop();
                out.extend(pts);
            }
        }
    }
}

pub(super) fn arc(c: DVec2, r: f64, a0: f64, a1: f64) -> Piece {
    Piece::Arc { c, r, a0, a1 }
}

/// Arc of the circle about `c` from point `from` to point `to`, turning
/// counter-clockwise when `ccw`, else clockwise.
pub(super) fn arc_to(c: DVec2, from: DVec2, to: DVec2, ccw: bool) -> Piece {
    let r = (from - c).length();
    let a0 = (from - c).to_angle();
    let mut s = (to - c).to_angle() - a0;
    if ccw {
        while s <= 1e-12 {
            s += TAU;
        }
        while s > TAU {
            s -= TAU;
        }
    } else {
        while s >= -1e-12 {
            s -= TAU;
        }
        while s < -TAU {
            s += TAU;
        }
    }
    arc(c, r, a0, a0 + s)
}

/// The shorter arc of the circle about `c` from `from` to `to`.
pub(super) fn arc_short(c: DVec2, from: DVec2, to: DVec2) -> Piece {
    let r = (from - c).length();
    let a0 = (from - c).to_angle();
    let mut s = (to - c).to_angle() - a0;
    while s > PI {
        s -= TAU;
    }
    while s <= -PI {
        s += TAU;
    }
    arc(c, r, a0, a0 + s)
}

pub(super) fn loop_area(l: &[Piece]) -> f64 {
    l.iter().map(Piece::green).sum()
}

pub(super) fn loop_len(l: &[Piece]) -> f64 {
    l.iter().map(Piece::length).sum()
}

pub(super) fn loop_pts(l: &[Piece]) -> Vec<DVec2> {
    let mut out = Vec::new();
    for p in l {
        p.tess(&mut out);
    }
    out
}

/// The loop run counter-clockwise.
pub(super) fn ccw(l: Vec<Piece>) -> Vec<Piece> {
    if loop_area(&l) < 0.0 {
        l.iter().rev().map(Piece::reversed).collect()
    } else {
        l
    }
}

/// Fill a region with holes and outline every boundary in ink.
pub(super) fn draw_region(b: &mut Built, outer: &[Piece], holes: &[Vec<Piece>]) {
    let o = loop_pts(outer);
    let hs: Vec<Vec<DVec2>> = holes.iter().map(|h| loop_pts(h)).collect();
    b.mesh.region(&o, &hs, 0.0);
    b.lines.push(ink(lift(&o), true));
    for h in &hs {
        b.lines.push(ink(lift(h), true));
    }
}

/// Fill and outline a polygon given by its corners.
pub(super) fn draw_poly(b: &mut Built, pts: &[DVec2]) {
    b.mesh.region(pts, &[], 0.0);
    b.lines.push(ink(lift(pts), true));
}

/// A full circle as a closed point ring.
pub(super) fn circle_pts(c: DVec2, r: f64, n: usize) -> Vec<DVec2> {
    (0..n).map(|i| c + polar(r, TAU * i as f64 / n as f64)).collect()
}

pub(super) fn faint_circle(b: &mut Built, c: DVec2, r: f64) {
    b.lines.push(faint(lift(&circle_pts(c, r, 720)), true));
}

pub(super) fn faint_seg(b: &mut Built, p: DVec2, q: DVec2) {
    b.lines.push(faint(lift(&[p, q]), false));
}

pub(super) fn accent_seg(b: &mut Built, p: DVec2, q: DVec2) {
    b.lines.push(accent(lift(&[p, q]), false));
}

/// A small amber ring marking a point (a focus, a centre).
pub(super) fn mark(b: &mut Built, p: DVec2, size: f64) {
    b.lines.push(accent(lift(&circle_pts(p, size, 48)), true));
}

/// An amber arc marking the angle at `v` from direction `d0` turning
/// counter-clockwise to direction `d1`.
pub(super) fn angle_arc(b: &mut Built, v: DVec2, d0: DVec2, d1: DVec2, r: f64) {
    let a0 = d0.to_angle();
    let mut s = d1.to_angle() - a0;
    while s < 0.0 {
        s += TAU;
    }
    let pts: Vec<DVec2> = (0..=64).map(|i| v + polar(r, a0 + s * i as f64 / 64.0)).collect();
    b.lines.push(accent(lift(&pts), false));
}

/// A right-angle mark at `v` between unit directions `d0` and `d1`.
pub(super) fn right_mark(b: &mut Built, v: DVec2, d0: DVec2, d1: DVec2, s: f64) {
    b.lines.push(accent(lift(&[v + d0 * s, v + (d0 + d1) * s, v + d1 * s]), false));
}

// ------------------------------------------------------------------- sampling

fn seg_dist(p: DVec2, a: DVec2, b: DVec2) -> f64 {
    let ab = b - a;
    let l2 = ab.length_squared();
    if l2 == 0.0 {
        return (p - a).length();
    }
    let t = ((p - a).dot(ab) / l2).clamp(0.0, 1.0);
    (p - (a + ab * t)).length()
}

/// Points along `f` on `[t0, t1]`, both ends included, split until every
/// chord lies within `tol` of the curve at its middle and quarter points.
pub(super) fn adapt(f: &dyn Fn(f64) -> DVec2, t0: f64, t1: f64, n0: usize, tol: f64) -> Vec<DVec2> {
    fn rec(f: &dyn Fn(f64) -> DVec2, a: f64, b: f64, pa: DVec2, pb: DVec2, tol: f64, depth: u32, out: &mut Vec<DVec2>) {
        let m = 0.5 * (a + b);
        let pm = f(m);
        let split = depth > 0 && out.len() < 120_000 && {
            let q1 = f(0.5 * (a + m));
            let q3 = f(0.5 * (m + b));
            seg_dist(pm, pa, pb).max(seg_dist(q1, pa, pb)).max(seg_dist(q3, pa, pb)) > tol
        };
        if split {
            rec(f, a, m, pa, pm, tol, depth - 1, out);
            rec(f, m, b, pm, pb, tol, depth - 1, out);
        } else {
            out.push(pb);
        }
    }
    let n0 = n0.max(1);
    let mut out = vec![f(t0)];
    let mut prev = out[0];
    for i in 0..n0 {
        let a = t0 + (t1 - t0) * i as f64 / n0 as f64;
        let b = t0 + (t1 - t0) * (i + 1) as f64 / n0 as f64;
        let pb = f(b);
        rec(f, a, b, prev, pb, tol, 14, &mut out);
        prev = pb;
    }
    out
}

// ---------------------------------------------------------------- quadrature

/// ∫ₐᵇ f by Gauss–Kronrod (7, 15), always splitting the interval with the
/// largest error estimate, to a relative tolerance near 1e-13 and at most
/// 4000 intervals. `kit::integrate` bisects every half until each meets its
/// share of the tolerance with no limit on work, which can take ~2⁴⁰ steps
/// when an integrand has a singular endpoint or rounding noise.
pub(super) fn quad(f: impl Fn(f64) -> f64, a: f64, b: f64) -> f64 {
    const XGK: [f64; 7] = [0.991_455_371_120_812_6, 0.949_107_912_342_758_5, 0.864_864_423_359_769_1, 0.741_531_185_599_394_4, 0.586_087_235_467_691_1, 0.405_845_151_377_397_2, 0.207_784_955_007_898_5];
    const WGK: [f64; 8] = [0.022_935_322_010_529_22, 0.063_092_092_629_978_55, 0.104_790_010_322_250_18, 0.140_653_259_715_525_92, 0.169_004_726_639_267_9, 0.190_350_578_064_785_4, 0.204_432_940_075_298_9, 0.209_482_141_084_727_83];
    const WG: [f64; 4] = [0.129_484_966_168_869_7, 0.279_705_391_489_276_7, 0.381_830_050_505_118_9, 0.417_959_183_673_469_4];
    // Returns the Kronrod value, the error estimate and ∫|f| (for a rounding floor).
    let gk = |a: f64, b: f64| -> (f64, f64, f64) {
        let c = 0.5 * (a + b);
        let h = 0.5 * (b - a);
        let fc = f(c);
        let mut k = fc * WGK[7];
        let mut g = fc * WG[3];
        let mut ka = fc.abs() * WGK[7];
        for j in 0..7 {
            let x = h * XGK[j];
            let (u, v) = (f(c - x), f(c + x));
            k += WGK[j] * (u + v);
            ka += WGK[j] * (u.abs() + v.abs());
            if j % 2 == 1 {
                g += WG[j / 2] * (u + v);
            }
        }
        (k * h, ((k - g) * h).abs(), (ka * h).abs())
    };
    if a == b {
        return 0.0;
    }
    let (r, e, ra) = gk(a, b);
    let mut parts = vec![(a, b, r, e)];
    let (mut total, mut err) = (r, e);
    // Below 1e-15 of ∫|f| the estimate is rounding noise, so splitting further cannot help.
    while parts.len() < 4000 && err > 1e-13 * total.abs() + 1e-15 * ra {
        let i = (0..parts.len()).max_by(|&x, &y| parts[x].3.total_cmp(&parts[y].3)).unwrap();
        let (x0, x1, r0, e0) = parts.swap_remove(i);
        let m = 0.5 * (x0 + x1);
        if m <= x0 || m >= x1 {
            parts.push((x0, x1, r0, 0.0));
            err -= e0;
            continue;
        }
        let (r1, e1, _) = gk(x0, m);
        let (r2, e2, _) = gk(m, x1);
        total += r1 + r2 - r0;
        err += e1 + e2 - e0;
        parts.push((x0, m, r1, e1));
        parts.push((m, x1, r2, e2));
    }
    // Re-add from the pieces to shed the running sum's rounding.
    parts.iter().map(|p| p.2).sum()
}

// ------------------------------------------------------------------- numbers

/// Γ(x) by Lanczos (g = 7, nine terms), with reflection below ½. Relative
/// error near 1e-15 for the arguments used here.
pub(super) fn gamma(x: f64) -> f64 {
    if x < 0.5 {
        return PI / ((PI * x).sin() * gamma(1.0 - x));
    }
    const G: f64 = 7.0;
    const C: [f64; 9] = [
        0.999_999_999_999_809_9,
        676.520_368_121_885_1,
        -1_259.139_216_722_402_8,
        771.323_428_777_653_1,
        -176.615_029_162_140_6,
        12.507_343_278_686_905,
        -0.138_571_095_265_720_12,
        9.984_369_578_019_572e-6,
        1.505_632_735_149_311_6e-7,
    ];
    let x = x - 1.0;
    let mut a = C[0];
    for (i, c) in C.iter().enumerate().skip(1) {
        a += c / (x + i as f64);
    }
    let t = x + G + 0.5;
    (TAU).sqrt() * t.powf(x + 0.5) * (-t).exp() * a
}

pub(super) fn gcd(a: u64, b: u64) -> u64 {
    if b == 0 {
        a
    } else {
        gcd(b, a % b)
    }
}

/// A number written briefly: up to `digits` significant figures, no trailing zeros.
pub(super) fn g(x: f64) -> String {
    gd(x, 10)
}

pub(super) fn gd(x: f64, digits: usize) -> String {
    if x == 0.0 {
        return "0".into();
    }
    if !x.is_finite() {
        return format!("{x}");
    }
    let mag = x.abs().log10().floor() as i32;
    if !(-5..=12).contains(&mag) {
        return format!("{:.*e}", digits.saturating_sub(1), x);
    }
    let dec = (digits as i32 - 1 - mag).max(0) as usize;
    let s = format!("{:.*}", dec, x);
    let s = if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s };
    if s == "-0" {
        "0".into()
    } else {
        s
    }
}

/// The exact decimal expansion of `num/den`: terminating, or with the
/// repeating block named.
pub(super) fn exact_decimal(num: u64, den: u64) -> String {
    let q = num / den;
    let mut r = num % den;
    if r == 0 {
        return format!("{q}");
    }
    let mut digits = String::new();
    let mut seen: Vec<(u64, usize)> = Vec::new();
    while r != 0 && digits.len() < 400 {
        if let Some(&(_, at)) = seen.iter().find(|(x, _)| *x == r) {
            let (head, rep) = digits.split_at(at);
            let shown: String = rep.chars().cycle().take(rep.len().clamp(12, 24)).collect();
            return if rep.len() <= 24 {
                format!("{q}.{head}{shown}… (the block {rep} repeats)")
            } else {
                format!("{q}.{head}{shown}… (repeats every {} digits)", rep.len())
            };
        }
        seen.push((r, digits.len()));
        r *= 10;
        digits.push(char::from(b'0' + (r / den) as u8));
        r %= den;
    }
    if r != 0 {
        return format!("{q}.{}… (repeats with a period over 400 digits)", &digits[..30]);
    }
    format!("{q}.{digits}")
}

/// 1 − sin x / x, by its series where subtracting would lose digits.
pub(super) fn one_minus_sinc(x: f64) -> f64 {
    if x.abs() < 0.1 {
        let x2 = x * x;
        x2 / 6.0 * (1.0 - x2 / 20.0 * (1.0 - x2 / 42.0 * (1.0 - x2 / 72.0 * (1.0 - x2 / 110.0))))
    } else {
        1.0 - x.sin() / x
    }
}

// ------------------------------------------------------------ regular polygons

/// Gauss–Wantzel: a regular n-gon can be drawn with compass and straightedge
/// exactly when n is a power of two times distinct Fermat primes.
pub(super) fn constructible(n: u64) -> bool {
    let mut m = n;
    while m % 2 == 0 {
        m /= 2;
    }
    for p in [3u64, 5, 17, 257, 65537] {
        if m % p == 0 {
            m /= p;
            if m % p == 0 {
                return false;
            }
        }
    }
    m == 1
}

/// Closed forms for side, apothem and area over R, R and R² (n with radicals).
fn regular_forms(n: u64) -> Option<(&'static str, &'static str, &'static str)> {
    Some(match n {
        3 => ("√3·R", "R/2", "(3√3/4)·R²"),
        4 => ("√2·R", "(√2/2)·R", "2R²"),
        5 => ("(√(10 − 2√5)/2)·R", "((1 + √5)/4)·R", "(5/8)·√(10 + 2√5)·R²"),
        6 => ("R", "(√3/2)·R", "(3√3/2)·R²"),
        8 => ("√(2 − √2)·R", "(√(2 + √2)/2)·R", "2√2·R²"),
        10 => ("((√5 − 1)/2)·R", "(√(10 + 2√5)/4)·R", "(5/4)·√(10 − 2√5)·R²"),
        12 => ("((√6 − √2)/2)·R", "((√6 + √2)/4)·R", "3R²"),
        _ => return None,
    })
}

fn polygon_params() -> Vec<Param> {
    vec![
        Param::num("r", "Circumradius", 0.5, 3.0, 0.01, 1.5),
        Param::num("zoom", "Zoom", 1.0, 1e7, 0.001, 1.0).log(),
        Param::num("stretch", "Radial stretch", 1.0, 1e6, 0.001, 1.0).log(),
        Param::num("at", "Where to look (turns)", 0.0, 1.0, 1e-6, 0.0),
        Param::choice("look", "Look at", &["A corner", "The middle of an edge"], 0),
    ]
}

/// Clip the segment `a b` to the box; the parameter range kept, if any.
fn clip_seg(a: DVec2, b: DVec2, lo: DVec2, hi: DVec2) -> Option<(f64, f64)> {
    let d = b - a;
    let (mut t0, mut t1) = (0.0f64, 1.0f64);
    for (p, q) in [(-d.x, a.x - lo.x), (d.x, hi.x - a.x), (-d.y, a.y - lo.y), (d.y, hi.y - a.y)] {
        if p == 0.0 {
            if q < 0.0 {
                return None;
            }
        } else {
            let r = q / p;
            if p < 0.0 {
                t0 = t0.max(r);
            } else {
                t1 = t1.min(r);
            }
        }
    }
    (t0 <= t1).then_some((t0, t1))
}

/// The parts of a polyline inside the box.
pub(super) fn clip_polyline(pts: &[DVec2], closed: bool, lo: DVec2, hi: DVec2) -> Vec<Vec<DVec2>> {
    let n = pts.len();
    if n < 2 {
        return Vec::new();
    }
    let segs = if closed { n } else { n - 1 };
    let mut runs = Vec::new();
    let mut cur: Vec<DVec2> = Vec::new();
    for i in 0..segs {
        let (a, b) = (pts[i], pts[(i + 1) % n]);
        match clip_seg(a, b, lo, hi) {
            Some((t0, t1)) => {
                if t0 > 0.0 || cur.is_empty() {
                    if cur.len() >= 2 {
                        runs.push(std::mem::take(&mut cur));
                    }
                    cur.clear();
                    cur.push(a.lerp(b, t0));
                }
                cur.push(a.lerp(b, t1));
                if t1 < 1.0 {
                    runs.push(std::mem::take(&mut cur));
                }
            }
            None => {
                if cur.len() >= 2 {
                    runs.push(std::mem::take(&mut cur));
                }
                cur.clear();
            }
        }
    }
    if cur.len() >= 2 {
        runs.push(cur);
    }
    runs
}

/// A convex (or any) polygon cut to the box, Sutherland–Hodgman.
fn clip_poly(poly: &[DVec2], lo: DVec2, hi: DVec2) -> Vec<DVec2> {
    let mut out = poly.to_vec();
    for k in 0..4 {
        let inside = |p: DVec2| match k {
            0 => p.x >= lo.x,
            1 => p.x <= hi.x,
            2 => p.y >= lo.y,
            _ => p.y <= hi.y,
        };
        let cut = |a: DVec2, b: DVec2| {
            let t = match k {
                0 => (lo.x - a.x) / (b.x - a.x),
                1 => (hi.x - a.x) / (b.x - a.x),
                2 => (lo.y - a.y) / (b.y - a.y),
                _ => (hi.y - a.y) / (b.y - a.y),
            };
            a.lerp(b, t)
        };
        let inp = std::mem::take(&mut out);
        if inp.is_empty() {
            break;
        }
        for i in 0..inp.len() {
            let (a, b) = (inp[i], inp[(i + 1) % inp.len()]);
            match (inside(a), inside(b)) {
                (true, true) => out.push(b),
                (true, false) => out.push(cut(a, b)),
                (false, true) => {
                    out.push(cut(a, b));
                    out.push(b);
                }
                _ => {}
            }
        }
    }
    out
}

/// A regular n-gon seen through a window: the focus (a corner or an edge
/// middle) keeps its place and everything else is magnified about it by
/// `zoom` along the edge and `zoom × stretch` toward the centre. Every
/// position is computed from differences taken in closed form, so nothing
/// cancels however large n or the zoom.
pub(super) fn regular(p: &P, n: u64) -> Built {
    let mut b = Built::new(Kind::Flat);
    let n = n.max(3);
    let nf = n as f64;
    let r = p.f("r");
    let zt = p.f("zoom");
    let st = p.f("stretch");
    let zr = zt * st;
    let zmax = zt.max(zr);
    let corner = p.u("look") == 0;
    let c = if corner { 0.0 } else { 1.0 };
    let j0 = ((p.f("at") * nf).round() as u64) % n;
    // Angle from the focus direction to the nearest vertex, and the focus radius.
    let gam = c * PI / nf;
    let rho_f = r * gam.cos();
    let beta = FRAC_PI_2 + TAU * j0 as f64 / nf + gam;
    let rhat = polar(1.0, beta);
    let that = DVec2::new(-rhat.y, rhat.x);
    let fq = rhat * rho_f;
    // View coordinates (along the edge, toward the outside) of the point at
    // angle φ on the circumcircle, measured from the focus direction.
    let local = |phi: f64| DVec2::new(zt * r * phi.sin(), -zr * 2.0 * r * (0.5 * (phi + gam)).sin() * (0.5 * (phi - gam)).sin());
    let to_q = |l: DVec2| fq + that * l.x + rhat * l.y;
    let h = 1.1 * r;
    let vc = -rho_f / zt;
    let (lo, hi) = (DVec2::new(-h, vc - h), DVec2::new(h, vc + h));
    let inside = |q: DVec2| q.x >= lo.x && q.x <= hi.x && q.y >= lo.y && q.y <= hi.y;
    // Which vertices can matter. The window is a box in the (edge, outward)
    // frame, so its point nearest the centre is at radial distance y_min; once
    // R·cos Φ ≤ y_min the chord closing the chain at ±Φ lies beyond the window.
    let u = (r - rho_f + rho_f / (zt * zr) + h / zr) / r;
    let jj: u64 = if u >= 2.0 { n } else { (2.0 * (0.5 * u).sqrt().asin() * nf / TAU).ceil() as u64 + 2 };
    let whole = 2 * jj + 2 >= n;
    // Draw at most MAX_DRAWN vertices: past that the chords are far below a
    // pixel and the renderer only piles up line caps. Fewer still where 1e-9
    // in view is already met.
    const MAX_DRAWN: u64 = 8192;
    let m_fine = ((2.0 * nf / PI) * (1e-9 / (2.0 * r * zmax)).sqrt().min(1.0).asin()).floor().max(1.0) as u64;
    let mut idx: Vec<i64> = Vec::new();
    let step_max: u64;
    if whole {
        // Evenly round the whole polygon.
        let keep = n.min(MAX_DRAWN).min(n.div_ceil(m_fine)).max(3);
        idx.extend((0..keep).map(|i| -((n / 2) as i64) + ((i as u128 * n as u128) / keep as u128) as i64));
        step_max = n.div_ceil(keep);
    } else {
        let span = 2 * jj + 2;
        let m = m_fine.max(span.div_ceil(MAX_DRAWN));
        let (jlo, jhi) = (-(jj as i64) - c as i64, jj as i64);
        let mi = m as i64;
        if jlo.rem_euclid(mi) != 0 {
            idx.push(jlo);
        }
        let mut k = jlo.div_euclid(mi) * mi;
        if k < jlo {
            k += mi;
        }
        while k <= jhi {
            idx.push(k);
            k += mi;
        }
        if jhi.rem_euclid(mi) != 0 {
            idx.push(jhi);
        }
        step_max = m;
    }
    let omitted = if step_max > 1 { 2.0 * r * (PI * step_max as f64 / (2.0 * nf)).sin().powi(2) * zmax } else { 0.0 };
    let phi = |j: i64| (2.0 * j as f64 + c) * PI / nf;
    let verts: Vec<DVec2> = idx.iter().map(|&j| local(phi(j))).collect();
    let all_in = whole && verts.iter().all(|q| inside(*q));

    // Fill: a fan from the centre when the whole polygon is in view, else the
    // polygon (or the chain closed by its chord) cut to the window, a convex
    // piece fanned from the mean of its corners.
    let (ring, hub) = if all_in {
        (verts.clone(), DVec2::new(0.0, -zr * rho_f))
    } else {
        let cut = clip_poly(&verts, lo, hi);
        let mean = cut.iter().copied().sum::<DVec2>() / cut.len().max(1) as f64;
        (cut, mean)
    };
    if ring.len() >= 3 {
        let mut qs: Vec<DVec2> = ring.iter().map(|q| to_q(*q)).collect();
        // The view frame (along the edge, outward) is left-handed: restore the turn.
        if kit::polygon_area(&qs) < 0.0 {
            qs.reverse();
        }
        let base = b.mesh.pos.len() as u32;
        b.mesh.vertex_n(to_q(hub).extend(0.0), DVec3::Z);
        for q in &qs {
            b.mesh.vertex_n(q.extend(0.0), DVec3::Z);
        }
        let k = qs.len() as u32;
        for i in 0..k {
            b.mesh.tri(base, base + 1 + i, base + 1 + (i + 1) % k);
        }
    }
    // Outline.
    if all_in {
        b.lines.push(ink(verts.iter().map(|q| to_q(*q).extend(0.0)).collect(), true));
    } else {
        for run in clip_polyline(&verts, whole, lo, hi) {
            b.lines.push(ink(run.iter().map(|q| to_q(*q).extend(0.0)).collect(), false));
        }
    }
    // The circumcircle, faint, sampled finely enough for this magnification.
    let big_phi = if whole { PI } else { phi(jj as i64).min(PI) };
    let step = (8.0 * 1e-4 / (r * zmax)).sqrt();
    let ns = ((1024.0 * big_phi / PI).max(2.0 * big_phi / step).ceil() as usize).clamp(64, 4096);
    let circ: Vec<DVec2> = (0..=ns).map(|i| local(-big_phi + 2.0 * big_phi * i as f64 / ns as f64)).collect();
    for run in clip_polyline(&circ, false, lo, hi) {
        b.lines.push(faint(run.iter().map(|q| to_q(*q).extend(0.0)).collect(), false));
    }
    // The gap between an edge middle and the circle, faint.
    let (gm, gc) = if corner { ((local(0.0) + local(TAU / nf)) * 0.5, local(PI / nf)) } else { (DVec2::ZERO, local(0.0)) };
    for run in clip_polyline(&[gm, gc], false, lo, hi) {
        b.lines.push(faint(run.iter().map(|q| to_q(*q).extend(0.0)).collect(), false));
    }
    // The corner angle, amber.
    let (ep, em) = (local(TAU / nf), local(-TAU / nf));
    if corner {
        let ra = (0.25 * h).min(0.45 * ep.length().min(em.length()));
        let a0 = ep.to_angle();
        let mut s = em.to_angle() - a0;
        while s > 0.0 {
            s -= TAU;
        }
        let pts: Vec<DVec3> = (0..=64).map(|i| to_q(polar(ra, a0 + s * i as f64 / 64.0)).extend(0.0)).collect();
        b.lines.push(accent(pts, false));
    }
    let shown: Vec<DVec2> = verts.iter().copied().filter(|q| inside(*q)).collect();
    if shown.len() <= 64 {
        b.points = shown.iter().map(|q| to_q(*q).extend(0.0)).collect();
    }
    let corners = [lo, hi, DVec2::new(lo.x, hi.y), DVec2::new(hi.x, lo.y)].map(to_q);
    let (mut blo, mut bhi) = (corners[0], corners[0]);
    for q in corners {
        blo = blo.min(q);
        bhi = bhi.max(q);
    }
    b.frame_box = Some((blo.extend(0.0), bhi.extend(0.0)));

    // Facts, all from closed forms.
    let side = 2.0 * r * (PI / nf).sin();
    let apothem = r * (PI / nf).cos();
    let area = 0.5 * nf * r * r * (TAU / nf).sin();
    let gap = 2.0 * r * (PI / (2.0 * nf)).sin().powi(2);
    let forms = regular_forms(n);
    let num = 180 * (n - 2);
    let g0 = gcd(num, n);
    let g1 = gcd(360, n);
    b.fact(Fact::count("Sides", n as i64));
    b.fact(Fact::deg("Interior angle", PI * (nf - 2.0) / nf).exact(&format!("(n − 2)·180°/n = {}°", exact_decimal(num / g0, n / g0))));
    b.fact(Fact::deg("Exterior angle", TAU / nf).exact(&format!("360°/n = {}°", exact_decimal(360 / g1, n / g1))));
    b.fact(Fact::len("Circumradius R", r));
    b.fact(Fact::len("Side", side).exact(forms.map_or("2R·sin(π/n)", |f| f.0)));
    b.fact(Fact::len("Apothem (inradius)", apothem).exact(forms.map_or("R·cos(π/n)", |f| f.1)));
    b.fact(Fact::len("Perimeter", nf * side).exact("2nR·sin(π/n)"));
    b.fact(Fact::area("Area", area).exact(forms.map_or("½·n·R²·sin(2π/n)", |f| f.2)));
    b.fact(Fact::len("Circumradius minus apothem", gap).exact("R(1 − cos(π/n)) = 2R·sin²(π/2n)"));
    b.fact(Fact::area("Circle area minus polygon area", PI * r * r * one_minus_sinc(TAU / nf)).exact("πR²(1 − sin x/x), x = 2π/n"));
    b.fact(Fact::len("Circumference minus perimeter", TAU * r * one_minus_sinc(PI / nf)).exact("2πR(1 − sin y/y), y = π/n"));
    b.fact(Fact::text(
        "Compass and straightedge",
        if constructible(n) { "constructible: n is a power of 2 times distinct Fermat primes" } else { "not constructible (Gauss–Wantzel)" },
    ));
    b.fact(Fact::num("Zoom", zt));
    if st > 1.0 {
        b.fact(Fact::num("Radial stretch", st));
        let ang = (ep.dot(em) / (ep.length() * em.length())).clamp(-1.0, 1.0).acos();
        if corner {
            b.fact(Fact::deg("Corner angle as drawn (stretched)", ang));
        }
    }
    let side_view = (local(TAU / nf) - local(0.0)).length();
    b.fact(Fact::len("Side as drawn", side_view));
    b.fact(Fact::len("Gap at an edge middle, as drawn", (gc - gm).length()));
    b.fact(Fact::count("Vertices drawn", idx.len() as i64));
    if step_max > 1 {
        b.note(&format!(
            "{} of the {n} vertices are drawn, evenly spaced. Every vertex left out lies within {} units of the drawn outline, far below a pixel (about 0.003 units).",
            idx.len(),
            gd(omitted.max(1e-30), 2)
        ));
    }
    let px = 3.0 / 950.0;
    if gap * zr < px {
        // With one side filling the window the gap is (gap/side)·2h, the same at any uniform zoom.
        if gap / side * 2.0 * h > 3.0 * px {
            b.note("Here the edges and the circle are closer than a pixel. Zoom in on a corner and they part: the straight edges leave the circle.");
        } else {
            b.note("Here the edges and the circle are closer than a pixel. The gap is about π/4n of a side however far you zoom, too small to see here; raise Radial stretch to see the straight edges pull away from the circle.");
        }
    }
    if st > 1.0 {
        b.note("Radial stretch magnifies only the direction toward the centre. It is an affine map, so straight edges stay straight and the circle stays curved; drawn angles are exaggerated, and the facts give the true ones.");
    }
    b
}

macro_rules! polygon_specs {
    ($( ($id:literal, $name:literal, $n:literal, $aka:expr, $about:literal) ),* $(,)?) => {
        vec![ $( spec($id, $name, POLYGONS, &[], $aka, $about, polygon_params(), |p| regular(p, $n)) ),* ]
    };
}

fn polygon_specs() -> Vec<Spec> {
    let mut v = polygon_specs![
        ("pentagon", "Pentagon", 5, &["regular pentagon", "5-gon"], "A regular polygon with five equal sides and five angles of 108°. Its diagonals meet in the golden ratio."),
        ("hexagon", "Hexagon", 6, &["regular hexagon", "6-gon"], "A regular polygon with six sides and angles of 120°. Its side equals its circumradius; it tiles the plane."),
        ("heptagon", "Heptagon", 7, &["septagon", "regular heptagon", "7-gon"], "A regular polygon with seven sides and angles of 900/7°. It is the smallest regular polygon that cannot be drawn with compass and straightedge."),
        ("octagon", "Octagon", 8, &["regular octagon", "8-gon"], "A regular polygon with eight sides and angles of 135°, the shape of a stop sign."),
        ("nonagon", "Nonagon", 9, &["enneagon", "9-gon"], "A regular polygon with nine sides and angles of 140°. It cannot be drawn with compass and straightedge."),
        ("decagon", "Decagon", 10, &["10-gon"], "A regular polygon with ten sides and angles of 144°. Its side is the circumradius divided by the golden ratio."),
        ("hendecagon", "Hendecagon", 11, &["undecagon", "11-gon"], "A regular polygon with eleven sides and angles of 1620/11°."),
        ("dodecagon", "Dodecagon", 12, &["12-gon"], "A regular polygon with twelve sides and angles of 150°. Its area is exactly 3R²."),
        ("tridecagon", "Tridecagon", 13, &["triskaidecagon", "13-gon"], "A regular polygon with thirteen sides and angles of 1980/13°."),
        ("tetradecagon", "Tetradecagon", 14, &["tetrakaidecagon", "14-gon"], "A regular polygon with fourteen sides and angles of 1080/7°."),
        ("pentadecagon", "Pentadecagon", 15, &["pentakaidecagon", "15-gon"], "A regular polygon with fifteen sides and angles of 156°. It can be drawn with compass and straightedge, since 15 = 3 × 5."),
        ("hexadecagon", "Hexadecagon", 16, &["hexakaidecagon", "16-gon"], "A regular polygon with sixteen sides and angles of 157.5°."),
        ("heptadecagon", "Heptadecagon", 17, &["heptakaidecagon", "17-gon"], "A regular polygon with seventeen sides. Gauss proved in 1796 that it can be drawn with compass and straightedge, because 17 is a Fermat prime."),
        ("octadecagon", "Octadecagon", 18, &["octakaidecagon", "18-gon"], "A regular polygon with eighteen sides and angles of 160°."),
        ("enneadecagon", "Enneadecagon", 19, &["nonadecagon", "enneakaidecagon", "19-gon"], "A regular polygon with nineteen sides and angles of 3060/19°."),
        ("icosagon", "Icosagon", 20, &["20-gon"], "A regular polygon with twenty sides and angles of 162°."),
        ("triacontagon", "Triacontagon", 30, &["30-gon"], "A regular polygon with thirty sides and angles of 168°."),
        ("tetracontagon", "Tetracontagon", 40, &["tessaracontagon", "40-gon"], "A regular polygon with forty sides and angles of 171°."),
        ("pentacontagon", "Pentacontagon", 50, &["50-gon"], "A regular polygon with fifty sides and angles of 172.8°."),
        ("hectogon", "Hectogon", 100, &["hecatontagon", "100-gon"], "A regular polygon with one hundred sides and angles of 176.4°."),
        ("chiliagon", "Chiliagon", 1000, &["1000-gon"], "A regular polygon with 1,000 sides and angles of 179.64°. Descartes used it to separate what the mind understands from what it can picture."),
        ("myriagon", "Myriagon", 10000, &["10000-gon"], "A regular polygon with 10,000 sides and angles of 179.964°. Zoom in on a corner to see two straight edges leave the circle."),
        ("megagon", "Megagon", 1000000, &["1000000-gon"], "A regular polygon with 1,000,000 sides. Each corner turns by only 0.00036°; zoom and stretch toward the centre to see one corner and its straight edges."),
    ];
    let mut params = vec![Param::int("n", "Sides", 3, 1_000_000, 7).log()];
    params.extend(polygon_params());
    v.push(spec(
        "regular-polygon",
        "Regular polygon",
        POLYGONS,
        &[],
        &["n-gon", "regular n-gon"],
        "Any regular polygon from a triangle to a million sides, with exact angles, lengths and its distance from the circumscribed circle.",
        params,
        |p| regular(p, p.u("n") as u64),
    ));
    v.push(spec(
        "apeirogon",
        "Apeirogon",
        POLYGONS,
        &[],
        &["regular apeirogon", "infinigon"],
        "A polygon with infinitely many sides. In the hyperbolic plane it bounds a region: its vertices lie on a horocycle and one parabolic motion carries each vertex to the next.",
        vec![
            Param::choice("model", "Plane", &["Hyperbolic plane (Poincaré disk)", "Euclidean plane"], 0),
            Param::num("len", "Edge length ℓ", 0.05, 4.0, 0.01, 1.0),
            Param::num("walk", "Walk t", -3.0, 3.0, 0.01, 0.0),
        ],
        apeirogon,
    ));
    v
}

// ----------------------------------------------------------------- apeirogon

/// Interior angle of the regular hyperbolic apeirogon with edge length ℓ.
/// In the upper half-plane its vertices are kτ + i with τ = 2 sinh(ℓ/2); the
/// edge geodesics meet at i making 2·atan(τ/2) with the horizontal, so the
/// angle is π − 2·atan(sinh(ℓ/2)) = 2·arccos(tanh(ℓ/2)).
pub(super) fn apeirogon_angle(l: f64) -> f64 {
    2.0 * (0.5 * l).tanh().acos()
}

/// The vertex x + i of the upper half-plane in the unit disk (Cayley map,
/// turned so the fixed ideal point is at the top).
fn uhp_to_disk(x: f64, y: f64) -> DVec2 {
    let den = x * x + (y + 1.0) * (y + 1.0);
    DVec2::new(2.0 * x / den, (x * x + y * y - 1.0) / den)
}

/// Edge from vertex x0 + i to x1 + i: a geodesic, the circle (centre, radius)
/// in the unit disk orthogonal to the boundary, or None when it is a diameter.
fn geodesic(x0: f64, x1: f64) -> Option<(DVec2, f64)> {
    let mid = 0.5 * (x0 + x1);
    let rho = (0.25 * (x1 - x0) * (x1 - x0) + 1.0).sqrt();
    let e1 = uhp_to_disk(mid - rho, 0.0);
    let e2 = uhp_to_disk(mid + rho, 0.0);
    let m = e1 + e2;
    let half = 0.5 * m.length();
    if half < 1e-6 {
        return None;
    }
    let cen = m / m.length() / half;
    let rad = (1.0 - half * half).sqrt() / half;
    Some((cen, rad))
}

pub(super) struct Apeirogon {
    pub verts: Vec<DVec2>,
    pub xs: Vec<f64>,
    /// Index of the vertex nearest the centre.
    pub mid: usize,
}

/// Vertices in the unit disk, outward both ways until neighbours are closer than `stop`.
pub(super) fn apeirogon_verts(l: f64, t: f64, stop: f64) -> Apeirogon {
    let tau = 2.0 * (0.5 * l).sinh();
    let k0 = (-t).round() as i64;
    let at = |k: i64| (k as f64 + t) * tau;
    let mut fwd = vec![k0];
    while fwd.len() < 200_000 {
        let k = *fwd.last().unwrap();
        if (uhp_to_disk(at(k + 1), 1.0) - uhp_to_disk(at(k), 1.0)).length() < stop {
            fwd.push(k + 1);
            break;
        }
        fwd.push(k + 1);
    }
    let mut back = vec![];
    let mut k = k0;
    while back.len() < 200_000 {
        let near = (uhp_to_disk(at(k - 1), 1.0) - uhp_to_disk(at(k), 1.0)).length() < stop;
        k -= 1;
        back.push(k);
        if near {
            break;
        }
    }
    back.reverse();
    let mid = back.len();
    let ks: Vec<i64> = back.into_iter().chain(fwd).collect();
    let xs: Vec<f64> = ks.iter().map(|&k| at(k)).collect();
    Apeirogon { verts: xs.iter().map(|&x| uhp_to_disk(x, 1.0)).collect(), xs, mid }
}

/// Unit tangent at `w` along the edge toward `to`.
pub(super) fn edge_tangent(w: DVec2, to: DVec2, x0: f64, x1: f64) -> DVec2 {
    match geodesic(x0, x1) {
        None => (to - w).normalize(),
        Some((c, _)) => {
            let t = (w - c).perp().normalize();
            if t.dot(to - w) >= 0.0 {
                t
            } else {
                -t
            }
        }
    }
}

fn apeirogon(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let l = p.f("len");
    let t = p.f("walk");
    let rd = 1.5;
    if p.u("model") == 1 {
        // A straight line cut into equal steps: interior angles of 180°.
        let w = 2.0;
        b.lines.push(ink(vec![DVec3::new(-w, 0.0, 0.0), DVec3::new(w, 0.0, 0.0)], false));
        let k0 = ((-w / l) - t).floor() as i64;
        let k1 = ((w / l) - t).ceil() as i64;
        for k in k0..=k1 {
            let x = (k as f64 + t) * l;
            if x.abs() <= w {
                b.points.push(DVec3::new(x, 0.0, 0.0));
            }
        }
        let x = ((-t).round() + t) * l;
        if x.abs() < w {
            angle_arc(&mut b, DVec2::new(x, 0.0), DVec2::X, -DVec2::X, 0.3 * l.min(1.0));
        }
        b.frame_box = Some((DVec3::new(-w, -0.6, 0.0), DVec3::new(w, 0.6, 0.0)));
        b.fact(Fact::text("Sides", "infinitely many (countable)"));
        b.fact(Fact::len("Edge length", l));
        b.fact(Fact::deg("Interior angle", PI).exact("180°"));
        b.fact(Fact::text("Sum of interior angles", "diverges"));
        b.fact(Fact::text("Region enclosed", "none: the vertices lie on one straight line"));
        b.note("In the Euclidean plane a regular apeirogon is a line divided into equal steps. The walk slides every vertex along by t steps; at whole t the picture is the same.");
        return b;
    }
    let tau = 2.0 * (0.5 * l).sinh();
    let ap = apeirogon_verts(l, t, 1e-4);
    let n = ap.verts.len();
    // Each edge is the image of an upper half-plane semicircle centred on the
    // real axis, so points sampled on it lie exactly on the geodesic arc. The
    // edges form one ink path (so it draws in as one stroke), with no
    // zero-length steps.
    let mut bottom: Vec<(f64, f64)> = Vec::new();
    let mut path: Vec<DVec2> = Vec::new();
    for i in 0..n - 1 {
        let (x0, x1) = (ap.xs[i], ap.xs[i + 1]);
        let (c, rho) = (0.5 * (x0 + x1), (0.25 * (x1 - x0) * (x1 - x0) + 1.0).sqrt());
        let (t0, t1) = (1f64.atan2(x0 - c), 1f64.atan2(x1 - c));
        let k = ((ap.verts[i + 1] - ap.verts[i]).length() * rd / 0.003).ceil().clamp(1.0, 1024.0) as usize;
        let seg: Vec<(f64, f64)> = (0..=k)
            .map(|j| {
                let a = t0 + (t1 - t0) * j as f64 / k as f64;
                (c + rho * a.cos(), rho * a.sin())
            })
            .collect();
        for &(x, y) in &seg {
            let w = uhp_to_disk(x, y) * rd;
            if path.last().is_none_or(|q| (w - *q).length() > 1e-6) {
                path.push(w);
            }
        }
        bottom.extend_from_slice(&seg[..k]);
    }
    b.lines.push(ink(lift(&path), false));
    bottom.push((ap.xs[n - 1], 1.0));
    // Fill: in the upper half-plane the region is everything above the
    // scallops. Grid it there and map the grid: columns at the edge samples,
    // continued along the horocycle y = 1 out to |x| = 1e7; four rows from each
    // scallop up to a flat row above them all (every edge rises to the same
    // height ρ), then rows growing by at most 2.2× up to y = 1e7. A straight
    // triangle stays the right way round under the map while its circumcircle
    // keeps clear of z = −i, which these proportions ensure. The bottom row is
    // the edge samples, so the fill ends exactly on the arcs; what is left
    // out lies within 2e-7 of the ideal point.
    let far = 1e7f64;
    let (xa, xb) = (bottom[0].0, bottom[bottom.len() - 1].0);
    let ext = 40;
    let mut cols: Vec<(f64, f64)> = (1..=ext).rev().map(|j| (xa.min(-1.0) * (far / xa.abs().max(1.0)).powf(j as f64 / ext as f64), 1.0)).collect();
    cols.extend_from_slice(&bottom);
    cols.extend((1..=ext).map(|j| (xb.max(1.0) * (far / xb.abs().max(1.0)).powf(j as f64 / ext as f64), 1.0)));
    let y1 = (0.25 * tau * tau + 1.0).sqrt() + 0.25;
    let sub = 4;
    let jn = (((far + 1.0) / (y1 + 1.0)).ln() / 2.2f64.ln()).ceil() as i32;
    let q = ((far + 1.0) / (y1 + 1.0)).powf(1.0 / jn as f64);
    let rows = sub + jn as usize;
    let base = b.mesh.pos.len() as u32;
    for &(x, s0) in &cols {
        for r in 0..=rows {
            let y = if r <= sub { s0 + (y1 - s0) * r as f64 / sub as f64 } else { (y1 + 1.0) * q.powi((r - sub) as i32) - 1.0 };
            b.mesh.vertex_n((uhp_to_disk(x, y) * rd).extend(0.0), DVec3::Z);
        }
    }
    let at = |i: usize, j: usize| base + (i * (rows + 1) + j) as u32;
    for i in 0..cols.len() - 1 {
        for j in 0..rows {
            b.mesh.quad(at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1));
        }
    }
    faint_circle(&mut b, DVec2::ZERO, rd);
    faint_circle(&mut b, DVec2::new(0.0, 0.5 * rd), 0.5 * rd);
    // The interior angle at the vertex nearest the centre.
    let i = ap.mid;
    let w = ap.verts[i];
    let ta = edge_tangent(w, ap.verts[i + 1], ap.xs[i], ap.xs[i + 1]);
    let tb = edge_tangent(w, ap.verts[i - 1], ap.xs[i - 1], ap.xs[i]);
    let ra = 0.35 * rd * (ap.verts[i + 1] - w).length().min((ap.verts[i - 1] - w).length()).min(0.4);
    let (d0, d1) = if ta.perp_dot(tb) >= 0.0 { (ta, tb) } else { (tb, ta) };
    angle_arc(&mut b, w * rd, d0, d1, ra);
    // Vertices as points, outward from the centre until neighbours are closer than about half a pixel.
    let mut shown = vec![ap.verts[ap.mid]];
    for dir in [1i64, -1] {
        let mut prev = ap.verts[ap.mid];
        let mut i = ap.mid as i64 + dir;
        while i >= 0 && (i as usize) < n {
            let v = ap.verts[i as usize];
            if (v - prev).length() * rd < 1.5e-3 {
                break;
            }
            shown.push(v);
            prev = v;
            i += dir;
        }
    }
    b.points = shown.iter().map(|v| (*v * rd).extend(0.0)).collect();
    let theta = apeirogon_angle(l);
    b.fact(Fact::text("Sides", "infinitely many (countable)"));
    b.fact(Fact::len("Edge length ℓ (hyperbolic)", l));
    b.fact(Fact::deg("Interior angle", theta).exact("2·arccos(tanh(ℓ/2)) = π − 2·arctan(sinh(ℓ/2))"));
    b.fact(Fact::deg("Turn at each vertex", PI - theta).exact("2·arctan(sinh(ℓ/2))"));
    b.fact(Fact::text("Sum of interior angles", "diverges: infinitely many angles, all equal"));
    b.fact(Fact::len("Horocycle arc between neighbours", tau).exact("2·sinh(ℓ/2)"));
    b.fact(Fact::text("Symmetry carrying each vertex to the next", "parabolic: z ↦ z + 2·sinh(ℓ/2) in the upper half-plane, fixing one ideal point"));
    b.fact(Fact::text("Area enclosed", "infinite"));
    b.fact(Fact::num("Walk t", t));
    b.fact(Fact::count("Vertices drawn", n as i64));
    b.note("Drawn in the Poincaré disk. Vertices are shown both ways until neighbours are closer than 1/10,000 of the disk radius; the rest crowd into the ideal point at the top, all within a pixel of it.");
    b.note("The walk moves every vertex t steps along the horocycle. At whole t the picture is the same: there is no first or last vertex.");
    b
}


// ------------------------------------------------------------ everyday shapes

fn everyday_specs() -> Vec<Spec> {
    let r15 = || vec![Param::num("r", "Radius", 0.2, 2.5, 0.01, 1.5)];
    vec![
        spec("circle", "Circle", EVERYDAY, &[CURVED], &["disc", "disk"], "Every point at one distance, the radius, from the centre. Of all shapes with a given perimeter it encloses the most area.", r15(), circle),
        spec(
            "oval",
            "Oval",
            EVERYDAY,
            &[CURVED],
            &["four-centre oval", "draughtsman's oval"],
            "A draughtsman's oval: four circular arcs that meet with a common tangent. Its area and perimeter are exact; it is close to an ellipse but not one.",
            vec![Param::num("len", "Length", 2.0, 4.0, 0.01, 3.2), Param::num("wid", "Width", 1.0, 3.0, 0.01, 2.0), Param::num("end", "End roundness", 0.2, 0.95, 0.01, 0.6)],
            oval,
        ),
        spec("semicircle", "Semicircle", EVERYDAY, &[CURVED], &["half circle", "half disc"], "Half a disc, cut along a diameter. Its centroid sits 4r/3π above the diameter.", r15(), semicircle),
        spec("square", "Square", EVERYDAY, &[QUADS], &["regular quadrilateral"], "Four equal sides and four right angles. Its diagonal is the side times √2.", vec![Param::num("s", "Side", 0.5, 3.5, 0.01, 2.5)], square),
        spec(
            "rectangle",
            "Rectangle",
            EVERYDAY,
            &[QUADS],
            &["oblong"],
            "Four right angles, opposite sides equal. Its diagonals are equal and bisect each other.",
            vec![Param::num("w", "Width", 0.5, 4.0, 0.01, 3.2), Param::num("h", "Height", 0.5, 4.0, 0.01, 2.0)],
            rectangle,
        ),
        spec(
            "diamond",
            "Diamond",
            EVERYDAY,
            &[QUADS],
            &["rhombus on its point"],
            "A rhombus standing on a corner, taller than it is wide, as on playing cards. Its area is half the product of its diagonals.",
            vec![Param::num("w", "Width", 0.5, 3.5, 0.01, 2.0), Param::num("h", "Height", 0.5, 4.0, 0.01, 3.0)],
            diamond,
        ),
        spec(
            "star",
            "Star",
            EVERYDAY,
            &[STARS],
            &["five-pointed star"],
            "A star outline with points on an outer circle and notches on an inner circle. With five points and inner radius R·(3 − √5)/2 it is the pentagram's outline.",
            vec![
                Param::int("n", "Points", 3, 24, 5),
                Param::num("r", "Outer radius", 0.5, 2.5, 0.01, 1.6),
                Param::num("k", "Inner radius ÷ outer", 0.1, 0.95, 0.001, 0.381_966),
            ],
            star,
        ),
        spec(
            "heart",
            "Heart",
            EVERYDAY,
            &[],
            &["love heart"],
            "Built from a square on its corner with a half circle on each upper side (area exactly s²(1 + π/4)), or as the parametric heart x = 16 sin³t, y = 13 cos t − 5 cos 2t − 2 cos 3t − cos 4t, whose area is exactly 180π in its own units.",
            vec![Param::choice("style", "Style", &["Square and two half circles", "Parametric curve"], 0), Param::num("s", "Size", 0.5, 3.0, 0.01, 1.8)],
            heart,
        ),
        spec(
            "crescent",
            "Crescent",
            EVERYDAY,
            &[CURVED],
            &["crescent moon"],
            "A disc with an overlapping disc taken away, bounded by two circular arcs. Its area is πR² minus the lens the two discs share.",
            vec![Param::num("r", "Outer radius", 0.5, 2.0, 0.01, 1.5), Param::num("r2", "Cut radius", 0.3, 2.0, 0.01, 1.3), Param::num("d", "Offset", 0.05, 2.5, 0.01, 0.7)],
            crescent,
        ),
        spec(
            "cross",
            "Cross",
            EVERYDAY,
            &[SYMBOLS],
            &["plus sign", "saltire"],
            "Two equal bars crossing at right angles, upright (+) or turned 45° (×). Its perimeter is exactly four times the span.",
            vec![Param::num("l", "Span", 1.0, 4.0, 0.01, 3.0), Param::num("t", "Bar width", 0.1, 1.5, 0.01, 0.9), Param::choice("turn", "Orientation", &["Upright (+)", "Diagonal (×)"], 0)],
            cross,
        ),
        spec(
            "arrow",
            "Arrow",
            EVERYDAY,
            &[SYMBOLS],
            &["block arrow"],
            "A shaft and a triangular head. Area: shaft length × shaft width + half the head's width × length.",
            vec![
                Param::num("l", "Length", 1.0, 4.0, 0.01, 3.2),
                Param::num("sw", "Shaft width", 0.1, 1.5, 0.01, 0.6),
                Param::num("hw", "Head width", 0.3, 3.0, 0.01, 1.6),
                Param::num("hl", "Head length", 0.2, 2.0, 0.01, 1.2),
            ],
            arrow,
        ),
        spec(
            "ring",
            "Ring",
            EVERYDAY,
            &[CURVED],
            &["washer"],
            "A band between two concentric circles. Its area is its mean circumference times its width.",
            vec![Param::num("d", "Outer diameter", 1.0, 4.0, 0.01, 3.0), Param::num("w", "Band width", 0.05, 1.5, 0.01, 0.5)],
            ring,
        ),
        spec(
            "teardrop",
            "Teardrop",
            EVERYDAY,
            &[CURVED],
            &["drop"],
            "A circle with two tangent lines meeting at a point. Area r√(L² − r²) + r²(π − α), with cos α = r/L.",
            vec![Param::num("r", "Radius", 0.3, 1.5, 0.01, 0.9), Param::num("l", "Tip distance", 0.5, 3.5, 0.01, 2.2)],
            teardrop,
        ),
    ]
}

fn circle(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let r = p.f("r");
    draw_region(&mut b, &[arc(DVec2::ZERO, r, 0.0, TAU)], &[]);
    faint_seg(&mut b, DVec2::new(-r, 0.0), DVec2::new(r, 0.0));
    mark(&mut b, DVec2::ZERO, 0.03);
    b.fact(Fact::len("Radius r", r));
    b.fact(Fact::len("Diameter", 2.0 * r).exact("2r"));
    b.fact(Fact::len("Circumference", TAU * r).exact("2πr"));
    b.fact(Fact::area("Area", PI * r * r).exact("πr²"));
    b.fact(Fact::text("Symmetry", "every rotation and every reflection in a diameter"));
    b
}

fn oval(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let a = 0.5 * p.f("len");
    let bb = (0.5 * p.f("wid")).min(0.95 * a);
    let r = p.f("end") * bb;
    // The big arcs' radius makes them tangent to the end arcs.
    let big = (a * a - 2.0 * a * r + bb * bb) / (2.0 * (bb - r));
    let th = (big - bb).atan2(a - r);
    let (cr, cl, ct, cb) = (DVec2::new(a - r, 0.0), DVec2::new(r - a, 0.0), DVec2::new(0.0, bb - big), DVec2::new(0.0, big - bb));
    let l = vec![arc(cr, r, -th, th), arc(ct, big, th, PI - th), arc(cl, r, PI - th, PI + th), arc(cb, big, PI + th, TAU - th)];
    draw_region(&mut b, &l, &[]);
    b.lines.push(faint(lift(&[cr, ct, cl, cb]), true));
    for (c, d) in [(ct, cr), (ct, cl), (cb, cr), (cb, cl)] {
        faint_seg(&mut b, c, c + (d - c).normalize() * big);
    }
    b.fact(Fact::len("Length", 2.0 * a));
    b.fact(Fact::len("Width", 2.0 * bb));
    b.fact(Fact::len("End radius r", r));
    b.fact(Fact::len("Side radius R", big).exact("(a² − 2ar + b²)/(2(b − r))"));
    b.fact(Fact::area("Area", loop_area(&l)).exact("(π − 2θ)R² + 2θr² − 2(a − r)(R − b), tan θ = (R − b)/(a − r)"));
    b.fact(Fact::len("Perimeter", loop_len(&l)).exact("2(π − 2θ)R + 4θr"));
    b.note("Each pair of neighbouring arcs shares a tangent where they meet: their centres and the meeting point are in line (faint rays).");
    b
}

fn semicircle(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let r = p.f("r");
    let c = DVec2::new(0.0, -0.5 * r);
    let l = vec![arc(c, r, 0.0, PI), Piece::Seg(c - DVec2::X * r, c + DVec2::X * r)];
    draw_region(&mut b, &l, &[]);
    let gy = 4.0 * r / (3.0 * PI);
    mark(&mut b, c + DVec2::Y * gy, 0.03);
    b.fact(Fact::len("Radius r", r));
    b.fact(Fact::area("Area", loop_area(&l)).exact("πr²/2"));
    b.fact(Fact::len("Perimeter", loop_len(&l)).exact("(π + 2)r"));
    b.fact(Fact::len("Arc length", PI * r).exact("πr"));
    b.fact(Fact::len("Centroid above the diameter", gy).exact("4r/(3π)"));
    b
}

// ------------------------------------------------------------------ triangles

fn centred(pts: &[DVec2]) -> Vec<DVec2> {
    let (mut lo, mut hi) = (pts[0], pts[0]);
    for p in pts {
        lo = lo.min(*p);
        hi = hi.max(*p);
    }
    let c = 0.5 * (lo + hi);
    pts.iter().map(|p| *p - c).collect()
}

/// Corners A, B, C for sides a = BC, b = CA, c = AB, with AB on the x axis.
fn tri_from_sides(a: f64, b: f64, c: f64) -> [DVec2; 3] {
    let ca = ((b * b + c * c - a * a) / (2.0 * b * c)).clamp(-1.0, 1.0);
    let v = centred(&[DVec2::ZERO, DVec2::new(c, 0.0), DVec2::new(b * ca, b * (1.0 - ca * ca).sqrt())]);
    [v[0], v[1], v[2]]
}

/// Sides that make a triangle: the longest is cut to 98 % of the other two.
fn fix_sides(s: [f64; 3]) -> ([f64; 3], bool) {
    let mut s = s;
    let i = (0..3).max_by(|&x, &y| s[x].total_cmp(&s[y])).unwrap();
    let rest = s.iter().sum::<f64>() - s[i];
    if s[i] > 0.98 * rest {
        s[i] = 0.98 * rest;
        return (s, true);
    }
    (s, false)
}

/// Area by Heron's formula in Kahan's stable arrangement.
pub(super) fn heron(a: f64, b: f64, c: f64) -> f64 {
    let mut s = [a, b, c];
    s.sort_by(|x, y| y.total_cmp(x));
    let [x, y, z] = s;
    0.25 * ((x + (y + z)) * (z - (x - y)) * (z + (x - y)) * (x + (y - z))).max(0.0).sqrt()
}

/// Draw a triangle and give its sides, angles, area, perimeter and both circles.
/// `forms` holds closed forms for area, inradius and circumradius when known.
fn triangle_draw(b: &mut Built, v: [DVec2; 3], forms: [&str; 3]) {
    let [pa, pb, pc] = v;
    let (a, bs, c) = ((pb - pc).length(), (pc - pa).length(), (pa - pb).length());
    draw_poly(b, &v);
    let ang = |p: DVec2, q: DVec2, r: DVec2| (q - p).perp_dot(r - p).abs().atan2((q - p).dot(r - p));
    let (aa, ab, ac) = (ang(pa, pb, pc), ang(pb, pc, pa), ang(pc, pa, pb));
    let area = heron(a, bs, c);
    let s = 0.5 * (a + bs + c);
    let inr = area / s;
    let circ = a * bs * c / (4.0 * area);
    let inc = (pa * a + pb * bs + pc * c) / (a + bs + c);
    // Circumcentre from the perpendicular bisectors.
    let d = 2.0 * (pa.x * (pb.y - pc.y) + pb.x * (pc.y - pa.y) + pc.x * (pa.y - pb.y));
    let sq = |p: DVec2| p.length_squared();
    let cc = DVec2::new(
        (sq(pa) * (pb.y - pc.y) + sq(pb) * (pc.y - pa.y) + sq(pc) * (pa.y - pb.y)) / d,
        (sq(pa) * (pc.x - pb.x) + sq(pb) * (pa.x - pc.x) + sq(pc) * (pb.x - pa.x)) / d,
    );
    faint_circle(b, inc, inr);
    faint_circle(b, cc, circ);
    b.fact(Fact::len("Side a = BC", a));
    b.fact(Fact::len("Side b = CA", bs));
    b.fact(Fact::len("Side c = AB", c));
    b.fact(Fact::deg("Angle A", aa));
    b.fact(Fact::deg("Angle B", ab));
    b.fact(Fact::deg("Angle C", ac));
    b.fact(Fact::area("Area", area).exact(if forms[0].is_empty() { "√(s(s − a)(s − b)(s − c)), s = (a + b + c)/2" } else { forms[0] }));
    b.fact(Fact::len("Perimeter", a + bs + c).exact("a + b + c"));
    b.fact(Fact::len("Inradius", inr).exact(if forms[1].is_empty() { "area / s" } else { forms[1] }));
    b.fact(Fact::len("Circumradius", circ).exact(if forms[2].is_empty() { "abc / (4 · area)" } else { forms[2] }));
}

fn triangle_specs() -> Vec<Spec> {
    let sides = |a: f64, b: f64, c: f64| vec![Param::num("a", "Side a", 0.5, 4.0, 0.01, a), Param::num("b", "Side b", 0.5, 4.0, 0.01, b), Param::num("c", "Side c", 0.5, 4.0, 0.01, c)];
    vec![
        spec("triangle", "Triangle", EVERYDAY, &[TRIANGLES], &["general triangle", "triangles"], "Three sides and three angles that add to 180°. Shown with its incircle and circumcircle.", sides(2.5, 2.8, 3.2), triangle),
        spec(
            "equilateral-triangle",
            "Equilateral triangle",
            TRIANGLES,
            &[],
            &["regular triangle"],
            "Three equal sides and three 60° angles. Area (√3/4)s²; the circumradius is twice the inradius.",
            vec![Param::num("s", "Side", 0.5, 4.0, 0.01, 3.0)],
            equilateral,
        ),
        spec(
            "isosceles-triangle",
            "Isosceles triangle",
            TRIANGLES,
            &[],
            &[],
            "Two equal sides, the legs, and two equal base angles.",
            vec![Param::num("leg", "Leg", 0.5, 4.0, 0.01, 3.0), Param::num("base", "Base", 0.3, 4.0, 0.01, 2.0)],
            isosceles,
        ),
        spec("scalene-triangle", "Scalene triangle", TRIANGLES, &[], &[], "Three different sides and three different angles.", sides(2.0, 3.0, 3.6), scalene),
        spec(
            "right-triangle",
            "Right triangle",
            TRIANGLES,
            &[],
            &["right-angled triangle"],
            "One angle of 90°. The legs and hypotenuse satisfy a² + b² = c², and the hypotenuse is a diameter of the circumcircle.",
            vec![Param::num("a", "Leg a", 0.5, 4.0, 0.01, 3.0), Param::num("b", "Leg b", 0.5, 4.0, 0.01, 4.0)],
            right_triangle,
        ),
        spec("acute-triangle", "Acute triangle", TRIANGLES, &[], &["acute-angled triangle"], "Every angle less than 90°. Its circumcentre lies inside it.", sides(2.8, 3.0, 3.2), acute),
        spec(
            "obtuse-triangle",
            "Obtuse triangle",
            TRIANGLES,
            &[],
            &["obtuse-angled triangle"],
            "One angle more than 90°. Its circumcentre lies outside it.",
            vec![Param::num("a", "Side a", 0.5, 3.5, 0.01, 2.0), Param::num("b", "Side b", 0.5, 3.5, 0.01, 1.6), Param::num("ang", "Angle C", 91.0, 170.0, 0.1, 120.0)],
            obtuse,
        ),
    ]
}

fn sides_of(p: &P, b: &mut Built) -> [f64; 3] {
    let (s, cut) = fix_sides([p.f("a"), p.f("b"), p.f("c")]);
    if cut {
        b.note("The longest side was shortened to 98% of the other two together, so the sides make a triangle.");
    }
    s
}

fn triangle(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let [a, bs, c] = sides_of(p, &mut b);
    triangle_draw(&mut b, tri_from_sides(a, bs, c), ["", "", ""]);
    b.fact(Fact::deg("Angle sum", PI).exact("180°"));
    b
}

fn equilateral(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let s = p.f("s");
    triangle_draw(&mut b, tri_from_sides(s, s, s), ["(√3/4)·s²", "s/(2√3)", "s/√3"]);
    b.fact(Fact::len("Height", 0.75f64.sqrt() * s).exact("(√3/2)·s"));
    b
}

fn isosceles(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let leg = p.f("leg");
    let mut base = p.f("base");
    if base > 1.96 * leg {
        base = 1.96 * leg;
        b.note("The base was shortened to 1.96 × the leg, so the legs meet.");
    }
    let h = (leg * leg - 0.25 * base * base).sqrt();
    triangle_draw(&mut b, tri_from_sides(leg, leg, base), ["(b/4)·√(4l² − b²)", "", "l²/(2h)"]);
    b.fact(Fact::len("Height", h).exact("√(l² − b²/4)"));
    b
}

fn scalene(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let [a, bs, c] = sides_of(p, &mut b);
    triangle_draw(&mut b, tri_from_sides(a, bs, c), ["", "", ""]);
    let distinct = (a - bs).abs() > 1e-9 && (bs - c).abs() > 1e-9 && (a - c).abs() > 1e-9;
    b.fact(Fact::text("All sides different", if distinct { "yes" } else { "no: with two equal sides it is isosceles" }));
    b
}

fn right_triangle(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let (a, bs) = (p.f("a"), p.f("b"));
    let c = a.hypot(bs);
    let v = centred(&[DVec2::new(0.0, bs), DVec2::new(a, 0.0), DVec2::ZERO]);
    triangle_draw(&mut b, [v[0], v[1], v[2]], ["ab/2", "(a + b − c)/2", "c/2"]);
    right_mark(&mut b, v[2], DVec2::X, DVec2::Y, 0.18);
    b.fact(Fact::len("Hypotenuse c", c).exact("√(a² + b²)"));
    b.fact(Fact::text("Pythagoras", &format!("a² + b² = c²: {}² + {}² = {}² ({} + {} = {})", g(a), g(bs), g(c), g(a * a), g(bs * bs), g(c * c))));
    b
}

fn acute(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let [mut a, mut bs, mut c] = sides_of(p, &mut b);
    // The longest side squared must stay below the sum of the other two squared.
    let mut s = [a, bs, c];
    let i = (0..3).max_by(|&x, &y| s[x].total_cmp(&s[y])).unwrap();
    let rest2: f64 = s.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, x)| x * x).sum();
    if s[i] * s[i] >= 0.98 * rest2 {
        s[i] = 0.98 * rest2.sqrt();
        b.note("The longest side was shortened so that every angle stays below 90°.");
    }
    [a, bs, c] = s;
    triangle_draw(&mut b, tri_from_sides(a, bs, c), ["", "", ""]);
    b.fact(Fact::text("Circumcentre", "inside the triangle"));
    b
}

fn obtuse(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let (a, bs, g_) = (p.f("a"), p.f("b"), p.f("ang").to_radians());
    let v = centred(&[polar(bs, g_), DVec2::new(a, 0.0), DVec2::ZERO]);
    triangle_draw(&mut b, [v[0], v[1], v[2]], ["½·ab·sin C", "", ""]);
    angle_arc(&mut b, v[2], DVec2::X, polar(1.0, g_), 0.25);
    b.fact(Fact::len("Side c", (a * a + bs * bs - 2.0 * a * bs * g_.cos()).sqrt()).exact("√(a² + b² − 2ab·cos C)"));
    b.fact(Fact::text("Circumcentre", "outside the triangle, beyond the longest side"));
    b
}

// ------------------------------------------------------------- quadrilaterals

fn square(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let s = p.f("s");
    let h = 0.5 * s;
    let v = [DVec2::new(-h, -h), DVec2::new(h, -h), DVec2::new(h, h), DVec2::new(-h, h)];
    draw_poly(&mut b, &v);
    faint_seg(&mut b, v[0], v[2]);
    faint_seg(&mut b, v[1], v[3]);
    right_mark(&mut b, v[0], DVec2::X, DVec2::Y, 0.15);
    b.fact(Fact::len("Side s", s));
    b.fact(Fact::area("Area", s * s).exact("s²"));
    b.fact(Fact::len("Perimeter", 4.0 * s).exact("4s"));
    b.fact(Fact::len("Diagonal", s * 2f64.sqrt()).exact("s√2"));
    b.fact(Fact::len("Circumradius", s / 2f64.sqrt()).exact("s/√2"));
    b.fact(Fact::len("Inradius", h).exact("s/2"));
    b
}

fn rectangle(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let (w, h) = (p.f("w"), p.f("h"));
    let v = [DVec2::new(-w / 2.0, -h / 2.0), DVec2::new(w / 2.0, -h / 2.0), DVec2::new(w / 2.0, h / 2.0), DVec2::new(-w / 2.0, h / 2.0)];
    draw_poly(&mut b, &v);
    faint_seg(&mut b, v[0], v[2]);
    faint_seg(&mut b, v[1], v[3]);
    right_mark(&mut b, v[0], DVec2::X, DVec2::Y, 0.15);
    b.fact(Fact::area("Area", w * h).exact("wh"));
    b.fact(Fact::len("Perimeter", 2.0 * (w + h)).exact("2(w + h)"));
    b.fact(Fact::len("Diagonal", w.hypot(h)).exact("√(w² + h²)"));
    b
}

fn diamond(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let (w, h) = (0.5 * p.f("w"), 0.5 * p.f("h"));
    let v = [DVec2::new(0.0, -h), DVec2::new(w, 0.0), DVec2::new(0.0, h), DVec2::new(-w, 0.0)];
    draw_poly(&mut b, &v);
    faint_seg(&mut b, v[0], v[2]);
    faint_seg(&mut b, v[1], v[3]);
    right_mark(&mut b, DVec2::ZERO, DVec2::X, DVec2::Y, 0.12);
    b.fact(Fact::len("Side", w.hypot(h)).exact("√(w² + h²)/2"));
    b.fact(Fact::area("Area", 2.0 * w * h).exact("wh/2 (half the product of the diagonals)"));
    b.fact(Fact::len("Perimeter", 4.0 * w.hypot(h)).exact("2√(w² + h²)"));
    b.fact(Fact::deg("Top and bottom angles", 2.0 * w.atan2(h)).exact("2·arctan(w/h)"));
    b.fact(Fact::deg("Side angles", 2.0 * h.atan2(w)).exact("2·arctan(h/w)"));
    b
}

fn quad_specs() -> Vec<Spec> {
    let par = |a: f64, b: f64, t: f64| vec![Param::num("a", "Side a", 0.5, 3.5, 0.01, a), Param::num("b", "Side b", 0.5, 3.5, 0.01, b), Param::num("ang", "Angle", 10.0, 90.0, 0.1, t)];
    vec![
        spec(
            "rhombus",
            "Rhombus",
            QUADS,
            &[],
            &["rhomb"],
            "Four equal sides. Its diagonals cross at right angles and its area is a²·sin θ.",
            vec![Param::num("a", "Side", 0.5, 3.0, 0.01, 2.0), Param::num("ang", "Angle", 10.0, 90.0, 0.1, 60.0)],
            rhombus,
        ),
        spec("rhomboid", "Rhomboid", QUADS, &[], &[], "A parallelogram whose neighbouring sides differ and whose angles are not right angles.", par(2.6, 1.6, 65.0), rhomboid),
        spec("parallelogram", "Parallelogram", QUADS, &[], &[], "Two pairs of parallel sides. Area ab·sin θ, and the diagonals satisfy d₁² + d₂² = 2(a² + b²).", par(2.4, 1.8, 60.0), parallelogram),
        spec(
            "trapezoid",
            "Trapezoid",
            QUADS,
            &[],
            &["trapezium"],
            "One pair of parallel sides. Area: the mean of the parallel sides times the height. Called a trapezium in British English.",
            vec![
                Param::num("a", "Bottom", 0.5, 4.0, 0.01, 3.4),
                Param::num("b", "Top", 0.2, 4.0, 0.01, 1.6),
                Param::num("h", "Height", 0.3, 3.0, 0.01, 1.8),
                Param::num("s", "Top offset", -1.5, 1.5, 0.01, 0.5),
            ],
            trapezoid,
        ),
        spec(
            "isosceles-trapezoid",
            "Isosceles trapezoid",
            QUADS,
            &[],
            &["isosceles trapezium"],
            "A trapezoid with equal legs. Its diagonals are equal and its corners lie on one circle.",
            vec![Param::num("a", "Bottom", 0.5, 4.0, 0.01, 3.2), Param::num("b", "Top", 0.2, 4.0, 0.01, 1.6), Param::num("h", "Height", 0.3, 3.0, 0.01, 1.8)],
            isosceles_trapezoid,
        ),
        spec(
            "kite",
            "Kite",
            QUADS,
            &[],
            &["deltoid quadrilateral"],
            "Two pairs of equal neighbouring sides. Its diagonals cross at right angles, and it has an inscribed circle.",
            vec![Param::num("w", "Width", 0.5, 3.5, 0.01, 2.4), Param::num("t", "Top", 0.2, 2.5, 0.01, 0.9), Param::num("d", "Bottom", 0.2, 3.5, 0.01, 2.1)],
            kite,
        ),
        spec(
            "dart",
            "Dart",
            QUADS,
            &[],
            &["arrowhead", "concave kite"],
            "A concave kite: two pairs of equal neighbouring sides with one corner pushed in past the diagonal. Area w(L − l)/2.",
            vec![Param::num("w", "Width", 0.5, 3.5, 0.01, 2.4), Param::num("l", "Tip length", 0.5, 3.5, 0.01, 3.0), Param::num("n", "Notch depth", 0.1, 3.0, 0.01, 1.2)],
            dart,
        ),
    ]
}

fn para_draw(b: &mut Built, a: f64, bs: f64, t: f64) -> [DVec2; 4] {
    let v = centred(&[DVec2::ZERO, DVec2::new(a, 0.0), DVec2::new(a, 0.0) + polar(bs, t), polar(bs, t)]);
    let v = [v[0], v[1], v[2], v[3]];
    draw_poly(b, &v);
    faint_seg(b, v[0], v[2]);
    faint_seg(b, v[1], v[3]);
    angle_arc(b, v[0], DVec2::X, polar(1.0, t), 0.22);
    let d1 = (a * a + bs * bs + 2.0 * a * bs * t.cos()).sqrt();
    let d2 = (a * a + bs * bs - 2.0 * a * bs * t.cos()).sqrt();
    b.fact(Fact::deg("Angle θ", t));
    b.fact(Fact::deg("Other angle", PI - t).exact("180° − θ"));
    b.fact(Fact::area("Area", a * bs * t.sin()).exact("ab·sin θ"));
    b.fact(Fact::len("Perimeter", 2.0 * (a + bs)).exact("2(a + b)"));
    b.fact(Fact::len("Long diagonal", d1).exact("√(a² + b² + 2ab·cos θ)"));
    b.fact(Fact::len("Short diagonal", d2).exact("√(a² + b² − 2ab·cos θ)"));
    b.fact(Fact::len("Height", bs * t.sin()).exact("b·sin θ"));
    v
}

fn rhombus(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let (a, t) = (p.f("a"), p.f("ang").to_radians());
    para_draw(&mut b, a, a, t);
    faint_circle(&mut b, DVec2::ZERO, 0.5 * a * t.sin());
    b.fact(Fact::len("Side", a));
    b.fact(Fact::len("Inradius", 0.5 * a * t.sin()).exact("(a·sin θ)/2"));
    b.fact(Fact::text("Diagonals", "cross at right angles and bisect the angles"));
    b
}

fn rhomboid(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let (a, bs, t) = (p.f("a"), p.f("b"), p.f("ang").to_radians());
    para_draw(&mut b, a, bs, t);
    if (a - bs).abs() < 1e-9 {
        b.note("With equal sides this is a rhombus.");
    }
    if (t - FRAC_PI_2).abs() < 1e-9 {
        b.note("With right angles this is a rectangle.");
    }
    b
}

fn parallelogram(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let (a, bs, t) = (p.f("a"), p.f("b"), p.f("ang").to_radians());
    para_draw(&mut b, a, bs, t);
    b.fact(Fact::text("Parallelogram law", &format!("d₁² + d₂² = 2(a² + b²) = {}", g(2.0 * (a * a + bs * bs)))));
    b
}

fn trap_draw(b: &mut Built, a: f64, top: f64, h: f64, s: f64) -> [DVec2; 4] {
    let v = centred(&[DVec2::new(-a / 2.0, 0.0), DVec2::new(a / 2.0, 0.0), DVec2::new(s + top / 2.0, h), DVec2::new(s - top / 2.0, h)]);
    let v = [v[0], v[1], v[2], v[3]];
    draw_poly(b, &v);
    faint_seg(b, 0.5 * (v[0] + v[3]), 0.5 * (v[1] + v[2]));
    b.fact(Fact::area("Area", 0.5 * (a + top) * h).exact("(a + b)h/2"));
    b.fact(Fact::len("Perimeter", a + top + (v[2] - v[1]).length() + (v[3] - v[0]).length()));
    b.fact(Fact::len("Midsegment", 0.5 * (a + top)).exact("(a + b)/2"));
    b.fact(Fact::len("Left leg", (v[3] - v[0]).length()));
    b.fact(Fact::len("Right leg", (v[2] - v[1]).length()));
    v
}

fn trapezoid(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    trap_draw(&mut b, p.f("a"), p.f("b"), p.f("h"), p.f("s"));
    b.note("In American English a trapezoid has one pair of parallel sides; British English calls this a trapezium.");
    b
}

fn isosceles_trapezoid(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let (a, t, h) = (p.f("a"), p.f("b"), p.f("h"));
    let v = trap_draw(&mut b, a, t, h, 0.0);
    // The corners lie on one circle, centred on the axis.
    let y0 = (t * t / 4.0 + h * h - a * a / 4.0) / (2.0 * h);
    let rad = (a * a / 4.0 + y0 * y0).sqrt();
    faint_circle(&mut b, DVec2::new(0.0, v[0].y + y0), rad);
    faint_seg(&mut b, v[0], v[2]);
    faint_seg(&mut b, v[1], v[3]);
    b.fact(Fact::len("Diagonals (equal)", (h * h + 0.25 * (a + t) * (a + t)).sqrt()).exact("√(h² + ((a + b)/2)²)"));
    b.fact(Fact::len("Circumradius", rad));
    b
}

fn kite(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let (w, t, d) = (0.5 * p.f("w"), p.f("t"), p.f("d"));
    let v = centred(&[DVec2::new(0.0, -d), DVec2::new(w, 0.0), DVec2::new(0.0, t), DVec2::new(-w, 0.0)]);
    draw_poly(&mut b, &v);
    faint_seg(&mut b, v[0], v[2]);
    faint_seg(&mut b, v[1], v[3]);
    // Incircle: on the axis, equally far from an upper and a lower side.
    let (k1, k2) = ((1.0 / (w * w) + 1.0 / (t * t)).sqrt(), (1.0 / (w * w) + 1.0 / (d * d)).sqrt());
    let y = (1.0 / k1 - 1.0 / k2) / (1.0 / (t * k1) + 1.0 / (d * k2));
    let inr = (1.0 - y / t) / k1;
    faint_circle(&mut b, DVec2::new(0.0, v[1].y + y), inr);
    let (s1, s2) = (w.hypot(t), w.hypot(d));
    let area = w * (t + d);
    b.fact(Fact::len("Short sides", s1));
    b.fact(Fact::len("Long sides", s2));
    b.fact(Fact::area("Area", area).exact("pq/2 (half the product of the diagonals)"));
    b.fact(Fact::len("Perimeter", 2.0 * (s1 + s2)));
    b.fact(Fact::len("Inradius", inr).exact("area / semiperimeter"));
    b.fact(Fact::deg("Top angle", 2.0 * w.atan2(t)));
    b.fact(Fact::deg("Bottom angle", 2.0 * w.atan2(d)));
    b.fact(Fact::deg("Side angles", t.atan2(w) + d.atan2(w)));
    b
}

fn dart(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let (w, l) = (0.5 * p.f("w"), p.f("l"));
    let mut n = p.f("n");
    if n > 0.9 * l {
        n = 0.9 * l;
        b.note("The notch was kept short of the tip.");
    }
    let v = centred(&[DVec2::new(0.0, l), DVec2::new(-w, 0.0), DVec2::new(0.0, n), DVec2::new(w, 0.0)]);
    draw_poly(&mut b, &v);
    faint_seg(&mut b, v[1], v[3]);
    faint_seg(&mut b, v[0], v[1] + (v[3] - v[1]) * 0.5);
    let reflex = TAU - 2.0 * w.atan2(n);
    angle_arc(&mut b, v[2], DVec2::new(w, -n), DVec2::new(-w, -n), 0.2);
    b.fact(Fact::len("Outer sides", w.hypot(l)));
    b.fact(Fact::len("Inner sides", w.hypot(n)));
    b.fact(Fact::area("Area", w * (l - n)).exact("w(L − l)/2"));
    b.fact(Fact::len("Perimeter", 2.0 * (w.hypot(l) + w.hypot(n))));
    b.fact(Fact::deg("Tip angle", 2.0 * w.atan2(l)));
    b.fact(Fact::deg("Reflex angle at the notch", reflex).exact("360° − 2·arctan(w/(2l))"));
    b.note("A dart is concave, so unlike a kite it has no inscribed circle.");
    b
}

// ------------------------------------------------------- more everyday shapes

/// 2n corners alternating between radius `r` and `rho`, the first at the top.
pub(super) fn star_outline(n: usize, r: f64, rho: f64) -> Vec<DVec2> {
    (0..2 * n).map(|i| polar(if i % 2 == 0 { r } else { rho }, FRAC_PI_2 + PI * i as f64 / n as f64)).collect()
}

fn star(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let (n, r) = (p.u("n").max(3), p.f("r"));
    let rho = p.f("k") * r;
    let nf = n as f64;
    let pts = star_outline(n, r, rho);
    draw_poly(&mut b, &pts);
    faint_circle(&mut b, DVec2::ZERO, r);
    faint_circle(&mut b, DVec2::ZERO, rho);
    let tip = pts[0];
    let (u, w) = (pts[1] - tip, pts[2 * n - 1] - tip);
    angle_arc(&mut b, tip, u, w, 0.18 * r);
    let edge = (r * r + rho * rho - 2.0 * r * rho * (PI / nf).cos()).sqrt();
    b.fact(Fact::count("Points", n as i64));
    b.fact(Fact::area("Area", nf * r * rho * (PI / nf).sin()).exact("n·R·ρ·sin(π/n)"));
    b.fact(Fact::len("Perimeter", 2.0 * nf * edge).exact("2n·√(R² + ρ² − 2Rρ·cos(π/n))"));
    b.fact(Fact::deg("Point angle", u.angle_to(w).abs()));
    if n >= 5 {
        let k = (TAU / nf).cos() / (PI / nf).cos();
        b.fact(Fact::num("Ratio of the regular star {n/2}", k).exact("cos(2π/n)/cos(π/n)"));
    }
    b
}

fn heart(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let s = p.f("s");
    if p.u("style") == 0 {
        let q = s / 2f64.sqrt();
        let o = DVec2::new(0.0, -0.5 * (1.5 * q + 0.5 * s));
        let (b0, rt, tp, lf) = (o, o + DVec2::new(q, q), o + DVec2::new(0.0, 2.0 * q), o + DVec2::new(-q, q));
        let l = vec![
            Piece::Seg(b0, rt),
            arc(o + DVec2::new(0.5 * q, 1.5 * q), 0.5 * s, -0.25 * PI, 0.75 * PI),
            arc(o + DVec2::new(-0.5 * q, 1.5 * q), 0.5 * s, 0.25 * PI, 1.25 * PI),
            Piece::Seg(lf, b0),
        ];
        draw_region(&mut b, &l, &[]);
        b.lines.push(faint(lift(&[rt, tp, lf]), false));
        b.fact(Fact::len("Square side s", s));
        b.fact(Fact::area("Area", loop_area(&l)).exact("s²(1 + π/4)"));
        b.fact(Fact::len("Perimeter", loop_len(&l)).exact("s(2 + π)"));
        b.note("A square stood on one corner, with a half circle on each of its two upper sides.");
    } else {
        let k = s / 16.0;
        let f = move |t: f64| {
            let (sn, cs) = t.sin_cos();
            let pt = DVec2::new(16.0 * sn.powi(3), 13.0 * cs - 5.0 * (2.0 * t).cos() - 2.0 * (3.0 * t).cos() - (4.0 * t).cos() + 2.5) * k;
            let d = DVec2::new(48.0 * sn * sn * cs, -13.0 * sn + 10.0 * (2.0 * t).sin() + 6.0 * (3.0 * t).sin() + 4.0 * (4.0 * t).sin()) * k;
            (pt, d)
        };
        let l = ccw(vec![Piece::Curve(Rc::new(f), 0.0, TAU)]);
        draw_region(&mut b, &l, &[]);
        b.fact(Fact::area("Area", 180.0 * PI * k * k).exact("180π·k², k = size/16"));
        b.fact(Fact::len("Perimeter (by quadrature)", loop_len(&l)));
        b.note("x = 16 sin³t, y = 13 cos t − 5 cos 2t − 2 cos 3t − cos 4t, scaled by k. Green's theorem gives the area 180π exactly: only the sin⁴t and sin³t·sin 3t terms survive the integral.");
    }
    b
}

/// Area shared by two discs of radii `r1`, `r2` whose centres are `d` apart.
pub(super) fn lens_area(r1: f64, r2: f64, d: f64) -> f64 {
    if d >= r1 + r2 {
        return 0.0;
    }
    if d <= (r1 - r2).abs() {
        return PI * r1.min(r2).powi(2);
    }
    let a1 = ((d * d + r1 * r1 - r2 * r2) / (2.0 * d * r1)).clamp(-1.0, 1.0).acos();
    let a2 = ((d * d + r2 * r2 - r1 * r1) / (2.0 * d * r2)).clamp(-1.0, 1.0).acos();
    r1 * r1 * a1 + r2 * r2 * a2 - 0.5 * ((-d + r1 + r2) * (d + r1 - r2) * (d - r1 + r2) * (d + r1 + r2)).max(0.0).sqrt()
}

pub(super) const LENS_FORM: &str = "R²·acos((d² + R² − r²)/2dR) + r²·acos((d² + r² − R²)/2dr) − ½√((−d + R + r)(d + R − r)(d − R + r)(d + R + r))";

/// Disc (0, R) minus disc ((d, 0), r): the outer arc, then the bite.
pub(super) fn crescent_loop(rr: f64, r2: f64, d: f64) -> Vec<Piece> {
    let xi = (d * d + rr * rr - r2 * r2) / (2.0 * d);
    let yi = (rr * rr - xi * xi).max(0.0).sqrt();
    let a1 = yi.atan2(xi);
    let a2 = yi.atan2(xi - d);
    vec![arc(DVec2::ZERO, rr, a1, TAU - a1), arc(DVec2::new(d, 0.0), r2, -a2, a2 - TAU)]
}

fn crescent(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let (rr, r2) = (p.f("r"), p.f("r2"));
    let lo = (rr - r2).abs() + 0.02;
    let hi = rr + r2 - 0.02;
    let d = p.f("d").clamp(lo, hi);
    if (d - p.f("d")).abs() > 1e-12 {
        b.note("The offset was moved so that the two circles cross.");
    }
    let l = crescent_loop(rr, r2, d);
    draw_region(&mut b, &l, &[]);
    faint_circle(&mut b, DVec2::new(d, 0.0), r2);
    let area = PI * rr * rr - lens_area(rr, r2, d);
    b.fact(Fact::area("Area", loop_area(&l)).exact(&format!("πR² − lens, lens = {LENS_FORM}")));
    b.fact(Fact::area("Area check: πR² − lens", area));
    b.fact(Fact::len("Perimeter", loop_len(&l)).exact("R(2π − 2α) + r(2π − 2β), the two arcs"));
    b.fact(Fact::len("Distance between the tips", 2.0 * (rr * rr - ((d * d + rr * rr - r2 * r2) / (2.0 * d)).powi(2)).max(0.0).sqrt()));
    b
}

fn cross(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let l = p.f("l");
    let t = p.f("t").min(0.9 * l);
    let (h, w) = (0.5 * l, 0.5 * t);
    let mut v = vec![
        DVec2::new(w, -h),
        DVec2::new(w, -w),
        DVec2::new(h, -w),
        DVec2::new(h, w),
        DVec2::new(w, w),
        DVec2::new(w, h),
        DVec2::new(-w, h),
        DVec2::new(-w, w),
        DVec2::new(-h, w),
        DVec2::new(-h, -w),
        DVec2::new(-w, -w),
        DVec2::new(-w, -h),
    ];
    if p.u("turn") == 1 {
        v = v.iter().map(|q| rot(*q, 0.25 * PI)).collect();
    }
    draw_poly(&mut b, &v);
    b.fact(Fact::area("Area", 2.0 * l * t - t * t).exact("2Lt − t²"));
    b.fact(Fact::len("Perimeter", 4.0 * l).exact("4L"));
    b.fact(Fact::count("Corners", 12));
    b
}

fn arrow(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let l = p.f("l");
    let hw = p.f("hw");
    let sw = p.f("sw").min(hw);
    let hl = p.f("hl").min(0.9 * l);
    let (x0, x1, x2) = (-0.5 * l, 0.5 * l - hl, 0.5 * l);
    let v = [
        DVec2::new(x0, -sw / 2.0),
        DVec2::new(x1, -sw / 2.0),
        DVec2::new(x1, -hw / 2.0),
        DVec2::new(x2, 0.0),
        DVec2::new(x1, hw / 2.0),
        DVec2::new(x1, sw / 2.0),
        DVec2::new(x0, sw / 2.0),
    ];
    draw_poly(&mut b, &v);
    b.fact(Fact::area("Area", (l - hl) * sw + 0.5 * hl * hw).exact("(L − h)·s + h·w/2"));
    b.fact(Fact::len("Perimeter", kit::polyline_length(&lift(&v), true)));
    b.fact(Fact::deg("Tip angle", 2.0 * (0.5 * hw).atan2(hl)).exact("2·arctan(w/2h)"));
    b
}

fn ring(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let rr = 0.5 * p.f("d");
    let w = p.f("w").min(0.95 * rr);
    let r = rr - w;
    let outer = vec![arc(DVec2::ZERO, rr, 0.0, TAU)];
    let hole = vec![arc(DVec2::ZERO, r, 0.0, TAU)];
    draw_region(&mut b, &outer, &[hole]);
    b.fact(Fact::len("Outer radius R", rr));
    b.fact(Fact::len("Inner radius r", r));
    b.fact(Fact::area("Area", PI * (rr * rr - r * r)).exact("π(R² − r²) = π(R + r)·w"));
    b.fact(Fact::len("Outer circumference", TAU * rr).exact("2πR"));
    b.fact(Fact::len("Inner circumference", TAU * r).exact("2πr"));
    b
}

fn teardrop(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let r = p.f("r");
    let l = p.f("l").max(1.05 * r);
    let al = (r / l).acos();
    let o = DVec2::new(0.0, -0.5 * (l - r));
    let tip = o + DVec2::new(0.0, l);
    let (tl, tr) = (o + polar(r, FRAC_PI_2 + al), o + polar(r, FRAC_PI_2 - al));
    let lp = vec![Piece::Seg(tip, tl), arc(o, r, FRAC_PI_2 + al, FRAC_PI_2 - al + TAU), Piece::Seg(tr, tip)];
    draw_region(&mut b, &lp, &[]);
    faint_seg(&mut b, o, tl);
    faint_seg(&mut b, o, tr);
    right_mark(&mut b, tl, (tip - tl).normalize(), (o - tl).normalize(), 0.08);
    let tan = (l * l - r * r).sqrt();
    b.fact(Fact::area("Area", loop_area(&lp)).exact("r√(L² − r²) + r²(π − α), cos α = r/L"));
    b.fact(Fact::len("Perimeter", loop_len(&lp)).exact("2√(L² − r²) + 2r(π − α)"));
    b.fact(Fact::len("Tangent length", tan).exact("√(L² − r²)"));
    b.fact(Fact::deg("Tip angle", 2.0 * (r / l).asin()).exact("2·arcsin(r/L)"));
    b
}

// ------------------------------------------------------- moving exact pieces

impl Piece {
    /// Turned by `a` about the origin, then moved by `o`.
    pub fn placed(&self, a: f64, o: DVec2) -> Piece {
        match self.clone() {
            Piece::Seg(p, q) => Piece::Seg(rot(p, a) + o, rot(q, a) + o),
            Piece::Arc { c, r, a0, a1 } => Piece::Arc { c: rot(c, a) + o, r, a0: a0 + a, a1: a1 + a },
            Piece::Inv { rb, rot: r0, mirror, t0, t1 } if o == DVec2::ZERO => Piece::Inv { rb, rot: r0 + a, mirror, t0, t1 },
            Piece::Inv { rb, rot: r0, mirror, t0, t1 } => {
                let f = move |t: f64| {
                    let s = if mirror { -1.0 } else { 1.0 };
                    let d = rot(DVec2::new(rb * t * t.cos(), s * rb * t * t.sin()), r0 + a);
                    (rot(involute_pt(rb, r0, mirror, t), a) + o, d)
                };
                Piece::Curve(Rc::new(f), t0, t1)
            }
            Piece::Curve(f, t0, t1) => Piece::Curve(
                Rc::new(move |t: f64| {
                    let (p, d) = f(t);
                    (rot(p, a) + o, rot(d, a))
                }),
                t0,
                t1,
            ),
        }
    }
}

pub(super) fn place(l: &[Piece], a: f64, o: DVec2) -> Vec<Piece> {
    l.iter().map(|p| p.placed(a, o)).collect()
}

/// The offset that centres the drawn loop's bounding box on the origin.
pub(super) fn centre_of(l: &[Piece]) -> DVec2 {
    let pts = loop_pts(l);
    let (mut lo, mut hi) = (pts[0], pts[0]);
    for p in &pts {
        lo = lo.min(*p);
        hi = hi.max(*p);
    }
    -0.5 * (lo + hi)
}

// --------------------------------------------------------- curved flat shapes

/// Perimeter of an ellipse by the arithmetic–geometric mean (Gauss–Kummer):
/// P = 2π(a² − Σ 2ⁿ⁻¹cₙ²)/AGM(a, b), which converges quadratically.
pub(super) fn ellipse_perimeter(a: f64, b: f64) -> f64 {
    let (mut x, mut y) = (a.max(b), a.min(b));
    let mut sum = 0.5 * (x * x - y * y);
    let mut w = 0.5;
    for _ in 0..60 {
        let c = 0.5 * (x - y);
        let (nx, ny) = (0.5 * (x + y), (x * y).sqrt());
        w *= 2.0;
        sum += w * c * c;
        x = nx;
        y = ny;
        if c.abs() <= 1e-17 * x {
            break;
        }
    }
    TAU * (a.max(b).powi(2) - sum) / x
}

/// Length of the quarter superellipse |x/a|ⁿ + |y/b|ⁿ = 1 in the first
/// quadrant, by quadrature on two halves parametrised so neither integrand is singular.
pub(super) fn superellipse_quarter(a: f64, b: f64, n: f64) -> f64 {
    let s = 0.5f64.powf(1.0 / n);
    // Graph of y over x, or x over y, on the half nearer that axis's tip.
    let piece = |a: f64, b: f64| {
        if n >= 1.0 {
            // Near the tip on the b axis, x runs from 0 to a·2^(−1/n).
            quad(
                |x| {
                    let u = x / a;
                    let d = (b / a) * u.powf(n - 1.0) * (1.0 - u.powf(n)).powf(1.0 / n - 1.0);
                    (1.0 + d * d).sqrt()
                },
                0.0,
                a * s,
            )
        } else {
            // With n < 1 the tip is a cusp: parametrise by y there instead.
            quad(
                |y| {
                    let v = y / b;
                    let d = (a / b) * v.powf(n - 1.0) * (1.0 - v.powf(n)).max(0.0).powf(1.0 / n - 1.0);
                    (1.0 + d * d).sqrt()
                },
                b * s,
                b,
            )
        }
    };
    piece(a, b) + piece(b, a)
}

/// Area of |x/a|ⁿ + |y/b|ⁿ ≤ 1.
pub(super) fn superellipse_area(a: f64, b: f64, n: f64) -> f64 {
    4.0 * a * b * gamma(1.0 + 1.0 / n).powi(2) / gamma(1.0 + 2.0 / n)
}

/// The outline from exact graph pieces: y(x) near the tip on the y axis and
/// x(y) near the tip on the x axis, meeting where |x/a|ⁿ = |y/b|ⁿ = ½, then
/// mirrored into the other quadrants.
fn superellipse_pts(a: f64, b: f64, n: f64) -> Vec<DVec2> {
    let s = 0.5f64.powf(1.0 / n);
    let side = |y: f64| DVec2::new(a * (1.0 - (y / b).powf(n)).max(0.0).powf(1.0 / n), y);
    let top = |x: f64| DVec2::new(x, b * (1.0 - (x / a).powf(n)).max(0.0).powf(1.0 / n));
    let mut q1 = adapt(&side, 0.0, b * s, 128, 5e-5);
    let mut t = adapt(&top, a * s, 0.0, 128, 5e-5);
    t.remove(0);
    q1.extend(t);
    let mut pts = q1.clone();
    pts.extend(q1.iter().rev().skip(1).map(|p| DVec2::new(-p.x, p.y)));
    pts.extend(q1.iter().skip(1).map(|p| -*p));
    pts.extend(q1.iter().rev().skip(1).map(|p| DVec2::new(p.x, -p.y)));
    pts.pop();
    pts
}

fn curved_specs() -> Vec<Spec> {
    vec![
        spec(
            "ellipse",
            "Ellipse",
            CURVED,
            &[CONICS],
            &[],
            "The points whose distances to two foci add to 2a. Area πab; the perimeter 4a·E(e) has no elementary form and is computed exactly by the arithmetic–geometric mean.",
            vec![Param::num("a", "Semi-major axis a", 0.3, 2.0, 0.01, 1.6), Param::num("b", "Semi-minor axis b", 0.1, 2.0, 0.01, 1.0)],
            ellipse,
        ),
        spec(
            "circular-sector",
            "Circular sector",
            CURVED,
            &[],
            &["sector"],
            "The part of a disc between two radii. Area θr²/2 with θ in radians.",
            vec![Param::num("r", "Radius", 0.3, 2.5, 0.01, 1.8), Param::num("ang", "Angle", 1.0, 359.0, 0.1, 60.0)],
            sector,
        ),
        spec(
            "circular-segment",
            "Circular segment",
            CURVED,
            &[],
            &["segment"],
            "The part of a disc cut off by a chord. Area r²(θ − sin θ)/2 for central angle θ.",
            vec![Param::num("r", "Radius", 0.3, 2.5, 0.01, 1.6), Param::num("ang", "Central angle", 1.0, 359.0, 0.1, 120.0)],
            segment,
        ),
        spec("quadrant", "Quadrant", CURVED, &[], &["quarter circle", "quarter disc"], "A quarter of a disc, a sector of 90°. Area πr²/4.", vec![Param::num("r", "Radius", 0.3, 3.0, 0.01, 2.4)], quadrant),
        spec(
            "annulus",
            "Annulus",
            CURVED,
            &[],
            &[],
            "The region between two concentric circles. Its area depends only on the chord of the outer circle that touches the inner one: π(c/2)².",
            vec![Param::num("r1", "Outer radius R", 0.5, 2.0, 0.01, 1.6), Param::num("r2", "Inner radius r", 0.05, 1.95, 0.01, 0.9)],
            annulus,
        ),
        spec(
            "lune",
            "Lune",
            CURVED,
            &[],
            &["lune of Hippocrates"],
            "A region bounded by two circular arcs, one bulging past the other. The lune of Hippocrates has exactly the area of a triangle, the first curved area found exactly.",
            vec![
                Param::choice("kind", "Kind", &["Lune of Hippocrates", "Any two circles"], 0),
                Param::num("r", "Radius", 0.5, 2.5, 0.01, 1.8),
                Param::num("r2", "Second radius", 0.3, 2.5, 0.01, 1.4),
                Param::num("d", "Offset", 0.05, 2.5, 0.01, 0.9),
            ],
            lune,
        ),
        spec(
            "lens",
            "Lens",
            CURVED,
            &[],
            &["vesica piscis", "vesica"],
            "The overlap of two equal discs. When each circle passes through the other's centre it is the vesica piscis, √3 times as tall as it is wide.",
            vec![Param::num("r", "Radius", 0.5, 2.5, 0.01, 1.6), Param::num("d", "Distance between centres", 0.05, 4.9, 0.01, 1.6)],
            lens,
        ),
        spec(
            "stadium",
            "Stadium",
            CURVED,
            &[],
            &["pill", "discorectangle", "obround"],
            "A rectangle with a half disc on each end. Area πr² + 2rL, perimeter 2πr + 2L.",
            vec![Param::num("r", "End radius", 0.2, 1.5, 0.01, 0.8), Param::num("l", "Straight length", 0.0, 3.0, 0.01, 1.8)],
            stadium,
        ),
        spec(
            "squircle",
            "Squircle",
            CURVED,
            &[],
            &["Lamé squircle"],
            "The curve x⁴ + y⁴ = r⁴, between a square and a circle. Area 4r²·Γ(5/4)²/Γ(3/2).",
            vec![Param::num("r", "Radius", 0.3, 2.0, 0.01, 1.4)],
            squircle,
        ),
        spec(
            "superellipse",
            "Superellipse",
            CURVED,
            &[],
            &["Lamé curve"],
            "The curve |x/a|ⁿ + |y/b|ⁿ = 1. Area 4ab·Γ(1 + 1/n)²/Γ(1 + 2/n). Piet Hein used n = 2.5.",
            vec![Param::num("a", "Semi-axis a", 0.3, 2.0, 0.01, 1.6), Param::num("b", "Semi-axis b", 0.3, 2.0, 0.01, 1.2), Param::num("n", "Exponent n", 0.5, 12.0, 0.01, 2.5)],
            superellipse,
        ),
        spec(
            "reuleaux-triangle",
            "Reuleaux triangle",
            CURVED,
            &[],
            &["Reuleaux"],
            "Three arcs, each centred on the opposite corner of an equilateral triangle. Every width is the same; of all such curves it has the least area, (π − √3)w²/2.",
            vec![Param::num("w", "Width", 0.5, 3.5, 0.01, 2.6)],
            reuleaux,
        ),
        spec(
            "arbelos",
            "Arbelos",
            CURVED,
            &[],
            &["shoemaker's knife"],
            "A half disc with two smaller half discs removed along its diameter. Archimedes showed its area equals the circle on the half chord CD.",
            vec![Param::num("d", "Diameter", 1.0, 4.0, 0.01, 3.2), Param::num("c", "Split point", 0.05, 0.95, 0.001, 0.38)],
            arbelos,
        ),
        spec(
            "salinon",
            "Salinon",
            CURVED,
            &[],
            &["salt cellar"],
            "Archimedes' salt cellar: a half disc, two equal half discs removed, one half disc added below. Its area equals the circle on its axis of symmetry, π(R − r)².",
            vec![Param::num("r1", "Outer radius R", 0.5, 2.0, 0.01, 1.6), Param::num("r2", "Small radius r", 0.05, 0.95, 0.01, 0.45)],
            salinon,
        ),
        spec("trefoil", "Trefoil", CURVED, &[SYMBOLS], &["Gothic trefoil"], "Three overlapping circles round a centre, as in Gothic tracery. Its boundary is three exact arcs.", foil_params(0.8, 0.75), |p| foil(p, 3)),
        spec("quatrefoil", "Quatrefoil", CURVED, &[SYMBOLS], &["Gothic quatrefoil"], "Four overlapping circles round a centre, as in Gothic tracery. Its boundary is four exact arcs.", foil_params(0.85, 0.65), |p| foil(p, 4)),
        spec("cinquefoil", "Cinquefoil", CURVED, &[SYMBOLS], &["Gothic cinquefoil"], "Five overlapping circles round a centre, as in Gothic tracery. Its boundary is five exact arcs.", foil_params(0.95, 0.62), |p| foil(p, 5)),
        spec(
            "mandorla",
            "Mandorla",
            CURVED,
            &[SYMBOLS],
            &["almond"],
            "The almond-shaped frame of a vesica piscis, as around figures in medieval art: a lens with a smaller lens on the same centres taken out.",
            vec![Param::num("r", "Radius", 0.8, 2.5, 0.01, 1.6), Param::num("d", "Distance between centres", 0.2, 3.0, 0.01, 1.6), Param::num("t", "Frame width", 0.02, 0.6, 0.01, 0.16)],
            mandorla,
        ),
        spec(
            "triquetra",
            "Triquetra",
            CURVED,
            &[SYMBOLS],
            &["trinity knot"],
            "Three circles, each through the other two centres. The parts covered by exactly two circles form three pointed loops of total area πr²/2.",
            vec![Param::num("r", "Radius", 0.5, 2.0, 0.01, 1.4)],
            triquetra,
        ),
    ]
}

fn ellipse(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let a = p.f("a");
    let mut bb = p.f("b");
    if bb > a {
        bb = a;
        b.note("b was kept no larger than a.");
    }
    let f = |t: f64| DVec2::new(a * t.cos(), bb * t.sin());
    let mut pts = adapt(&f, 0.0, TAU, 256, 1e-4);
    pts.pop();
    draw_poly(&mut b, &pts);
    let c = (a * a - bb * bb).sqrt();
    let e = c / a;
    faint_seg(&mut b, DVec2::new(-a, 0.0), DVec2::new(a, 0.0));
    faint_seg(&mut b, DVec2::new(0.0, -bb), DVec2::new(0.0, bb));
    for s in [-1.0, 1.0] {
        mark(&mut b, DVec2::new(s * c, 0.0), 0.035);
    }
    // Two focal radii to one point: they add to 2a.
    let q = f(1.1);
    faint_seg(&mut b, DVec2::new(-c, 0.0), q);
    faint_seg(&mut b, DVec2::new(c, 0.0), q);
    if e > 0.2 && a / e < 3.5 {
        for s in [-1.0, 1.0] {
            faint_seg(&mut b, DVec2::new(s * a / e, -1.2 * bb), DVec2::new(s * a / e, 1.2 * bb));
        }
    }
    b.fact(Fact::len("Semi-major axis a", a));
    b.fact(Fact::len("Semi-minor axis b", bb));
    b.fact(Fact::len("Focal distance c", c).exact("√(a² − b²)"));
    b.fact(Fact::num("Eccentricity e", e).exact("c/a"));
    b.fact(Fact::area("Area", PI * a * bb).exact("πab"));
    b.fact(Fact::len("Perimeter", ellipse_perimeter(a, bb)).exact("4a·E(e), by the arithmetic–geometric mean"));
    b.fact(Fact::len("Latus rectum", 2.0 * bb * bb / a).exact("2b²/a"));
    if e > 0.0 {
        b.fact(Fact::len("Directrices x = ±a/e", a / e).exact("a²/c"));
    }
    b.fact(Fact::text("Foci", &format!("(±{}, 0)", g(c))));
    b
}

fn sector(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let (r, t) = (p.f("r"), p.f("ang").to_radians());
    let a0 = FRAC_PI_2 - 0.5 * t;
    let raw = vec![Piece::Seg(DVec2::ZERO, polar(r, a0)), arc(DVec2::ZERO, r, a0, a0 + t), Piece::Seg(polar(r, a0 + t), DVec2::ZERO)];
    let o = centre_of(&raw);
    let l = place(&raw, 0.0, o);
    draw_region(&mut b, &l, &[]);
    angle_arc(&mut b, o, polar(1.0, a0), polar(1.0, a0 + t), 0.2 * r);
    b.fact(Fact::deg("Angle θ", t));
    b.fact(Fact::area("Area", loop_area(&l)).exact("θr²/2"));
    b.fact(Fact::len("Arc length", r * t).exact("rθ"));
    b.fact(Fact::len("Perimeter", loop_len(&l)).exact("r(θ + 2)"));
    b.fact(Fact::len("Chord", 2.0 * r * (0.5 * t).sin()).exact("2r·sin(θ/2)"));
    b
}

fn segment(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let (r, t) = (p.f("r"), p.f("ang").to_radians());
    let a0 = FRAC_PI_2 - 0.5 * t;
    let raw = vec![arc(DVec2::ZERO, r, a0, a0 + t), Piece::Seg(polar(r, a0 + t), polar(r, a0))];
    let o = centre_of(&raw);
    let l = place(&raw, 0.0, o);
    draw_region(&mut b, &l, &[]);
    faint_circle(&mut b, o, r);
    faint_seg(&mut b, o, o + polar(r, a0));
    faint_seg(&mut b, o, o + polar(r, a0 + t));
    b.fact(Fact::deg("Central angle θ", t));
    b.fact(Fact::area("Area", loop_area(&l)).exact("r²(θ − sin θ)/2"));
    b.fact(Fact::len("Chord", 2.0 * r * (0.5 * t).sin()).exact("2r·sin(θ/2)"));
    b.fact(Fact::len("Height (sagitta)", r * (1.0 - (0.5 * t).cos())).exact("r(1 − cos(θ/2))"));
    b.fact(Fact::len("Arc length", r * t).exact("rθ"));
    b.fact(Fact::len("Perimeter", loop_len(&l)).exact("rθ + 2r·sin(θ/2)"));
    b
}

fn quadrant(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let r = p.f("r");
    let o = DVec2::splat(-0.5 * r);
    let l = vec![Piece::Seg(o, o + DVec2::X * r), arc(o, r, 0.0, FRAC_PI_2), Piece::Seg(o + DVec2::Y * r, o)];
    draw_region(&mut b, &l, &[]);
    right_mark(&mut b, o, DVec2::X, DVec2::Y, 0.15);
    b.fact(Fact::area("Area", loop_area(&l)).exact("πr²/4"));
    b.fact(Fact::len("Perimeter", loop_len(&l)).exact("r(2 + π/2)"));
    b.fact(Fact::len("Arc length", FRAC_PI_2 * r).exact("πr/2"));
    b.fact(Fact::len("Centroid from each straight side", 4.0 * r / (3.0 * PI)).exact("4r/(3π)"));
    b
}

fn annulus(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let rr = p.f("r1");
    let r = p.f("r2").min(0.97 * rr);
    draw_region(&mut b, &[arc(DVec2::ZERO, rr, 0.0, TAU)], &[vec![arc(DVec2::ZERO, r, 0.0, TAU)]]);
    let c = (rr * rr - r * r).sqrt();
    accent_seg(&mut b, DVec2::new(-c, r), DVec2::new(c, r));
    b.fact(Fact::area("Area", PI * (rr * rr - r * r)).exact("π(R² − r²)"));
    b.fact(Fact::len("Tangent chord c", 2.0 * c).exact("2√(R² − r²)"));
    b.fact(Fact::area("Area from the chord alone", PI * c * c).exact("π(c/2)²"));
    b.fact(Fact::len("Width", rr - r).exact("R − r"));
    b.note("The amber chord of the outer circle touches the inner circle. Its length alone fixes the area, whatever the two radii.");
    b
}

fn lune(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let r = p.f("r");
    if p.u("kind") == 0 {
        // Semicircle on the chord AB of a quadrant, minus the quadrant's arc.
        let (rr, r2, d) = (r / 2f64.sqrt(), r, r / 2f64.sqrt());
        let raw = crescent_loop(rr, r2, d);
        let o = DVec2::new(0.0, -0.25 * r);
        let l = place(&raw, -FRAC_PI_2, o);
        draw_region(&mut b, &l, &[]);
        let ctr = rot(DVec2::new(d, 0.0), -FRAC_PI_2) + o;
        let (pa, pb) = (ctr + polar(r, 0.75 * PI), ctr + polar(r, 0.25 * PI));
        b.lines.push(faint(lift(&[ctr, pa, pb]), true));
        faint_circle(&mut b, ctr, r);
        b.fact(Fact::area("Area", loop_area(&l)).exact("r²/2, the area of the triangle OAB"));
        b.fact(Fact::area("Triangle OAB", 0.5 * r * r));
        b.fact(Fact::len("Perimeter", loop_len(&l)).exact("πr(1/√2 + 1/2): a half circle of radius r/√2 and a quarter circle of radius r"));
        b.note("Hippocrates of Chios (about 440 BC): the lune between the half circle on AB and the arc AB of the quarter circle has the same area as the triangle OAB.");
    } else {
        let r2 = p.f("r2");
        let d = p.f("d").clamp((r - r2).abs() + 0.02, r + r2 - 0.02);
        let l = crescent_loop(r, r2, d);
        draw_region(&mut b, &l, &[]);
        faint_circle(&mut b, DVec2::new(d, 0.0), r2);
        b.fact(Fact::area("Area", loop_area(&l)).exact(&format!("πR² − lens, lens = {LENS_FORM}")));
        b.fact(Fact::len("Perimeter", loop_len(&l)).exact("sum of the two arcs"));
    }
    b
}

/// The overlap of two discs of radius `r` with centres (±d/2, 0).
fn lens_loop(r: f64, d: f64) -> Vec<Piece> {
    let h = (r * r - 0.25 * d * d).max(0.0).sqrt();
    let al = h.atan2(0.5 * d);
    vec![arc(DVec2::new(-0.5 * d, 0.0), r, -al, al), arc(DVec2::new(0.5 * d, 0.0), r, PI - al, PI + al)]
}

fn lens(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let r = p.f("r");
    let d = p.f("d").min(1.98 * r);
    let l = lens_loop(r, d);
    draw_region(&mut b, &l, &[]);
    for s in [-0.5, 0.5] {
        faint_circle(&mut b, DVec2::new(s * d, 0.0), r);
        mark(&mut b, DVec2::new(s * d, 0.0), 0.03);
    }
    let h = (r * r - 0.25 * d * d).sqrt();
    b.fact(Fact::area("Area", loop_area(&l)).exact("2r²·acos(d/2r) − (d/2)·√(4r² − d²)"));
    b.fact(Fact::len("Perimeter", loop_len(&l)).exact("4r·acos(d/2r)"));
    b.fact(Fact::len("Height", 2.0 * h).exact("√(4r² − d²)"));
    b.fact(Fact::len("Width", 2.0 * r - d).exact("2r − d"));
    if (d - r).abs() < 1e-9 {
        b.fact(Fact::text("Vesica piscis", "yes: each circle passes through the other's centre"));
        b.fact(Fact::area("Vesica area", r * r * (2.0 * PI / 3.0 - 0.75f64.sqrt())).exact("r²(2π/3 − √3/2)"));
        b.fact(Fact::num("Height ÷ width", 3f64.sqrt()).exact("√3"));
    }
    b
}

fn stadium(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let (r, l) = (p.f("r"), p.f("l"));
    let h = 0.5 * l;
    let lp = vec![
        Piece::Seg(DVec2::new(-h, -r), DVec2::new(h, -r)),
        arc(DVec2::new(h, 0.0), r, -FRAC_PI_2, FRAC_PI_2),
        Piece::Seg(DVec2::new(h, r), DVec2::new(-h, r)),
        arc(DVec2::new(-h, 0.0), r, FRAC_PI_2, 1.5 * PI),
    ];
    draw_region(&mut b, &lp, &[]);
    b.fact(Fact::area("Area", loop_area(&lp)).exact("πr² + 2rL"));
    b.fact(Fact::len("Perimeter", loop_len(&lp)).exact("2πr + 2L"));
    b
}

fn squircle(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let r = p.f("r");
    draw_poly(&mut b, &superellipse_pts(r, r, 4.0));
    faint_circle(&mut b, DVec2::ZERO, r);
    b.lines.push(faint(lift(&[DVec2::new(-r, -r), DVec2::new(r, -r), DVec2::new(r, r), DVec2::new(-r, r)]), true));
    b.fact(Fact::area("Area", superellipse_area(r, r, 4.0)).exact("4r²·Γ(5/4)²/Γ(3/2) = Γ(1/4)²·r²/(2√π)"));
    b.fact(Fact::len("Perimeter (by quadrature)", 4.0 * superellipse_quarter(r, r, 4.0)));
    b.fact(Fact::len("Diagonal half-width", r * 0.5f64.powf(0.25)).exact("r/⁴√2"));
    b
}

fn superellipse(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let (a, bb, n) = (p.f("a"), p.f("b"), p.f("n"));
    draw_poly(&mut b, &superellipse_pts(a, bb, n));
    b.lines.push(faint(lift(&[DVec2::new(-a, -bb), DVec2::new(a, -bb), DVec2::new(a, bb), DVec2::new(-a, bb)]), true));
    b.fact(Fact::num("Exponent n", n));
    b.fact(Fact::area("Area", superellipse_area(a, bb, n)).exact("4ab·Γ(1 + 1/n)²/Γ(1 + 2/n)"));
    b.fact(Fact::len("Perimeter (by quadrature)", 4.0 * superellipse_quarter(a, bb, n)));
    b.fact(Fact::text(
        "Shape",
        if n < 1.0 {
            "star-like, concave sides"
        } else if n == 1.0 {
            "a rhombus"
        } else if n < 2.0 {
            "between a rhombus and an ellipse"
        } else if n == 2.0 {
            "an ellipse"
        } else {
            "between an ellipse and a rectangle"
        },
    ));
    b
}

fn reuleaux(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let w = p.f("w");
    let v: Vec<DVec2> = (0..3).map(|i| polar(w / 3f64.sqrt(), FRAC_PI_2 + TAU * i as f64 / 3.0)).collect();
    let l = ccw(vec![arc_short(v[0], v[1], v[2]), arc_short(v[1], v[2], v[0]), arc_short(v[2], v[0], v[1])]);
    draw_region(&mut b, &l, &[]);
    b.lines.push(faint(lift(&v), true));
    b.fact(Fact::len("Width (in every direction)", w));
    b.fact(Fact::area("Area", loop_area(&l)).exact("(π − √3)·w²/2"));
    b.fact(Fact::len("Perimeter", loop_len(&l)).exact("πw (Barbier: every curve of constant width w)"));
    b.fact(Fact::deg("Corner angle", 2.0 * PI / 3.0).exact("120°"));
    b.note("Of all curves of constant width w, the Reuleaux triangle has the least area (Blaschke–Lebesgue).");
    b
}

fn arbelos(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let d = p.f("d");
    let rr = 0.5 * d;
    let c = p.f("c");
    let (r1, r2) = (c * rr, (1.0 - c) * rr);
    let o = DVec2::new(0.0, -0.25 * d);
    let (m1, m2) = (o + DVec2::new(-rr + r1, 0.0), o + DVec2::new(rr - r2, 0.0));
    let l = vec![arc(o, rr, 0.0, PI), arc(m1, r1, PI, 0.0), arc(m2, r2, PI, 0.0)];
    draw_region(&mut b, &l, &[]);
    let cx = -rr + 2.0 * r1;
    let cd = (4.0 * r1 * r2).sqrt();
    let pc = o + DVec2::new(cx, 0.0);
    accent_seg(&mut b, pc, pc + DVec2::new(0.0, cd));
    faint_circle(&mut b, pc + DVec2::new(0.0, 0.5 * cd), 0.5 * cd);
    faint_seg(&mut b, o - DVec2::X * rr, o + DVec2::X * rr);
    b.fact(Fact::area("Area", loop_area(&l)).exact("π·r₁·r₂ = π(CD/2)²"));
    b.fact(Fact::len("Half chord CD", cd).exact("√(AC·CB)"));
    b.fact(Fact::len("Perimeter", loop_len(&l)).exact("2πR (the two small arcs add to the large one)"));
    b.note("Archimedes, Book of Lemmas: the arbelos has the area of the circle on CD (faint), where CD is the half chord at the split point.");
    b
}

fn salinon(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let rr = p.f("r1");
    let r = p.f("r2").min(0.45 * rr);
    let o = DVec2::new(0.0, -0.5 * r);
    let l = vec![
        arc(o, rr, 0.0, PI),
        arc(o + DVec2::new(-rr + r, 0.0), r, PI, 0.0),
        arc(o, rr - 2.0 * r, PI, TAU),
        arc(o + DVec2::new(rr - r, 0.0), r, PI, 0.0),
    ];
    draw_region(&mut b, &l, &[]);
    faint_seg(&mut b, o + DVec2::new(0.0, rr), o - DVec2::new(0.0, rr - 2.0 * r));
    faint_circle(&mut b, o + DVec2::new(0.0, r), rr - r);
    b.fact(Fact::area("Area", loop_area(&l)).exact("π(R − r)², the circle on the axis of symmetry"));
    b.fact(Fact::len("Perimeter", loop_len(&l)).exact("2πR (the arcs add up to the outer circle)"));
    b.fact(Fact::len("Axis of symmetry", 2.0 * (rr - r)).exact("2(R − r)"));
    b
}

fn foil_params(c: f64, r: f64) -> Vec<Param> {
    vec![Param::num("c", "Centre distance", 0.3, 1.5, 0.01, c), Param::num("r", "Lobe radius", 0.2, 1.5, 0.01, r)]
}

/// The union of n discs of radius ρ centred on a circle of radius c (and the
/// polygon of their centres): its boundary is n outer arcs.
pub(super) fn foil_loop(n: usize, c: f64, rho: f64) -> (Vec<Piece>, Vec<DVec2>, f64) {
    let nf = n as f64;
    let rho = rho.max(1.02 * c * (PI / nf).sin());
    let pdist = c * (PI / nf).cos() + (rho * rho - (c * (PI / nf).sin()).powi(2)).sqrt();
    let cen: Vec<DVec2> = (0..n).map(|k| polar(c, FRAC_PI_2 + TAU * k as f64 / nf)).collect();
    let tips: Vec<DVec2> = (0..n).map(|k| polar(pdist, FRAC_PI_2 + TAU * (k as f64 + 0.5) / nf)).collect();
    let l = (0..n).map(|k| arc_to(cen[k], tips[(k + n - 1) % n], tips[k], true)).collect();
    (l, cen, rho)
}

fn foil(p: &P, n: usize) -> Built {
    let mut b = Built::new(Kind::Flat);
    let c = p.f("c");
    let (l, cen, rho) = foil_loop(n, c, p.f("r"));
    if rho > p.f("r") {
        b.note("The lobe radius was raised so that neighbouring circles overlap.");
    }
    draw_region(&mut b, &l, &[]);
    for q in &cen {
        faint_circle(&mut b, *q, rho);
    }
    b.lines.push(faint(lift(&cen), true));
    let nf = n as f64;
    let pd = l[0].end().length();
    let beta = match l[0] {
        Piece::Arc { a0, a1, .. } => a1 - a0,
        _ => 0.0,
    };
    b.fact(Fact::count("Lobes", n as i64));
    b.fact(Fact::area("Area", loop_area(&l)).exact("n·c·p·sin(π/n) + (n/2)·β·ρ², p = c·cos(π/n) + √(ρ² − c²·sin²(π/n))"));
    b.fact(Fact::area("Area from the formula", nf * c * pd * (PI / nf).sin() + 0.5 * nf * beta * rho * rho));
    b.fact(Fact::len("Perimeter", loop_len(&l)).exact("n·β·ρ"));
    b.fact(Fact::deg("Arc of each lobe β", beta));
    b.fact(Fact::len("Cusp distance from the centre p", pd));
    b
}

fn mandorla(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let r = p.f("r");
    let d = p.f("d").min(1.9 * r);
    let t = p.f("t").min(0.45 * (2.0 * r - d));
    let outer = lens_loop(r, d);
    let inner = lens_loop(r - t, d);
    draw_region(&mut b, &outer, &[inner.clone()]);
    for s in [-0.5, 0.5] {
        faint_circle(&mut b, DVec2::new(s * d, 0.0), r);
    }
    let area = loop_area(&outer) - loop_area(&inner);
    b.fact(Fact::area("Area of the frame", area).exact("lens(r, d) − lens(r − t, d), lens(r, d) = 2r²·acos(d/2r) − (d/2)√(4r² − d²)"));
    b.fact(Fact::area("Area inside the frame", loop_area(&inner)));
    b.fact(Fact::len("Height", 2.0 * (r * r - 0.25 * d * d).sqrt()).exact("√(4r² − d²)"));
    b.fact(Fact::len("Width", 2.0 * r - d).exact("2r − d"));
    b.note("Both edges of the frame are arcs about the same two centres, so the frame has the same width all round except at the points.");
    b
}

/// Loop of the region inside discs `p` and `q` but outside disc `r` (three
/// circles of radius |p − q|, each through the others' centres).
fn triquetra_loop(p: DVec2, q: DVec2, r: DVec2) -> Vec<Piece> {
    let x = p + q - r;
    ccw(vec![arc_short(p, x, q), arc_short(r, q, p), arc_short(q, p, x)])
}

fn triquetra(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let r = p.f("r");
    let c: Vec<DVec2> = (0..3).map(|i| polar(r / 3f64.sqrt(), FRAC_PI_2 + TAU * i as f64 / 3.0)).collect();
    let mut total = 0.0;
    let mut len = 0.0;
    for (i, j, k) in [(0, 1, 2), (1, 2, 0), (2, 0, 1)] {
        let l = triquetra_loop(c[i], c[j], c[k]);
        total += loop_area(&l);
        len += loop_len(&l);
        draw_region(&mut b, &l, &[]);
    }
    for q in &c {
        faint_circle(&mut b, *q, r);
    }
    b.fact(Fact::area("Area", total).exact("πr²/2: three lenses r²(2π/3 − √3/2) less three Reuleaux triangles (π − √3)r²/2"));
    b.fact(Fact::len("Length of all edges", len).exact("2πr"));
    b.fact(Fact::count("Loops", 3));
    b.note("The open curved triangle in the middle is covered by all three circles; the loops are the parts covered by exactly two.");
    b
}

// ------------------------------------------------------------- star polygons

/// The star polygon {n/k} with circumradius `r`: the filled region as it
/// looks (the union, a 2n-gon) and the true path, which for gcd(n, k) = d > 1
/// is d separate polygons {(n/d)/(k/d)}.
pub(super) fn star_polygon(b: &mut Built, n: u64, k: u64, r: f64) {
    let nf = n as f64;
    let kf = k as f64;
    let rho = r * (PI * kf / nf).cos() / (PI * (kf - 1.0) / nf).cos();
    let v = |j: u64| polar(r, FRAC_PI_2 + TAU * (j % n) as f64 / nf);
    let fill = star_outline(n as usize, r, rho);
    b.mesh.region(&fill, &[], 0.0);
    let d = gcd(n, k);
    for c in 0..d {
        let path: Vec<DVec2> = (0..n / d).map(|i| v(c + i * k)).collect();
        b.lines.push(ink(lift(&path), true));
    }
    faint_circle(b, DVec2::ZERO, r);
    let top = v(0);
    angle_arc(b, top, v(k) - top, v(n - k) - top, 0.22 * r);
    let chord = 2.0 * r * (PI * kf / nf).sin();
    let seg = (r * r + rho * rho - 2.0 * r * rho * (PI / nf).cos()).sqrt();
    let filled = nf * r * r * (PI / nf).sin() * (PI * kf / nf).cos() / (PI * (kf - 1.0) / nf).cos();
    let sym = if d > 1 { format!("{{{n}/{k}}} = {d}{{{}/{}}}", n / d, k / d) } else { format!("{{{n}/{k}}}") };
    let sym = sym.replace("/1}", "}");
    let num = 180 * (n - 2 * k);
    let g0 = gcd(num, n);
    b.fact(Fact::text("Schläfli symbol", &sym));
    if d > 1 {
        b.fact(Fact::text("Made of", &format!("{d} overlapping regular {} with {} vertices each", if k / d == 1 { "polygons" } else { "stars" }, n / d)));
    }
    b.fact(Fact::count("Vertices", n as i64));
    b.fact(Fact::count("Density", k as i64));
    b.fact(Fact::deg("Point angle", PI * (nf - 2.0 * kf) / nf).exact(&format!("180°·(n − 2k)/n = {}°", exact_decimal(num / g0, n / g0))));
    b.fact(Fact::len("Circumradius R", r));
    b.fact(Fact::len("Inner radius ρ", rho).exact("R·cos(kπ/n)/cos((k − 1)π/n)"));
    b.fact(Fact::len("Edge (full chord)", chord).exact("2R·sin(kπ/n)"));
    b.fact(Fact::len("Path length", nf * chord).exact("2nR·sin(kπ/n)"));
    b.fact(Fact::area("Filled area (as it looks)", filled).exact("n·R²·sin(π/n)·cos(kπ/n)/cos((k − 1)π/n)"));
    b.fact(Fact::area("Area counted with winding number", 0.5 * nf * r * r * (TAU * kf / nf).sin()).exact("(n/2)·R²·sin(2πk/n)"));
    b.fact(Fact::len("Outline perimeter", 2.0 * nf * seg).exact("2n·√(R² + ρ² − 2Rρ·cos(π/n))"));
    if n == 5 && k == 2 {
        b.fact(Fact::num("Edge ÷ its longer part", chord / (chord - seg)).exact("φ = (1 + √5)/2: the crossings cut each edge in the golden ratio"));
    }
}

fn star_choice(p: &P, n: u64, ks: &[u64]) -> Built {
    let mut b = Built::new(Kind::Flat);
    let k = if ks.len() > 1 { ks[p.u("k").min(ks.len() - 1)] } else { ks[0] };
    star_polygon(&mut b, n, k, p.f("r"));
    b
}

fn general_star(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let n = p.u("n").max(5) as u64;
    let k = (p.u("k") as u64).clamp(2, (n - 1) / 2);
    if k != p.u("k") as u64 {
        b.note("The step was kept between 2 and (n − 1)/2.");
    }
    star_polygon(&mut b, n, k, p.f("r"));
    b
}

fn star_specs() -> Vec<Spec> {
    let rp = || Param::num("r", "Circumradius", 0.5, 2.5, 0.01, 1.6);
    let with = |opts: &'static [&'static str]| vec![Param::choice("k", "Kind", opts, 0), rp()];
    vec![
        spec("pentagram", "Pentagram", STARS, &[], &["{5/2}", "pentacle", "pentangle"], "The five-pointed star {5/2}: the diagonals of a regular pentagon. Its points have angles of 36° and its crossings cut every edge in the golden ratio.", vec![rp()], |p| star_choice(p, 5, &[2])),
        spec("hexagram", "Hexagram", STARS, &[], &["{6/2}", "star of David"], "The six-pointed star {6/2}: two equilateral triangles, one turned 60° against the other.", vec![rp()], |p| star_choice(p, 6, &[2])),
        spec("heptagram", "Heptagram", STARS, &[], &["septagram", "{7/2}", "{7/3}"], "A seven-pointed star: {7/2} joins every second vertex of a heptagon, {7/3} every third.", with(&["{7/2}", "{7/3}"]), |p| star_choice(p, 7, &[2, 3])),
        spec("octagram", "Octagram", STARS, &[], &["{8/3}", "{8/2}", "star of Lakshmi"], "An eight-pointed star: {8/3} is one path; {8/2} is two squares turned 45°.", with(&["{8/3}", "{8/2}"]), |p| star_choice(p, 8, &[3, 2])),
        spec("enneagram", "Enneagram", STARS, &[], &["nonagram", "{9/2}", "{9/4}", "{9/3}"], "A nine-pointed star: {9/2}, {9/4}, or {9/3}, which is three equilateral triangles.", with(&["{9/2}", "{9/4}", "{9/3}"]), |p| star_choice(p, 9, &[2, 4, 3])),
        spec("decagram", "Decagram", STARS, &[], &["{10/3}", "{10/4}"], "A ten-pointed star: {10/3} is one path; {10/4} is two pentagrams.", with(&["{10/3}", "{10/4}"]), |p| star_choice(p, 10, &[3, 4])),
        spec(
            "star-polygon",
            "Star polygon",
            STARS,
            &[],
            &["{n/k}", "regular star polygon"],
            "The regular star polygon {n/k}: n points on a circle, each joined to the k-th one along. When n and k share a factor d it is d smaller stars or polygons laid over each other.",
            vec![Param::int("n", "Points n", 5, 60, 7), Param::int("k", "Step k", 2, 29, 3), rp()],
            general_star,
        ),
    ]
}

// ------------------------------------------------------- symbols and forms

fn symbol_specs() -> Vec<Spec> {
    vec![
        spec(
            "chevron",
            "Chevron",
            SYMBOLS,
            &[],
            &["caret band"],
            "A V-shaped band. Each arm is a parallelogram, so the area is exactly width × thickness.",
            vec![Param::num("w", "Width", 0.5, 4.0, 0.01, 2.8), Param::num("h", "Height", 0.3, 3.0, 0.01, 1.6), Param::num("t", "Thickness", 0.05, 1.5, 0.01, 0.5)],
            chevron,
        ),
        spec(
            "lozenge",
            "Lozenge",
            SYMBOLS,
            &[QUADS],
            &["◊"],
            "A rhombus standing on its point; in heraldry, one whose acute angles are 45°.",
            vec![Param::num("a", "Side", 0.5, 3.0, 0.01, 2.0), Param::num("ang", "Acute angle", 10.0, 89.0, 0.1, 45.0)],
            lozenge,
        ),
        spec(
            "greek-cross",
            "Greek cross",
            SYMBOLS,
            &[],
            &["crux immissa quadrata"],
            "A cross with four equal arms. With the span three times the bar width it is five equal squares.",
            vec![Param::num("l", "Span", 1.0, 4.0, 0.01, 3.0), Param::num("t", "Bar width", 0.1, 1.5, 0.01, 1.0)],
            greek_cross,
        ),
        spec(
            "latin-cross",
            "Latin cross",
            SYMBOLS,
            &[],
            &["crux ordinaria"],
            "A cross whose lower arm is longer than the other three. Area Ht + (W − t)t.",
            vec![Param::num("h", "Height", 1.0, 4.0, 0.01, 3.4), Param::num("w", "Span", 0.5, 3.0, 0.01, 2.0), Param::num("t", "Bar width", 0.1, 1.0, 0.01, 0.45)],
            latin_cross,
        ),
        spec(
            "gear",
            "Gear",
            SYMBOLS,
            &[],
            &["spur gear", "cog", "cogwheel"],
            "A spur gear whose tooth flanks are exact involutes of the base circle, set by tooth count, module and pressure angle. Area and perimeter come in closed form from each arc and involute.",
            vec![
                Param::int("z", "Teeth", 8, 80, 18),
                Param::num("m", "Module", 0.02, 0.4, 0.001, 0.15),
                Param::num("pa", "Pressure angle", 14.5, 30.0, 0.1, 20.0),
                Param::toggle("bore", "Bore", true),
            ],
            gear,
        ),
        spec(
            "starburst",
            "Starburst",
            SYMBOLS,
            &[],
            &["sunburst", "seal"],
            "A star with many short points, as on a price sticker. Area ρ·sin(π/n) times the sum of the point radii.",
            vec![
                Param::int("n", "Points", 6, 48, 16),
                Param::num("r", "Outer radius", 0.5, 2.5, 0.01, 1.6),
                Param::num("k", "Inner radius ÷ outer", 0.3, 0.97, 0.001, 0.8),
                Param::toggle("alt", "Alternate long and short points", false),
            ],
            starburst,
        ),
        spec(
            "shield",
            "Shield",
            SYMBOLS,
            &[],
            &["heater shield", "escutcheon"],
            "A heater shield: straight top and sides, and a point made of two arcs that continue the sides smoothly. Exact area from the arcs.",
            vec![Param::num("w", "Width", 0.8, 3.5, 0.01, 2.4), Param::num("h", "Side height", 0.0, 2.5, 0.01, 1.2), Param::num("k", "Arc radius ÷ width", 0.5, 2.0, 0.01, 1.0)],
            shield,
        ),
        spec(
            "keyhole",
            "Keyhole",
            SYMBOLS,
            &[],
            &[],
            "A circle above a widening slot. The boundary is one arc and three segments, so the area is exact.",
            vec![
                Param::num("r", "Radius", 0.2, 1.5, 0.01, 0.75),
                Param::num("a", "Slot top width", 0.1, 2.5, 0.01, 0.55),
                Param::num("b", "Slot bottom width", 0.1, 3.0, 0.01, 1.1),
                Param::num("l", "Slot length", 0.3, 3.0, 0.01, 1.9),
            ],
            keyhole,
        ),
        spec(
            "hourglass",
            "Hourglass",
            SYMBOLS,
            &[],
            &["sand glass"],
            "Two triangles meeting at a narrow waist. Area (w + n)h/2 for width w, waist n and height h.",
            vec![Param::num("w", "Width", 0.5, 3.5, 0.01, 2.2), Param::num("h", "Height", 0.5, 4.0, 0.01, 3.0), Param::num("n", "Waist", 0.0, 1.5, 0.01, 0.2)],
            hourglass,
        ),
        spec(
            "bowtie",
            "Bowtie",
            SYMBOLS,
            &[],
            &["bow tie"],
            "Two wings joined by a knot. Area (w − k)(h + kₕ)/2 + k·kₕ.",
            vec![
                Param::num("w", "Width", 1.0, 4.0, 0.01, 3.2),
                Param::num("h", "Height", 0.4, 3.0, 0.01, 1.8),
                Param::num("k", "Knot width", 0.05, 1.5, 0.01, 0.45),
                Param::num("kh", "Knot height", 0.05, 2.0, 0.01, 0.6),
            ],
            bowtie,
        ),
        spec(
            "kidney",
            "Kidney",
            SYMBOLS,
            &[],
            &["bean", "bean curve"],
            "The bean curve x⁴ + x²y² + y⁴ = x(x² + y²), a quartic with a dimple where it passes through the origin. Its area is found by quadrature.",
            vec![Param::num("s", "Size", 0.5, 4.0, 0.01, 2.8)],
            kidney,
        ),
        spec(
            "zigzag",
            "Zigzag",
            SYMBOLS,
            &[],
            &["zig-zag"],
            "A band that turns back and forth at sharp corners. Every vertical cut has the same length t, so the area is exactly width × t.",
            vec![
                Param::num("w", "Width", 0.5, 4.0, 0.01, 3.2),
                Param::int("n", "Teeth", 1, 20, 4),
                Param::num("a", "Amplitude", 0.0, 2.0, 0.01, 0.8),
                Param::num("t", "Thickness", 0.02, 1.0, 0.01, 0.3),
            ],
            zigzag,
        ),
        spec(
            "wave",
            "Wave",
            SYMBOLS,
            &[],
            &["sine wave band"],
            "A band between two copies of a sine curve. Every vertical cut is t long, so the area is exactly width × t; the curve's length needs quadrature.",
            vec![
                Param::num("w", "Width", 0.5, 4.0, 0.01, 3.2),
                Param::num("lam", "Wavelength", 0.2, 4.0, 0.01, 1.6),
                Param::num("a", "Amplitude", 0.0, 1.5, 0.01, 0.5),
                Param::num("t", "Thickness", 0.02, 1.0, 0.01, 0.3),
            ],
            wave,
        ),
        spec("lightning-bolt", "Lightning bolt", SYMBOLS, &[], &["bolt", "thunderbolt"], "A zigzag bolt drawn as a seven-sided polygon; its area is exact by the shoelace formula.", vec![Param::num("s", "Height", 1.0, 4.0, 0.01, 3.2)], lightning),
        spec(
            "speech-bubble",
            "Speech bubble",
            SYMBOLS,
            &[],
            &["speech balloon"],
            "A rounded rectangle with a pointed tail. Area wh − (4 − π)ρ² plus the tail's triangle.",
            vec![
                Param::num("w", "Width", 1.0, 4.0, 0.01, 3.2),
                Param::num("h", "Height", 0.5, 3.0, 0.01, 2.0),
                Param::num("rho", "Corner radius", 0.0, 1.0, 0.01, 0.4),
                Param::num("tail", "Tail length", 0.1, 1.5, 0.01, 0.7),
            ],
            speech_bubble,
        ),
    ]
}

fn chevron(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let (w, h) = (p.f("w"), p.f("h"));
    let t = p.f("t").min(0.95 * h);
    let v = [
        DVec2::new(0.0, h / 2.0),
        DVec2::new(-w / 2.0, -h / 2.0 + t),
        DVec2::new(-w / 2.0, -h / 2.0),
        DVec2::new(0.0, h / 2.0 - t),
        DVec2::new(w / 2.0, -h / 2.0),
        DVec2::new(w / 2.0, -h / 2.0 + t),
    ];
    draw_poly(&mut b, &v);
    b.fact(Fact::area("Area", kit::polygon_area(&v).abs()).exact("w·t"));
    b.fact(Fact::len("Perimeter", kit::polyline_length(&lift(&v), true)).exact("2t + 4√((w/2)² + (h − t)²)"));
    b.fact(Fact::deg("Angle at the point", 2.0 * (0.5 * w).atan2(h - t)).exact("2·arctan(w/(2(h − t)))"));
    b
}

fn lozenge(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let (a, t) = (p.f("a"), p.f("ang").to_radians());
    let (hx, hy) = (a * (0.5 * t).sin(), a * (0.5 * t).cos());
    let v = [DVec2::new(0.0, -hy), DVec2::new(hx, 0.0), DVec2::new(0.0, hy), DVec2::new(-hx, 0.0)];
    draw_poly(&mut b, &v);
    faint_seg(&mut b, v[0], v[2]);
    faint_seg(&mut b, v[1], v[3]);
    angle_arc(&mut b, v[0], v[1] - v[0], v[3] - v[0], 0.3);
    b.fact(Fact::deg("Acute angle θ", t));
    b.fact(Fact::area("Area", a * a * t.sin()).exact("a²·sin θ"));
    b.fact(Fact::len("Long diagonal", 2.0 * hy).exact("2a·cos(θ/2)"));
    b.fact(Fact::len("Short diagonal", 2.0 * hx).exact("2a·sin(θ/2)"));
    b.fact(Fact::len("Perimeter", 4.0 * a).exact("4a"));
    b
}

fn plus_pts(l: f64, t: f64) -> Vec<DVec2> {
    let (h, w) = (0.5 * l, 0.5 * t);
    vec![
        DVec2::new(w, -h),
        DVec2::new(w, -w),
        DVec2::new(h, -w),
        DVec2::new(h, w),
        DVec2::new(w, w),
        DVec2::new(w, h),
        DVec2::new(-w, h),
        DVec2::new(-w, w),
        DVec2::new(-h, w),
        DVec2::new(-h, -w),
        DVec2::new(-w, -w),
        DVec2::new(-w, -h),
    ]
}

fn greek_cross(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let l = p.f("l");
    let t = p.f("t").min(0.9 * l);
    draw_poly(&mut b, &plus_pts(l, t));
    let w = 0.5 * t;
    b.lines.push(faint(lift(&[DVec2::new(-w, -w), DVec2::new(w, -w), DVec2::new(w, w), DVec2::new(-w, w)]), true));
    b.fact(Fact::area("Area", 2.0 * l * t - t * t).exact("2Lt − t²"));
    b.fact(Fact::len("Perimeter", 4.0 * l).exact("4L"));
    b.fact(Fact::len("Arm length", 0.5 * (l - t)).exact("(L − t)/2"));
    if (l - 3.0 * t).abs() < 1e-9 {
        b.note("With the span three bar widths, the cross is five equal squares.");
    }
    b
}

fn latin_cross(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let h = p.f("h");
    let w = p.f("w");
    let t = p.f("t").min(0.8 * w).min(0.3 * h);
    // The upper arm as long as each side arm.
    let arm = 0.5 * (w - t);
    let top = 0.5 * h;
    let (yt, yb) = (top - arm, top - arm - t);
    let (x, xw) = (0.5 * t, 0.5 * w);
    let v = vec![
        DVec2::new(x, -top),
        DVec2::new(x, yb),
        DVec2::new(xw, yb),
        DVec2::new(xw, yt),
        DVec2::new(x, yt),
        DVec2::new(x, top),
        DVec2::new(-x, top),
        DVec2::new(-x, yt),
        DVec2::new(-xw, yt),
        DVec2::new(-xw, yb),
        DVec2::new(-x, yb),
        DVec2::new(-x, -top),
    ];
    draw_poly(&mut b, &v);
    b.fact(Fact::area("Area", kit::polygon_area(&v).abs()).exact("Ht + (W − t)t"));
    b.fact(Fact::len("Perimeter", kit::polyline_length(&lift(&v), true)).exact("2(H + W)"));
    b.fact(Fact::len("Lower arm", h - arm - t).exact("H − (W + t)/2"));
    b
}

/// The outline of a spur gear: per tooth a radial root line (when the root
/// circle is inside the base circle), an involute flank, the tip arc, the
/// mirrored flank and the root arc to the next tooth.
pub(super) fn gear_loop(z: usize, m: f64, alpha: f64) -> (Vec<Piece>, [f64; 4]) {
    let zf = z as f64;
    let r = 0.5 * m * zf;
    let rb = r * alpha.cos();
    let ra = r + m;
    let rf = r - 1.25 * m;
    let inv = |a: f64| a.tan() - a;
    let psi = PI / (2.0 * zf);
    let phi0 = -psi - inv(alpha);
    let ev = |t: f64| t - t.atan();
    let mut ta = ((ra / rb).powi(2) - 1.0).sqrt();
    if phi0 + ev(ta) > -1e-12 {
        // Pointed teeth: stop where the two flanks meet on the tooth's axis.
        let mut t = ta;
        for _ in 0..60 {
            t -= (ev(t) + phi0) / (t * t / (1.0 + t * t));
        }
        ta = t;
    }
    let ts = if rf > rb { ((rf / rb).powi(2) - 1.0).sqrt() } else { 0.0 };
    let e0 = ev(ts);
    let mut l = Vec::new();
    for i in 0..z {
        let g0 = TAU * i as f64 / zf;
        let lo = g0 + phi0;
        let hi = g0 - phi0;
        if rf < rb {
            l.push(Piece::Seg(polar(rf, lo), polar(rb, lo)));
        }
        l.push(Piece::Inv { rb, rot: lo, mirror: false, t0: ts, t1: ta });
        let (a0, a1) = (lo + ev(ta), hi - ev(ta));
        if a1 > a0 + 1e-12 {
            l.push(arc(DVec2::ZERO, rb * (1.0 + ta * ta).sqrt(), a0, a1));
        }
        l.push(Piece::Inv { rb, rot: hi, mirror: true, t0: ta, t1: ts });
        if rf < rb {
            l.push(Piece::Seg(polar(rb, hi), polar(rf, hi)));
        }
        let (b0, b1) = (hi - e0, g0 + TAU / zf + phi0 + e0);
        if b1 > b0 {
            l.push(arc(DVec2::ZERO, rf, b0, b1));
        }
    }
    (l, [r, rb, ra.min(rb * (1.0 + ta * ta).sqrt()), rf])
}

fn gear(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let z = p.u("z").max(8);
    let m = p.f("m");
    let al = p.f("pa").to_radians();
    let (l, [r, rb, ra, rf]) = gear_loop(z, m, al);
    let bore = 0.3 * rf;
    let holes = if p.b("bore") { vec![vec![arc(DVec2::ZERO, bore, 0.0, TAU)]] } else { vec![] };
    draw_region(&mut b, &l, &holes);
    faint_circle(&mut b, DVec2::ZERO, r);
    faint_circle(&mut b, DVec2::ZERO, rb);
    let area = loop_area(&l) - if p.b("bore") { PI * bore * bore } else { 0.0 };
    let zf = z as f64;
    b.fact(Fact::count("Teeth z", z as i64));
    b.fact(Fact::len("Module m", m));
    b.fact(Fact::deg("Pressure angle α", al));
    b.fact(Fact::len("Pitch diameter", 2.0 * r).exact("m·z"));
    b.fact(Fact::len("Base diameter", 2.0 * rb).exact("m·z·cos α"));
    b.fact(Fact::len("Tip diameter", 2.0 * ra).exact("m(z + 2)"));
    b.fact(Fact::len("Root diameter", 2.0 * rf).exact("m(z − 2.5)"));
    b.fact(Fact::len("Circular pitch", PI * m).exact("πm"));
    b.fact(Fact::len("Base pitch", PI * m * al.cos()).exact("πm·cos α"));
    b.fact(Fact::len("Tooth thickness on the pitch circle", PI * m / 2.0).exact("πm/2 (arc)"));
    b.fact(Fact::area("Area", area).exact("sum over the pieces: arcs ½r²Δθ + …, involutes r_b²(t₁³ − t₀³)/6"));
    b.fact(Fact::len("Perimeter of the teeth", loop_len(&l)).exact("arcs rΔθ, involutes r_b(t₁² − t₀²)/2"));
    b.note("Faint: the pitch circle and the base circle the flanks unwind from. The root is drawn as a radial line and an arc, without the fillet a cutter would leave.");
    if 2.0 * ra < m * (zf + 2.0) - 1e-9 {
        b.note("At this tooth count and pressure angle the flanks meet before the tip circle, so the teeth are pointed.");
    }
    b
}

fn starburst(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let n = p.u("n").max(3);
    let r = p.f("r");
    let rho = p.f("k") * r;
    let alt = p.b("alt");
    let outer = |i: usize| if alt && i % 2 == 1 { 0.82 * r } else { r };
    let pts: Vec<DVec2> = (0..2 * n).map(|i| polar(if i % 2 == 0 { outer(i / 2) } else { rho }, FRAC_PI_2 + PI * i as f64 / n as f64)).collect();
    draw_poly(&mut b, &pts);
    let sum: f64 = (0..n).map(outer).sum();
    b.fact(Fact::count("Points", n as i64));
    b.fact(Fact::area("Area", rho * (PI / n as f64).sin() * sum).exact("ρ·sin(π/n)·ΣRᵢ"));
    b.fact(Fact::len("Perimeter", kit::polyline_length(&lift(&pts), true)));
    b
}

fn shield(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let w = p.f("w");
    let h = p.f("h");
    let rho = p.f("k").max(0.5) * w;
    let x = 0.5 * w;
    // Arcs centred on the base line, tangent to the sides at the corners.
    let (cl, cr) = (DVec2::new(-x + rho, 0.0), DVec2::new(x - rho, 0.0));
    let depth = (rho * rho - (rho - x).powi(2)).sqrt();
    let tip = DVec2::new(0.0, -depth);
    let o = DVec2::new(0.0, 0.5 * (depth - h));
    let raw = vec![
        Piece::Seg(DVec2::new(-x, h), DVec2::new(-x, 0.0)),
        arc_to(cl, DVec2::new(-x, 0.0), tip, true),
        arc_to(cr, tip, DVec2::new(x, 0.0), true),
        Piece::Seg(DVec2::new(x, 0.0), DVec2::new(x, h)),
        Piece::Seg(DVec2::new(x, h), DVec2::new(-x, h)),
    ];
    let l: Vec<Piece> = place(&raw, 0.0, o).into_iter().filter(|q| q.length() > 1e-12).collect();
    draw_region(&mut b, &l, &[]);
    let tang = |c: DVec2| (tip - c).perp().normalize();
    let ang = PI - tang(cl).angle_to(tang(cr)).abs();
    let beta = ((rho - x) / rho).acos();
    b.fact(Fact::area("Area", loop_area(&l)).exact("wh + ρ²β − (ρ − w/2)·d, cos β = (ρ − w/2)/ρ, d = depth of the point"));
    b.fact(Fact::area("Area from the formula", w * h + rho * rho * beta - (rho - x) * depth));
    b.fact(Fact::len("Perimeter", loop_len(&l)));
    b.fact(Fact::len("Depth of the point", depth).exact("√(ρ² − (ρ − w/2)²)"));
    b.fact(Fact::deg("Angle at the point", ang));
    b
}

fn keyhole(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let r = p.f("r");
    let a = p.f("a").min(1.9 * r);
    let bw = p.f("b");
    let len = p.f("l");
    let yc = 0.5 * len;
    let c = DVec2::new(0.0, yc);
    let dy = (r * r - 0.25 * a * a).sqrt();
    let (pr, pl) = (DVec2::new(0.5 * a, yc - dy), DVec2::new(-0.5 * a, yc - dy));
    let ybot = yc - dy - len;
    let o = DVec2::new(0.0, -0.5 * (yc + r + ybot));
    let raw = vec![arc_to(c, pr, pl, true), Piece::Seg(pl, DVec2::new(-0.5 * bw, ybot)), Piece::Seg(DVec2::new(-0.5 * bw, ybot), DVec2::new(0.5 * bw, ybot)), Piece::Seg(DVec2::new(0.5 * bw, ybot), pr)];
    let l = place(&raw, 0.0, o);
    draw_region(&mut b, &l, &[]);
    let beta = 2.0 * (0.5 * a / r).asin();
    b.fact(Fact::area("Area", loop_area(&l)).exact("πr² − r²(β − sin β)/2 + (a + b)L/2, sin(β/2) = a/2r"));
    b.fact(Fact::area("Area from the formula", PI * r * r - 0.5 * r * r * (beta - beta.sin()) + 0.5 * (a + bw) * len));
    b.fact(Fact::len("Perimeter", loop_len(&l)));
    b
}

fn hourglass(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let (w, h) = (p.f("w"), p.f("h"));
    let n = p.f("n").min(0.9 * w);
    let v = [DVec2::new(-w / 2.0, -h / 2.0), DVec2::new(w / 2.0, -h / 2.0), DVec2::new(n / 2.0, 0.0), DVec2::new(w / 2.0, h / 2.0), DVec2::new(-w / 2.0, h / 2.0), DVec2::new(-n / 2.0, 0.0)];
    draw_poly(&mut b, &v);
    b.fact(Fact::area("Area", 0.5 * (w + n) * h).exact("(w + n)h/2"));
    b.fact(Fact::len("Perimeter", kit::polyline_length(&lift(&v), true)).exact("2w + 4√(((w − n)/2)² + (h/2)²)"));
    b
}

fn bowtie(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let (w, h) = (p.f("w"), p.f("h"));
    let k = p.f("k").min(0.8 * w);
    let kh = p.f("kh").min(h);
    let v = [
        DVec2::new(-w / 2.0, -h / 2.0),
        DVec2::new(-k / 2.0, -kh / 2.0),
        DVec2::new(k / 2.0, -kh / 2.0),
        DVec2::new(w / 2.0, -h / 2.0),
        DVec2::new(w / 2.0, h / 2.0),
        DVec2::new(k / 2.0, kh / 2.0),
        DVec2::new(-k / 2.0, kh / 2.0),
        DVec2::new(-w / 2.0, h / 2.0),
    ];
    draw_poly(&mut b, &v);
    for s in [-0.5, 0.5] {
        b.lines.push(ink(lift(&[DVec2::new(s * k, -kh / 2.0), DVec2::new(s * k, kh / 2.0)]), false));
    }
    b.fact(Fact::area("Area", kit::polygon_area(&v).abs()).exact("(w − k)(h + kₕ)/2 + k·kₕ"));
    b.fact(Fact::len("Perimeter", kit::polyline_length(&lift(&v), true)));
    b
}

fn kidney(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let s = p.f("s");
    // Bean curve in polar form: r = cos θ / (1 − cos²θ·sin²θ), θ in [−π/2, π/2].
    let f = move |t: f64| {
        let (sn, cs) = t.sin_cos();
        let d = 1.0 - 0.25 * (2.0 * t).sin().powi(2);
        let dd = -0.5 * (4.0 * t).sin();
        let r = cs / d;
        let dr = (-sn * d - cs * dd) / (d * d);
        (DVec2::new(r * cs, r * sn) * s, DVec2::new(dr * cs - r * sn, dr * sn + r * cs) * s)
    };
    let raw = ccw(vec![Piece::Curve(Rc::new(f), -FRAC_PI_2, FRAC_PI_2)]);
    let turned = place(&raw, -FRAC_PI_2, DVec2::ZERO);
    let o = centre_of(&turned);
    let l = place(&turned, 0.0, o);
    draw_region(&mut b, &l, &[]);
    b.fact(Fact::area("Area (by quadrature)", loop_area(&l)));
    b.fact(Fact::len("Perimeter (by quadrature)", loop_len(&l)));
    b.fact(Fact::text("Equation", "x⁴ + x²y² + y⁴ = x(x² + y²), scaled by the size"));
    b
}

fn zigzag(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let (w, n, a) = (p.f("w"), p.u("n").max(1), p.f("a"));
    let t = p.f("t");
    let top: Vec<DVec2> = (0..=2 * n).map(|i| DVec2::new(-0.5 * w + w * i as f64 / (2 * n) as f64, if i % 2 == 0 { 0.5 * a } else { -0.5 * a } + 0.5 * t)).collect();
    let mut v = top.clone();
    v.extend(top.iter().rev().map(|q| *q - DVec2::new(0.0, t)));
    draw_poly(&mut b, &v);
    let run = w / (2 * n) as f64;
    let seg = (run * run + a * a).sqrt();
    b.fact(Fact::area("Area", w * t).exact("w·t (each strip is a parallelogram with vertical side t)"));
    b.fact(Fact::area("Shoelace check", kit::polygon_area(&v).abs()));
    b.fact(Fact::len("Length of one edge line", 2.0 * n as f64 * seg).exact("2n·√((w/2n)² + a²)"));
    b.fact(Fact::deg("Angle at each tooth", 2.0 * run.atan2(a)).exact("2·arctan(w/(2na))"));
    b
}

fn wave(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let (w, lam, a, t) = (p.f("w"), p.f("lam"), p.f("a"), p.f("t"));
    let k = TAU / lam;
    let curve = move |dy: f64| move |x: f64| (DVec2::new(x, a * (k * x).sin() + dy), DVec2::new(1.0, a * k * (k * x).cos()));
    let (x0, x1) = (-0.5 * w, 0.5 * w);
    let y = |x: f64| a * (k * x).sin();
    let l = vec![
        Piece::Curve(Rc::new(curve(-0.5 * t)), x0, x1),
        Piece::Seg(DVec2::new(x1, y(x1) - 0.5 * t), DVec2::new(x1, y(x1) + 0.5 * t)),
        Piece::Curve(Rc::new(curve(0.5 * t)), x1, x0),
        Piece::Seg(DVec2::new(x0, y(x0) + 0.5 * t), DVec2::new(x0, y(x0) - 0.5 * t)),
    ];
    draw_region(&mut b, &l, &[]);
    let centre_len = quad(|x| (1.0 + (a * k * (k * x).cos()).powi(2)).sqrt(), x0, x1);
    b.fact(Fact::area("Area", w * t).exact("w·t"));
    b.fact(Fact::area("Green's theorem check", loop_area(&l)));
    b.fact(Fact::len("Length of the centre line (by quadrature)", centre_len).exact("∫√(1 + (ak·cos kx)²) dx, an elliptic integral"));
    b.fact(Fact::num("Periods shown", w / lam));
    b
}

fn lightning(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let s = p.f("s");
    let unit = [(0.38, 1.0), (0.78, 1.0), (0.56, 0.62), (0.80, 0.62), (0.24, 0.0), (0.40, 0.47), (0.18, 0.47)];
    let v: Vec<DVec2> = unit.iter().map(|&(x, y)| DVec2::new(x - 0.49, y - 0.5) * s).collect();
    draw_poly(&mut b, &v);
    b.fact(Fact::area("Area", kit::polygon_area(&v).abs()).exact("0.2782·s² (shoelace on the seven corners)"));
    b.fact(Fact::len("Perimeter", kit::polyline_length(&lift(&v), true)));
    b.fact(Fact::count("Corners", 7));
    b
}

fn speech_bubble(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let (w, h) = (p.f("w"), p.f("h"));
    let rho = p.f("rho").min(0.2 * w).min(0.5 * h - 1e-3).max(0.0);
    let tail = p.f("tail");
    let (x, y) = (0.5 * w, 0.5 * h);
    let (x1, x2) = (-0.3 * w, -0.1 * w);
    let tip = DVec2::new(-0.45 * w, -y - tail);
    let mut l = vec![Piece::Seg(DVec2::new(x2, -y), DVec2::new(x - rho, -y))];
    let corner = |l: &mut Vec<Piece>, c: DVec2, a0: f64| {
        if rho > 0.0 {
            l.push(arc(c, rho, a0, a0 + FRAC_PI_2));
        }
    };
    corner(&mut l, DVec2::new(x - rho, -y + rho), -FRAC_PI_2);
    l.push(Piece::Seg(DVec2::new(x, -y + rho), DVec2::new(x, y - rho)));
    corner(&mut l, DVec2::new(x - rho, y - rho), 0.0);
    l.push(Piece::Seg(DVec2::new(x - rho, y), DVec2::new(-x + rho, y)));
    corner(&mut l, DVec2::new(-x + rho, y - rho), FRAC_PI_2);
    l.push(Piece::Seg(DVec2::new(-x, y - rho), DVec2::new(-x, -y + rho)));
    corner(&mut l, DVec2::new(-x + rho, -y + rho), PI);
    l.push(Piece::Seg(DVec2::new(-x + rho, -y), DVec2::new(x1, -y)));
    l.push(Piece::Seg(DVec2::new(x1, -y), tip));
    l.push(Piece::Seg(tip, DVec2::new(x2, -y)));
    let l: Vec<Piece> = l.into_iter().filter(|q| q.length() > 1e-12).collect();
    draw_region(&mut b, &l, &[]);
    b.fact(Fact::area("Area", loop_area(&l)).exact("wh − (4 − π)ρ² + ½·(tail base)·(tail length)"));
    b.fact(Fact::area("Rounded rectangle", w * h - (4.0 - PI) * rho * rho).exact("wh − (4 − π)ρ²"));
    b.fact(Fact::area("Tail", 0.5 * (x2 - x1) * tail).exact("½·(tail base)·(tail length)"));
    b.fact(Fact::len("Perimeter", loop_len(&l)));
    b
}

// ---------------------------------------------------------------------- tests

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn built(id: &str, params: serde_json::Value) -> Built {
        super::super::build(id, &params).unwrap().0
    }

    fn fact(b: &Built, label: &str) -> f64 {
        b.facts.iter().find(|f| f.label == label).and_then(|f| f.value).unwrap_or_else(|| panic!("no fact {label}"))
    }

    /// Shoelace area of a dense sampling of a loop, for checking exact areas.
    fn shoelace(l: &[Piece], n: usize) -> f64 {
        let mut pts = Vec::new();
        for p in l {
            for i in 0..n {
                pts.push(p.at(i as f64 / n as f64));
            }
        }
        kit::polygon_area(&pts)
    }

    #[test]
    fn gamma_is_accurate() {
        assert!((gamma(0.5) - PI.sqrt()).abs() < 1e-14);
        assert!((gamma(5.0) - 24.0).abs() < 1e-12);
        assert!((gamma(0.25) - 3.625_609_908_221_908_3).abs() < 1e-13);
        assert!((gamma(1.0 / 3.0) - 2.678_938_534_707_747_6).abs() < 1e-13);
        assert!((gamma(1.25) - 0.906_402_477_055_477).abs() < 1e-14);
    }

    #[test]
    fn decimals_and_constructibility() {
        assert!(exact_decimal(900, 7).starts_with("128.571428571428"));
        assert_eq!(exact_decimal(4499991, 25000), "179.99964");
        assert!(constructible(17) && constructible(15) && constructible(65537 * 4) && constructible(255));
        assert!(!constructible(7) && !constructible(9) && !constructible(25) && !constructible(1_000_000));
        for x in [1e-6, 1e-3, 0.05, 0.099, 0.2] {
            let direct = 1.0 - (x as f64).sin() / x;
            assert!((one_minus_sinc(x) - direct).abs() <= 1e-15 + 1e-9 * direct, "{x}");
        }
    }

    #[test]
    fn arcs_measure_exactly() {
        // A half disc from arcs and a segment.
        let l = vec![arc(DVec2::new(0.3, -0.2), 1.3, 0.0, PI), Piece::Seg(DVec2::new(-1.0, -0.2), DVec2::new(1.6, -0.2))];
        assert!((loop_area(&l) - 0.5 * PI * 1.69).abs() < 1e-14);
        assert!((shoelace(&l, 20000) - loop_area(&l)).abs() < 1e-7);
        assert!((loop_len(&l) - (PI * 1.3 + 2.6)).abs() < 1e-14);
        // Involute: closed-form area piece equals quadrature of the drawn curve.
        let inv = Piece::Inv { rb: 0.7, rot: 0.4, mirror: true, t0: 0.2, t1: 1.1 };
        let f = Piece::Curve(
            Rc::new(|t: f64| (involute_pt(0.7, 0.4, true, t), rot(DVec2::new(0.7 * t * t.cos(), -0.7 * t * t.sin()), 0.4))),
            0.2,
            1.1,
        );
        assert!((inv.green() - f.green()).abs() < 1e-13);
        assert!((inv.length() - f.length()).abs() < 1e-13);
    }

    #[test]
    fn pentagon_mesh_matches_exact_area() {
        let b = built("pentagon", json!({}));
        let want = 0.625 * (10.0 + 2.0 * 5f64.sqrt()).sqrt() * 1.5 * 1.5;
        assert!((fact(&b, "Area") - want).abs() < 1e-13);
        assert!((b.mesh.area() - want).abs() < 1e-12);
        assert!((fact(&b, "Interior angle") - 108.0).abs() < 1e-12);
    }

    #[test]
    fn megagon_whole_and_close_up() {
        let b = built("megagon", json!({}));
        let r: f64 = 1.5;
        let n = 1e6;
        let exact = 0.5 * n * r * r * (TAU / n).sin();
        // The drawn subset lies inside the polygon, short of it by at most perimeter × bound.
        let gap = 2.0 * r * (PI * (n / 8192.0).ceil() / (2.0 * n)).sin().powi(2);
        assert!(gap < 1.2e-7);
        let short = exact - b.mesh.area();
        assert!(short >= 0.0 && short < TAU * r * gap, "{short}");
        assert!(b.segment_count() < 12_000, "{}", b.segment_count());
        assert!(b.lines.iter().all(|l| l.pts.len() <= 8192));
        assert!(b.notes.iter().any(|s| s.contains("lies within")));
        // Close on one corner: two straight edges meeting at the focus.
        let z = 1e5;
        let b = built("megagon", json!({ "zoom": z, "stretch": 1e5 }));
        let side = 2.0 * r * (PI / n).sin();
        assert!((fact(&b, "Side as drawn") - ((side * z * (PI / n).cos()).powi(2) + (side * z * 1e5 * (PI / n).sin()).powi(2)).sqrt()).abs() < 1e-9);
        // Every corner drawn maps back onto the circumcircle, so it is a true
        // vertex; a point on an edge would sit 7e-12 inside it.
        let zr = z * 1e5;
        let fq = DVec2::new(0.0, r);
        let mut corners = 0;
        for l in b.lines.iter().filter(|l| l.tone == super::super::Tone::Ink) {
            for q in &l.pts[1..l.pts.len() - 1] {
                let d = q.truncate() - fq;
                let (dt, dr) = (-d.x / z, d.y / zr);
                let off = (2.0 * r * dr + dt * dt + dr * dr) / (2.0 * r);
                assert!(off.abs() < 1e-13, "{off}");
                corners += 1;
            }
        }
        assert!(corners >= 3);
        let gap = 2.0 * r * (PI / (2.0 * n)).sin().powi(2);
        assert!((fact(&b, "Gap at an edge middle, as drawn") - gap * zr).abs() < 1e-6);
        assert!((fact(&b, "Interior angle") - (180.0 - 360.0 / n)).abs() < 1e-12);
    }

    #[test]
    fn apeirogon_angle_and_edges_are_exact() {
        for (l, t) in [(1.0, 0.37), (0.3, -1.2), (2.5, 0.0)] {
            let ap = apeirogon_verts(l, t, 1e-4);
            for i in [ap.mid - 1, ap.mid, ap.mid + 2] {
                let (a, c) = (ap.verts[i], ap.verts[i + 1]);
                let num = (a - c).length();
                let den = ((1.0 - a.dot(c)).powi(2) + a.perp_dot(c).powi(2)).sqrt();
                let d = 2.0 * (num / den).atanh();
                assert!((d - l).abs() < 1e-9, "edge {d} vs {l}");
                let w = ap.verts[i];
                let ta = edge_tangent(w, ap.verts[i + 1], ap.xs[i], ap.xs[i + 1]);
                let tb = edge_tangent(w, ap.verts[i - 1], ap.xs[i - 1], ap.xs[i]);
                let ang = ta.dot(tb).clamp(-1.0, 1.0).acos();
                assert!((ang - apeirogon_angle(l)).abs() < 1e-9, "angle {ang} vs {}", apeirogon_angle(l));
            }
        }
        // Edge points (images of the half-plane semicircle) lie on the geodesic circle,
        // which meets the boundary at right angles: |C|² = 1 + ρ².
        let ap = apeirogon_verts(0.9, 0.31, 1e-4);
        for i in [ap.mid - 3, ap.mid, ap.mid + 5] {
            let (x0, x1) = (ap.xs[i], ap.xs[i + 1]);
            let (cen, rad) = geodesic(x0, x1).unwrap();
            assert!((cen.length_squared() - 1.0 - rad * rad).abs() < 1e-9 * (1.0 + rad * rad));
            let (c, rho) = (0.5 * (x0 + x1), (0.25 * (x1 - x0) * (x1 - x0) + 1.0).sqrt());
            for j in 0..=10 {
                let t = 1f64.atan2(x0 - c) + (1f64.atan2(x1 - c) - 1f64.atan2(x0 - c)) * j as f64 / 10.0;
                let w = uhp_to_disk(c + rho * t.cos(), rho * t.sin());
                assert!(((w - cen).length() - rad).abs() < 1e-10 * rad.max(1.0));
            }
        }
        // The fill is a grid mapped from the half-plane: no triangle is folded over.
        for (l, t) in [(1.0, 0.0), (0.05, 0.3), (4.0, -2.6)] {
            let b = built("apeirogon", json!({ "len": l, "walk": t }));
            let signed: f64 = b.mesh.tri.iter().map(|tr| {
                let [p, q, w] = tr.map(|i| b.mesh.pos[i as usize].truncate());
                0.5 * (q - p).perp_dot(w - p)
            }).sum();
            assert!((b.mesh.area() - signed).abs() < 1e-9 * signed, "{l} {t}: folded");
            assert!(b.mesh.tri.len() < 300_000 && b.lines.iter().all(|ln| ln.pts.len() <= 8192));
        }
        // Whole steps of the walk give the same vertex set.
        let a = apeirogon_verts(0.8, 0.0, 1e-4);
        let b = apeirogon_verts(0.8, 2.0, 1e-4);
        assert!((a.verts[a.mid] - b.verts[b.mid]).length() < 1e-12);
    }

    fn close(a: f64, b: f64, tol: f64) {
        assert!((a - b).abs() <= tol * b.abs().max(1.0), "{a} vs {b}");
    }

    #[test]
    fn closed_forms_of_curved_shapes() {
        let s3 = 3f64.sqrt();
        let b = built("reuleaux-triangle", json!({}));
        close(fact(&b, "Area"), (PI - s3) * 2.6 * 2.6 / 2.0, 1e-13);
        close(fact(&b, "Perimeter"), PI * 2.6, 1e-13);
        close(b.mesh.area(), fact(&b, "Area"), 1e-4);
        let b = built("lens", json!({}));
        close(fact(&b, "Area"), 1.6 * 1.6 * (2.0 * PI / 3.0 - s3 / 2.0), 1e-13);
        close(lens_area(1.3, 0.9, 1.1), lens_area(0.9, 1.3, 1.1), 1e-15);
        close(loop_area(&lens_loop(1.2, 0.9)), lens_area(1.2, 1.2, 0.9), 1e-14);
        let b = built("triquetra", json!({}));
        close(fact(&b, "Area"), PI * 1.4 * 1.4 / 2.0, 1e-13);
        let b = built("salinon", json!({}));
        close(fact(&b, "Area"), PI * (1.6f64 - 0.45).powi(2), 1e-13);
        let b = built("arbelos", json!({}));
        let (r1, r2) = (0.38 * 1.6, 0.62 * 1.6);
        close(fact(&b, "Area"), PI * r1 * r2, 1e-13);
        close(fact(&b, "Perimeter"), TAU * 1.6, 1e-13);
        let b = built("lune", json!({}));
        close(fact(&b, "Area"), 0.5 * 1.8 * 1.8, 1e-13);
        let b = built("heart", json!({}));
        close(fact(&b, "Area"), 1.8 * 1.8 * (1.0 + PI / 4.0), 1e-13);
        let b = built("heart", json!({ "style": 1 }));
        let k = 1.8 / 16.0;
        close(b.mesh.area(), 180.0 * PI * k * k, 1e-4);
        let h = Piece::Curve(
            Rc::new(move |t: f64| {
                let (sn, cs) = t.sin_cos();
                (DVec2::new(16.0 * sn.powi(3), 13.0 * cs - 5.0 * (2.0 * t).cos() - 2.0 * (3.0 * t).cos() - (4.0 * t).cos()), DVec2::new(48.0 * sn * sn * cs, -13.0 * sn + 10.0 * (2.0 * t).sin() + 6.0 * (3.0 * t).sin() + 4.0 * (4.0 * t).sin()))
            }),
            0.0,
            TAU,
        );
        close(h.green().abs(), 180.0 * PI, 1e-13);
        let b = built("teardrop", json!({}));
        let (r, l): (f64, f64) = (0.9, 2.2);
        let al = (r / l).acos();
        close(fact(&b, "Area"), r * (l * l - r * r).sqrt() + r * r * (PI - al), 1e-13);
        let b = built("oval", json!({}));
        let (a, bb, rr): (f64, f64, f64) = (1.6, 1.0, 0.6);
        let big = (a * a - 2.0 * a * rr + bb * bb) / (2.0 * (bb - rr));
        let th = ((big - bb) / (a - rr)).atan();
        close(fact(&b, "Area"), (PI - 2.0 * th) * big * big + 2.0 * th * rr * rr - 2.0 * (a - rr) * (big - bb), 1e-13);
        for id in ["trefoil", "quatrefoil", "cinquefoil"] {
            let b = built(id, json!({}));
            close(fact(&b, "Area"), fact(&b, "Area from the formula"), 1e-13);
            close(b.mesh.area(), fact(&b, "Area"), 1e-4);
        }
        for id in ["keyhole", "shield"] {
            let b = built(id, json!({}));
            close(fact(&b, "Area"), fact(&b, "Area from the formula"), 1e-13);
        }
        let b = built("crescent", json!({}));
        close(fact(&b, "Area"), fact(&b, "Area check: πR² − lens"), 1e-13);
        let b = built("mandorla", json!({}));
        close(fact(&b, "Area of the frame"), lens_area(1.6, 1.6, 1.6) - lens_area(1.6 - 0.16, 1.6 - 0.16, 1.6), 1e-13);
    }

    #[test]
    fn arc_loops_agree_with_a_fine_shoelace() {
        let loops: Vec<Vec<Piece>> = vec![
            crescent_loop(1.5, 1.3, 0.7),
            lens_loop(1.2, 0.9),
            foil_loop(5, 0.95, 0.62).0,
            triquetra_loop(polar(1.0, 0.3), polar(1.0, 0.3 + TAU / 3.0), polar(1.0, 0.3 + 2.0 * TAU / 3.0)),
            gear_loop(18, 0.15, 20f64.to_radians()).0,
            gear_loop(60, 0.05, 25f64.to_radians()).0,
        ];
        for l in &loops {
            close(shoelace(l, 3000), loop_area(l), 1e-6);
            assert!(loop_area(l) > 0.0);
        }
    }

    #[test]
    fn gear_flanks_cross_the_pitch_circle_at_the_right_thickness() {
        let (z, m, al) = (18usize, 0.15, 20f64.to_radians());
        let (l, [r, rb, ..]) = gear_loop(z, m, al);
        let flank = l.iter().find_map(|p| match p {
            Piece::Inv { rot, mirror: false, .. } => Some(*rot),
            _ => None,
        });
        let p = involute_pt(rb, flank.unwrap(), false, al.tan());
        close(p.length(), r, 1e-14);
        // The flank meets the pitch circle a quarter pitch from the tooth axis: thickness πm/2.
        close(-p.to_angle() * r, PI * m / 4.0, 1e-13);
    }

    #[test]
    fn ellipse_and_superellipse_measures() {
        close(ellipse_perimeter(2.0, 1.0), 9.688_448_220_547_675, 1e-14);
        close(ellipse_perimeter(1.0, 1.0), TAU, 1e-15);
        close(ellipse_perimeter(1.0, 1e-9), 4.0, 1e-8);
        close(4.0 * superellipse_quarter(1.7, 0.9, 2.0), ellipse_perimeter(1.7, 0.9), 1e-12);
        close(superellipse_quarter(1.7, 0.9, 1.0), 1.7f64.hypot(0.9), 1e-12);
        close(superellipse_area(1.0, 1.0, 2.0), PI, 1e-14);
        close(superellipse_area(1.0, 1.0, 4.0), gamma(0.25).powi(2) / (2.0 * PI.sqrt()), 1e-13);
        for n in [0.7, 2.5, 4.0, 9.0] {
            // Area by quadrature of the curve y(x) in the first quadrant.
            let q = quad(|x: f64| 1.2 * (1.0 - (x / 1.6).powf(n)).max(0.0).powf(1.0 / n), 0.0, 1.6);
            close(4.0 * q, superellipse_area(1.6, 1.2, n), 1e-9);
            // Length by a very fine polyline of the two graph halves.
            let half = |a: f64, b: f64| {
                let m = 1_000_000;
                let x1 = a * 0.5f64.powf(1.0 / n);
                let pt = |i: usize| {
                    let x = x1 * i as f64 / m as f64;
                    DVec2::new(x, b * (1.0 - (x / a).powf(n)).max(0.0).powf(1.0 / n))
                };
                (0..m).map(|i| (pt(i + 1) - pt(i)).length()).sum::<f64>()
            };
            close(half(1.6, 1.2) + half(1.2, 1.6), superellipse_quarter(1.6, 1.2, n), if n < 1.0 { 1e-6 } else { 1e-9 });
            // The drawn outline is within drawing accuracy of it.
            let drawn = kit::polyline_length(&lift(&superellipse_pts(1.6, 1.2, n)), true);
            close(drawn, 4.0 * superellipse_quarter(1.6, 1.2, n), 1e-4);
        }
    }

    #[test]
    fn star_polygons() {
        let r: f64 = 1.6;
        let b = built("pentagram", json!({}));
        let rho = r * (2.0 * PI / 5.0).cos() / (PI / 5.0).cos();
        let inner = 2.5 * rho * rho * (2.0 * PI / 5.0).sin();
        let side = 2.0 * rho * (PI / 5.0).sin();
        let points = 5.0 * 0.5 * side * (r - rho * (PI / 5.0).cos());
        close(fact(&b, "Filled area (as it looks)"), inner + points, 1e-13);
        close(b.mesh.area(), inner + points, 1e-13);
        close(fact(&b, "Point angle"), 36.0, 1e-13);
        // The amber arc spans the point angle itself, not the reflex side.
        let arcl = b.lines.iter().find(|l| l.tone == super::super::Tone::Accent).unwrap();
        let top = DVec3::new(0.0, r, 0.0);
        let sweep: f64 = arcl.pts.windows(2).map(|w| (w[0] - top).truncate().angle_to((w[1] - top).truncate())).sum();
        close(sweep.abs().to_degrees(), 36.0, 1e-9);
        close(fact(&b, "Edge ÷ its longer part"), (1.0 + 5f64.sqrt()) / 2.0, 1e-13);
        let b = built("hexagram", json!({}));
        close(fact(&b, "Filled area (as it looks)"), 3f64.sqrt() * r * r, 1e-13);
        assert_eq!(b.lines.iter().filter(|l| l.tone == super::super::Tone::Ink).count(), 2);
        let b = built("enneagram", json!({ "k": 2 }));
        assert_eq!(b.lines.iter().filter(|l| l.tone == super::super::Tone::Ink).count(), 3);
        let b = built("star-polygon", json!({ "n": 12, "k": 5 }));
        close(fact(&b, "Point angle"), 30.0, 1e-13);
        close(b.mesh.area(), fact(&b, "Filled area (as it looks)"), 1e-12);
    }

    #[test]
    fn triangles_and_quadrilaterals() {
        let b = built("right-triangle", json!({}));
        close(fact(&b, "Hypotenuse c"), 5.0, 1e-15);
        close(fact(&b, "Area"), 6.0, 1e-14);
        close(fact(&b, "Inradius"), 1.0, 1e-14);
        close(fact(&b, "Circumradius"), 2.5, 1e-14);
        close(fact(&b, "Angle C"), 90.0, 1e-13);
        let b = built("equilateral-triangle", json!({}));
        close(fact(&b, "Area"), 3f64.sqrt() / 4.0 * 9.0, 1e-14);
        close(fact(&b, "Circumradius"), 2.0 * fact(&b, "Inradius"), 1e-14);
        for id in ["triangle", "scalene-triangle", "acute-triangle", "obtuse-triangle", "isosceles-triangle"] {
            let b = built(id, json!({}));
            close(fact(&b, "Angle A") + fact(&b, "Angle B") + fact(&b, "Angle C"), 180.0, 1e-12);
            close(b.mesh.area(), fact(&b, "Area"), 1e-13);
        }
        let b = built("obtuse-triangle", json!({}));
        assert!(fact(&b, "Angle C") > 90.0);
        let b = built("acute-triangle", json!({ "a": 4.0, "b": 1.0, "c": 1.0 }));
        for k in ["Angle A", "Angle B", "Angle C"] {
            assert!(fact(&b, k) < 90.0);
        }
        let b = built("kite", json!({}));
        let s = 0.5 * fact(&b, "Perimeter");
        close(fact(&b, "Inradius"), fact(&b, "Area") / s, 1e-13);
        close(b.mesh.area(), fact(&b, "Area"), 1e-13);
        let b = built("dart", json!({}));
        close(b.mesh.area(), fact(&b, "Area"), 1e-13);
        let b = built("parallelogram", json!({}));
        let (d1, d2) = (fact(&b, "Long diagonal"), fact(&b, "Short diagonal"));
        close(d1 * d1 + d2 * d2, 2.0 * (2.4f64 * 2.4 + 1.8 * 1.8), 1e-13);
        let b = built("isosceles-trapezoid", json!({}));
        close(b.mesh.area(), fact(&b, "Area"), 1e-13);
    }

    #[test]
    fn symbols_measure_exactly() {
        for (id, want) in [("chevron", 2.8 * 0.5), ("zigzag", 3.2 * 0.3), ("lightning-bolt", 0.2782 * 3.2 * 3.2), ("greek-cross", 2.0 * 3.0 - 1.0), ("latin-cross", 3.4 * 0.45 + (2.0 - 0.45) * 0.45)] {
            let b = built(id, json!({}));
            close(fact(&b, "Area"), want, 1e-13);
            close(b.mesh.area(), want, 1e-12);
        }
        let b = built("wave", json!({}));
        close(fact(&b, "Green's theorem check"), 3.2 * 0.3, 1e-12);
        let b = built("speech-bubble", json!({}));
        close(fact(&b, "Area"), fact(&b, "Rounded rectangle") + fact(&b, "Tail"), 1e-13);
        let b = built("gear", json!({}));
        assert!(b.mesh.area() > 0.0);
        close(b.mesh.area(), fact(&b, "Area"), 1e-3);
        let b = built("kidney", json!({}));
        close(b.mesh.area(), fact(&b, "Area (by quadrature)"), 1e-4);
    }

    /// Every name this module promises, as a spec name or another name.
    #[test]
    fn every_promised_name_is_here() {
        let want = [
            "circle", "oval", "semicircle", "triangle", "square", "rectangle", "diamond", "star", "heart", "crescent", "cross", "arrow", "ring", "teardrop",
            "equilateral triangle", "isosceles triangle", "scalene triangle", "right triangle", "acute triangle", "obtuse triangle",
            "rhombus", "rhomboid", "parallelogram", "trapezoid", "trapezium", "isosceles trapezoid", "kite", "dart", "arrowhead",
            "pentagon", "hexagon", "heptagon", "octagon", "nonagon", "decagon", "hendecagon", "dodecagon", "tridecagon", "tetradecagon", "pentadecagon",
            "hexadecagon", "heptadecagon", "octadecagon", "enneadecagon", "icosagon", "triacontagon", "tetracontagon", "pentacontagon", "hectogon",
            "chiliagon", "myriagon", "megagon", "apeirogon", "regular polygon",
            "ellipse", "sector", "segment", "quadrant", "annulus", "lune", "lens", "vesica piscis", "stadium", "pill", "squircle", "superellipse",
            "Reuleaux triangle", "arbelos", "salinon", "trefoil", "quatrefoil", "cinquefoil", "mandorla", "triquetra",
            "pentagram", "hexagram", "heptagram", "octagram", "enneagram", "decagram", "star polygon",
            "chevron", "lozenge", "Greek cross", "Latin cross", "gear", "starburst", "shield", "keyhole", "hourglass", "bowtie", "kidney", "bean", "zigzag",
            "wave", "lightning bolt", "speech bubble",
            "parabola", "hyperbola", "catenary", "cycloid", "epicycloid", "hypocycloid", "epitrochoid", "hypotrochoid", "cardioid", "nephroid", "deltoid",
            "astroid", "limaçon", "lemniscate", "Cassini oval", "rose curve", "Lissajous curve", "tractrix", "cissoid", "conchoid", "witch of Agnesi",
            "folium of Descartes", "butterfly curve", "involute",
            "Archimedean spiral", "logarithmic spiral", "golden spiral", "Fibonacci spiral", "Fermat's spiral", "hyperbolic spiral", "Euler spiral", "clothoid", "helix",
        ];
        let all: Vec<Spec> = specs().into_iter().chain(super::super::curves::specs()).collect();
        let names: std::collections::HashSet<String> = all.iter().flat_map(|s| std::iter::once(s.name).chain(s.aka.iter().copied())).map(|n| n.to_lowercase()).collect();
        let missing: Vec<&str> = want.iter().copied().filter(|n| !names.contains(&n.to_lowercase())).collect();
        assert!(missing.is_empty(), "missing: {missing:?}");
        let polys = ["pentagon", "hexagon", "heptagon", "octagon", "nonagon", "decagon", "hendecagon", "dodecagon", "tridecagon", "tetradecagon", "pentadecagon", "hexadecagon", "heptadecagon", "octadecagon", "enneadecagon", "icosagon", "triacontagon", "tetracontagon", "pentacontagon", "hectogon", "chiliagon", "myriagon", "megagon"];
        let sides = [5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 30, 40, 50, 100, 1000, 10000, 1000000];
        for (id, n) in polys.iter().zip(sides) {
            let b = built(id, json!({}));
            assert_eq!(fact(&b, "Sides") as i64, n, "{id}");
        }
    }

    #[test]
    fn every_flat_default_is_quick_and_light() {
        for s in specs() {
            let t = std::time::Instant::now();
            let b = built(s.id, json!({}));
            let ms = t.elapsed().as_secs_f64() * 1e3;
            assert!(ms < 400.0, "{} took {ms:.0} ms", s.id);
            let segs = b.segment_count();
            println!("{:<26} {ms:7.2} ms {segs:7} segments {:7} triangles", s.id, b.mesh.tri.len());
            assert!(segs < 120_000, "{}: {segs} segments", s.id);
        }
    }
}
