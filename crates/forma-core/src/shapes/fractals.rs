//! Fractals. Every recursive fractal is drawn as exact stage-n geometry, by
//! default to the stage where the next one would be smaller than a pixel on a
//! 1900 × 950 screen. The Mandelbrot, Julia and Mandelbulb sets are drawn per
//! pixel on the GPU; the Lorenz attractor and the Barnsley fern come from
//! their exact maps.

use super::kit::{accent, faint, ink, polygon_area, TriMesh};
use super::{Built, Fact, Kind, Line, Param, Shader, Spec, P};
use glam::{DVec2, DVec3};
use std::collections::HashSet;
use std::f64::consts::{PI, TAU};

const FAM: &str = "Fractals";
const RES_NOTE: &str = "Drawn to the screen's resolution: the next level is smaller than a pixel.";

pub fn specs() -> Vec<Spec> {
    vec![
        Spec {
            id: "mandelbrot-set",
            name: "Mandelbrot set",
            family: FAM,
            also: &[],
            aka: &["Mandelbrot fractal"],
            about: "The numbers c for which the orbit of 0 under z ↦ z² + c stays bounded. It is drawn per pixel, with the exact main cardioid and period-2 disk traced over it.",
            kind: Kind::Flat,
            params: vec![
                Param::choice("place", "Place", MB_PLACES, 0),
                Param::num("cx", "Centre, real part", -2.5, 1.0, 1e-6, -0.75),
                Param::num("cy", "Centre, imaginary part", -1.5, 1.5, 1e-6, 0.0),
                Param::num("zoom", "Zoom", 1.0, 1e5, 0.01, 1.0).log(),
                Param::num("iter", "Iterations", 50.0, 5000.0, 1.0, 500.0).log(),
                Param::toggle("outline", "Exact cardioid and disk", true),
            ],
            build: mandelbrot,
        },
        Spec {
            id: "julia-set",
            name: "Julia set",
            family: FAM,
            also: &[],
            aka: &["filled Julia set", "Douady rabbit", "basilica"],
            about: "For a fixed c, the boundary between the starting points z whose orbit under z ↦ z² + c stays bounded and those that escape. It is connected exactly when c is in the Mandelbrot set.",
            kind: Kind::Flat,
            params: vec![
                Param::choice("preset", "c", JULIA_PRESETS, 0),
                Param::num("cre", "c, real part (free)", -2.0, 2.0, 1e-6, -0.8),
                Param::num("cim", "c, imaginary part (free)", -2.0, 2.0, 1e-6, 0.156),
                Param::num("cx", "Centre, real part", -2.0, 2.0, 1e-6, 0.0),
                Param::num("cy", "Centre, imaginary part", -2.0, 2.0, 1e-6, 0.0),
                Param::num("zoom", "Zoom", 1.0, 1e5, 0.01, 1.0).log(),
                Param::num("iter", "Iterations", 50.0, 5000.0, 1.0, 400.0).log(),
            ],
            build: julia,
        },
        Spec {
            id: "koch-snowflake",
            name: "Koch snowflake",
            family: FAM,
            also: &[],
            aka: &["Koch curve", "Koch star", "Koch island"],
            about: "An equilateral triangle whose every edge has its middle third replaced by two sides of a smaller equilateral triangle, again and again. The area stays finite while the perimeter grows without bound.",
            kind: Kind::Flat,
            params: vec![Param::int("depth", "Stage", 0, 8, 7)],
            build: koch,
        },
        Spec {
            id: "sierpinski-triangle",
            name: "Sierpiński triangle",
            family: FAM,
            also: &[],
            aka: &["Sierpinski triangle", "Sierpiński gasket", "Sierpinski gasket", "Sierpiński sieve"],
            about: "A triangle with its middle quarter removed, then the same done to each of the three triangles left, forever. Its area tends to 0 and its dimension is log 3 / log 2.",
            kind: Kind::Flat,
            params: vec![Param::int("depth", "Stage", 0, 12, 11)],
            build: sierpinski_triangle,
        },
        Spec {
            id: "sierpinski-carpet",
            name: "Sierpiński carpet",
            family: FAM,
            also: &[],
            aka: &["Sierpinski carpet"],
            about: "A square cut into a 3 × 3 grid with the middle square removed, then the same done to each of the eight squares left, forever. Its area tends to 0 and its dimension is log 8 / log 3.",
            kind: Kind::Flat,
            params: vec![Param::int("depth", "Stage", 0, 6, 6)],
            build: sierpinski_carpet,
        },
        Spec {
            id: "sierpinski-tetrahedron",
            name: "Sierpiński tetrahedron",
            family: FAM,
            also: &[],
            aka: &["Sierpinski tetrahedron", "tetrix", "Sierpiński pyramid"],
            about: "A regular tetrahedron replaced by the four half-size tetrahedra at its corners, again and again. The surface area never changes while the volume halves at every stage.",
            kind: Kind::Space,
            params: vec![Param::int("depth", "Stage", 0, 8, 6)],
            build: sierpinski_tetrahedron,
        },
        Spec {
            id: "menger-sponge",
            name: "Menger sponge",
            family: FAM,
            also: &[],
            aka: &["Menger cube", "Sierpiński sponge"],
            about: "A cube cut into 27 smaller cubes with the centre one and the six face centres removed, then the same done to each of the 20 cubes left. Its volume tends to 0 and its surface area to infinity.",
            kind: Kind::Space,
            params: vec![Param::int("depth", "Stage", 0, 4, 3)],
            build: menger_sponge,
        },
        Spec {
            id: "cantor-set",
            name: "Cantor set",
            family: FAM,
            also: &[],
            aka: &["Cantor dust", "middle-thirds Cantor set", "ternary Cantor set"],
            about: "What is left of the interval [0, 1] after removing open middle thirds forever: the numbers whose base-3 digits can all be 0 or 2. It is uncountable yet has total length 0.",
            kind: Kind::Flat,
            params: vec![Param::int("depth", "Stages shown", 0, 12, 7)],
            build: cantor,
        },
        Spec {
            id: "dragon-curve",
            name: "Dragon curve",
            family: FAM,
            also: &[],
            aka: &["Heighway dragon", "Harter–Heighway dragon", "paper-folding dragon", "Jurassic Park dragon"],
            about: "The path traced by a strip of paper folded in half n times the same way and opened so every fold is a right angle. It never crosses itself and in the limit fills a region of area 1/2 when its ends are 1 apart.",
            kind: Kind::Flat,
            params: vec![Param::int("depth", "Folds", 0, 18, 13)],
            build: dragon,
        },
        Spec {
            id: "hilbert-curve",
            name: "Hilbert curve",
            family: FAM,
            also: &[],
            aka: &["Hilbert space-filling curve"],
            about: "A path through the centres of a 2ⁿ × 2ⁿ grid that visits every cell once, each order made of four copies of the one before. In the limit it is a continuous curve that fills the square.",
            kind: Kind::Flat,
            params: vec![Param::int("depth", "Order", 1, 9, 6)],
            build: hilbert,
        },
        Spec {
            id: "peano-curve",
            name: "Peano curve",
            family: FAM,
            also: &[],
            aka: &["Peano space-filling curve"],
            about: "The first space-filling curve (Peano, 1890): a path through a 3ⁿ × 3ⁿ grid that visits every cell once, each order made of nine copies of the one before, ending at the opposite corner.",
            kind: Kind::Flat,
            params: vec![Param::int("depth", "Order", 1, 6, 4)],
            build: peano,
        },
        Spec {
            id: "gosper-curve",
            name: "Gosper curve",
            family: FAM,
            also: &[],
            aka: &["flowsnake", "Peano–Gosper curve", "Gosper island"],
            about: "A path on the triangular lattice made of seven copies of itself, each smaller by √7 and turned. It never touches itself and in the limit fills the Gosper island, whose boundary has dimension 2 log 3 / log 7.",
            kind: Kind::Flat,
            params: vec![Param::int("depth", "Order", 0, 6, 4)],
            build: gosper,
        },
        Spec {
            id: "levy-c-curve",
            name: "Lévy C curve",
            family: FAM,
            also: &[],
            aka: &["Levy C curve", "Lévy dragon", "Levy dragon"],
            about: "Each segment replaced by the two legs of a right isosceles triangle built on it, all on the same side, again and again. The curve overlaps itself and in the limit covers a region with interior.",
            kind: Kind::Flat,
            params: vec![Param::int("depth", "Stage", 0, 19, 14)],
            build: levy,
        },
        Spec {
            id: "barnsley-fern",
            name: "Barnsley fern",
            family: FAM,
            also: &[],
            aka: &["Barnsley's fern"],
            about: "The attractor of four affine maps found by Michael Barnsley (1988). A random walk that applies one map at a time, with fixed probabilities, lands only on points of the fern.",
            kind: Kind::Flat,
            params: vec![Param::int("points", "Points", 1000, 400_000, 200_000).log(), Param::int("seed", "Random seed", 1, 1000, 1)],
            build: barnsley,
        },
        Spec {
            id: "apollonian-gasket",
            name: "Apollonian gasket",
            family: FAM,
            also: &[],
            aka: &["Apollonian packing", "Apollonian net", "Apollonian circle packing"],
            about: "Start with three mutually touching circles inside a fourth and keep filling every curved triangle gap with the circle that touches its three sides. Descartes' circle theorem gives each new circle exactly.",
            kind: Kind::Flat,
            params: vec![Param::choice("root", "Starting curvatures", APOLLO_ROOTS, 0), Param::num("cut", "Smallest radius drawn, as 1/N of the outer", 10.0, 5000.0, 1.0, 2000.0).log()],
            build: apollonian,
        },
        Spec {
            id: "pythagoras-tree",
            name: "Pythagoras tree",
            family: FAM,
            also: &[],
            aka: &["tree of Pythagoras"],
            about: "A square with a right triangle on top and a square on each of the triangle's legs, repeated on every new square. By Pythagoras' theorem every level has the same total area as the first square.",
            kind: Kind::Flat,
            params: vec![Param::num("angle", "Base angle of the triangle (degrees)", 15.0, 75.0, 0.5, 45.0), Param::int("depth", "Levels", 0, 15, 11)],
            build: pythagoras,
        },
        Spec {
            id: "vicsek-fractal",
            name: "Vicsek fractal",
            family: FAM,
            also: &[],
            aka: &["Vicsek snowflake", "box fractal"],
            about: "A square cut into a 3 × 3 grid keeping only the centre and four other squares, then the same done to each kept square. Its dimension is log 5 / log 3.",
            kind: Kind::Flat,
            params: vec![Param::choice("form", "Kept squares", &["Cross (centre and edges)", "Saltire (centre and corners)"], 0), Param::int("depth", "Stage", 0, 7, 6)],
            build: vicsek,
        },
        Spec {
            id: "t-square",
            name: "T-square",
            family: FAM,
            also: &[],
            aka: &["T-square fractal"],
            about: "A square with a half-size square centred on each outer corner, then the same added at every new outer corner. In the limit it fills a square twice the size of the first.",
            kind: Kind::Flat,
            params: vec![Param::int("depth", "Stage", 0, 10, 9)],
            build: t_square,
        },
        Spec {
            id: "mandelbulb",
            name: "Mandelbulb",
            family: FAM,
            also: &[],
            aka: &["Mandelbulb set"],
            about: "A three-dimensional relative of the Mandelbrot set from White and Nylander's power formula in spherical coordinates, drawn per pixel on the GPU.",
            kind: Kind::Space,
            params: vec![Param::int("power", "Power n", 2, 16, 8), Param::int("iter", "Iterations", 2, 40, 12)],
            build: mandelbulb,
        },
        Spec {
            id: "lorenz-attractor",
            name: "Lorenz attractor",
            family: FAM,
            also: &[],
            aka: &["Lorenz butterfly", "Lorenz system", "strange attractor"],
            about: "The set a solution of Lorenz's three equations (1963) settles onto: it loops around two unstable centres, switching between them in an order that cannot be predicted far ahead.",
            kind: Kind::Space,
            params: vec![
                Param::num("sigma", "σ", 0.5, 30.0, 0.01, 10.0),
                Param::num("rho", "ρ", 0.5, 100.0, 0.01, 28.0),
                Param::num("beta", "β", 0.1, 8.0, 0.0001, 8.0 / 3.0),
                Param::num("time", "Time drawn", 5.0, 300.0, 1.0, 100.0),
            ],
            build: lorenz,
        },
    ]
}

// --------------------------------------------------------------- helpers

fn v3(p: DVec2) -> DVec3 {
    p.extend(0.0)
}

fn rot(v: DVec2, a: f64) -> DVec2 {
    DVec2::from_angle(a).rotate(v)
}

/// A flat triangle facing +z.
fn tri2(m: &mut TriMesh, a: DVec2, b: DVec2, c: DVec2) {
    let (b, c) = if (b - a).perp_dot(c - a) < 0.0 { (c, b) } else { (b, c) };
    let i = m.vertex_n(v3(a), DVec3::Z);
    m.vertex_n(v3(b), DVec3::Z);
    m.vertex_n(v3(c), DVec3::Z);
    m.tri(i, i + 1, i + 2);
}

/// A flat axis-aligned rectangle facing +z.
fn rect2(m: &mut TriMesh, x0: f64, y0: f64, x1: f64, y1: f64) {
    let i = m.vertex_n(DVec3::new(x0, y0, 0.0), DVec3::Z);
    m.vertex_n(DVec3::new(x1, y0, 0.0), DVec3::Z);
    m.vertex_n(DVec3::new(x1, y1, 0.0), DVec3::Z);
    m.vertex_n(DVec3::new(x0, y1, 0.0), DVec3::Z);
    m.quad(i, i + 1, i + 2, i + 3);
}

/// A flat convex polygon facing +z, as a fan.
fn poly2(m: &mut TriMesh, pts: &[DVec2]) {
    let ccw = polygon_area(pts) >= 0.0;
    let base = m.pos.len() as u32;
    for p in pts {
        m.vertex_n(v3(*p), DVec3::Z);
    }
    for k in 1..pts.len() as u32 - 1 {
        if ccw {
            m.tri(base, base + k, base + k + 1);
        } else {
            m.tri(base, base + k + 1, base + k);
        }
    }
}

fn sup(n: i64) -> String {
    const D: [char; 10] = ['⁰', '¹', '²', '³', '⁴', '⁵', '⁶', '⁷', '⁸', '⁹'];
    let s: String = n.abs().to_string().chars().map(|c| D[c.to_digit(10).unwrap() as usize]).collect();
    if n < 0 {
        format!("⁻{s}")
    } else {
        s
    }
}

/// Pixels per drawing unit when the drawing is framed on a 1900 × 950 screen.
fn px_per_unit(b: &Built) -> Option<f64> {
    let (lo, hi) = b.bounds()?;
    let (w, h) = ((hi.x - lo.x).max(1e-12), (hi.y - lo.y).max(1e-12));
    Some((1900.0 / w).min(950.0 / h))
}

/// Say how fine the drawing is: `finest` is the size of the smallest feature
/// drawn and `next` the size it would have one stage further.
fn resolution(b: &mut Built, finest: f64, next: f64) {
    if let Some(px) = px_per_unit(b) {
        if next * px < 1.0 {
            b.note(RES_NOTE);
        } else {
            b.note(&format!("Framed on a 1900 × 950 screen the finest detail drawn is about {:.1} pixels across. More stages draw it finer, down to the pixel.", finest * px));
        }
    }
}

fn dim_fact(v: f64, exact: &str) -> Fact {
    Fact::num("Similarity (Hausdorff) dimension", v).exact(exact)
}

/// Merge runs of points on a straight line (same direction) into one segment.
fn merge_collinear(pts: &[(i64, i64)]) -> Vec<(i64, i64)> {
    if pts.len() < 3 {
        return pts.to_vec();
    }
    let mut out = vec![pts[0]];
    for i in 1..pts.len() - 1 {
        let a = *out.last().unwrap();
        let (b, c) = (pts[i], pts[i + 1]);
        let (u, v) = ((b.0 - a.0, b.1 - a.1), (c.0 - b.0, c.1 - b.1));
        let straight = u.0 * v.1 - u.1 * v.0 == 0 && u.0 * v.0 + u.1 * v.1 > 0;
        if !straight {
            out.push(b);
        }
    }
    out.push(*pts.last().unwrap());
    out
}

// ------------------------------------------------------- complex numbers

fn cmul(a: DVec2, b: DVec2) -> DVec2 {
    DVec2::new(a.x * b.x - a.y * b.y, a.x * b.y + a.y * b.x)
}

fn csqrt(a: DVec2) -> DVec2 {
    let r = a.length();
    let x = ((r + a.x) * 0.5).max(0.0).sqrt();
    let y = ((r - a.x) * 0.5).max(0.0).sqrt();
    DVec2::new(x, if a.y < 0.0 { -y } else { y })
}

fn cstr(c: DVec2) -> String {
    if c.y.abs() < 1e-15 {
        format!("{}", fmt_num(c.x))
    } else if c.x.abs() < 1e-15 {
        format!("{}i", fmt_num(c.y))
    } else {
        format!("{} {} {}i", fmt_num(c.x), if c.y < 0.0 { "−" } else { "+" }, fmt_num(c.y.abs()))
    }
}

fn fmt_num(x: f64) -> String {
    let s = format!("{:.10}", x);
    let s = s.trim_end_matches('0').trim_end_matches('.').to_string();
    if s.starts_with('-') {
        format!("−{}", &s[1..])
    } else {
        s
    }
}

/// What the orbit of 0 under z ↦ z² + c does.
#[derive(Debug, PartialEq)]
enum Orbit {
    /// Inside the main cardioid: the fixed point attracts.
    Cardioid,
    /// Inside the period-2 disk: a 2-cycle attracts.
    Disk,
    /// Leaves |z| ≤ 2 at this step, so it escapes.
    Escapes(usize),
    /// Lands exactly on a cycle: preperiod and period.
    Cycle(usize, usize),
    /// Stays in |z| ≤ 2 for this many steps.
    Bounded(usize),
}

fn critical_orbit(c: DVec2, iters: usize) -> Orbit {
    let w = csqrt(DVec2::new(1.0 - 4.0 * c.x, -4.0 * c.y));
    if (DVec2::X - w).length() < 1.0 - 1e-12 {
        return Orbit::Cardioid;
    }
    if (c + DVec2::X).length() < 0.25 - 1e-12 {
        return Orbit::Disk;
    }
    let mut z = DVec2::ZERO;
    let mut seen = vec![z];
    for n in 1..=iters {
        z = cmul(z, z) + c;
        if z.length_squared() > 4.0 {
            return Orbit::Escapes(n);
        }
        if n <= 256 {
            if let Some(k) = seen.iter().position(|&s| s == z) {
                return Orbit::Cycle(k, n - k);
            }
            seen.push(z);
        }
    }
    Orbit::Bounded(iters)
}

fn orbit_words(o: &Orbit) -> (bool, String) {
    match o {
        Orbit::Cardioid => (true, "in the set: it lies inside the main cardioid, |1 − √(1 − 4c)| < 1, where the fixed point attracts".into()),
        Orbit::Disk => (true, "in the set: it lies inside the period-2 disk |c + 1| < 1/4, where a 2-cycle attracts".into()),
        Orbit::Escapes(n) => (false, format!("not in the set: the orbit of 0 leaves the disk |z| ≤ 2 at step {n}, and from there it escapes")),
        Orbit::Cycle(s, p) => (true, format!("in the set: the orbit of 0 lands on a cycle of length {p} after {s} steps")),
        Orbit::Bounded(n) => (true, format!("in the set as far as {n} iterations can tell: the orbit of 0 stays in |z| ≤ 2")),
    }
}

/// The parts of the curve f(t), t in [t0, t1], that pass through the box
/// lo..hi, as polylines with steps of at most `step`. `speed` bounds |f′|.
fn curve_in_box(f: &dyn Fn(f64) -> DVec2, t0: f64, t1: f64, speed: f64, lo: DVec2, hi: DVec2, step: f64) -> Vec<Vec<DVec2>> {
    let dist = |p: DVec2| (lo - p).max(p - hi).max(DVec2::ZERO).length();
    let mut runs: Vec<Vec<DVec2>> = Vec::new();
    let mut last_end = f64::NAN;
    let pieces = 64;
    let at = |i: usize| t0 + (t1 - t0) * i as f64 / pieces as f64;
    let mut stack: Vec<(f64, f64)> = (0..pieces).rev().map(|i| (at(i), at(i + 1))).collect();
    let mut budget = 200_000usize;
    while let Some((a, b)) = stack.pop() {
        let reach = 0.5 * (b - a) * speed;
        if dist(f(0.5 * (a + b))) > reach + step {
            continue;
        }
        if (b - a) * speed <= step || budget == 0 {
            if runs.is_empty() || last_end != a {
                runs.push(vec![f(a)]);
            }
            runs.last_mut().unwrap().push(f(b));
            last_end = b;
            budget = budget.saturating_sub(1);
            continue;
        }
        let m = 0.5 * (a + b);
        stack.push((m, b));
        stack.push((a, m));
    }
    runs
}

/// A small cross marking a point.
fn cross_mark(lines: &mut Vec<Line>, p: DVec2, r: f64) {
    lines.push(accent(vec![v3(p - DVec2::new(r, 0.0)), v3(p + DVec2::new(r, 0.0))], false));
    lines.push(accent(vec![v3(p - DVec2::new(0.0, r)), v3(p + DVec2::new(0.0, r))], false));
}

// -------------------------------------------------------- Mandelbrot set

const MB_PLACES: &[&str] = &["Free (use the sliders)", "Seahorse valley", "Elephant valley", "Double spiral", "Mini Mandelbrot on the real axis"];
const MB_VIEWS: [(f64, f64, f64); 4] = [(-0.743_643_887, 0.131_825_904, 120.0), (0.285_5, 0.011_5, 40.0), (-0.774_680_6, -0.137_416_9, 300.0), (-1.754_877_666, 0.0, 45.0)];

fn mandelbrot(p: &P) -> Built {
    let place = p.u("place");
    let (cx, cy, zoom) = if place >= 1 { MB_VIEWS[place - 1] } else { (p.f("cx"), p.f("cy"), p.f("zoom")) };
    let iter = p.u("iter");
    let hw = 1.5 / zoom;
    let mut b = Built::new(Kind::Flat);
    b.shader = Some(Shader { kind: "mandelbrot", params: vec![cx, cy, hw, iter as f64] });
    let lo = DVec2::new(cx - hw, cy - hw);
    let hi = DVec2::new(cx + hw, cy + hw);
    b.frame_box = Some((v3(lo), v3(hi)));
    if p.b("outline") {
        let step = hw / 250.0;
        let card = |t: f64| DVec2::new(0.5 * t.cos() - 0.25 * (2.0 * t).cos(), 0.5 * t.sin() - 0.25 * (2.0 * t).sin());
        let disk = |t: f64| DVec2::new(-1.0 + 0.25 * t.cos(), 0.25 * t.sin());
        for run in curve_in_box(&card, 0.0, TAU, 1.0, lo, hi, step).into_iter().chain(curve_in_box(&disk, 0.0, TAU, 0.25, lo, hi, step)) {
            b.lines.push(faint(run.into_iter().map(v3).collect(), false));
        }
    }
    let (_, words) = orbit_words(&critical_orbit(DVec2::new(cx, cy), iter));
    b.fact(Fact::text("Rule", "c is in the set when 0, c, c² + c, … stays bounded; once |z| > 2 the orbit escapes"));
    b.fact(Fact::text("Connected", "yes (Douady and Hubbard, 1982)"));
    b.fact(Fact::num("Hausdorff dimension of the boundary", 2.0).exact("2 (Shishikura, 1998)"));
    b.fact(Fact::area("Area (not known in closed form)", 1.506_591_884_9).exact("not known; best estimate 1.5065918849 ± 0.0000000028"));
    b.fact(Fact::area("Main cardioid area", 3.0 * PI / 8.0).exact("3π/8"));
    b.fact(Fact::area("Period-2 disk area", PI / 16.0).exact("π/16"));
    b.fact(Fact::text("Main cardioid", "c = e^(it)/2 − e^(2it)/4: the c whose fixed point attracts"));
    b.fact(Fact::text("Period-2 disk", "|c + 1| = 1/4: the c with an attracting 2-cycle"));
    b.fact(Fact::text("Centre of the view", &format!("c = {}: {words}", cstr(DVec2::new(cx, cy)))));
    b.fact(Fact::len("Half-width of the view", hw));
    b.fact(Fact::count("Iterations per pixel", iter as i64));
    b.note("The faint curves are the exact main cardioid and period-2 disk, two pieces of the set's own structure.");
    if zoom > 1e4 {
        b.note("At this magnification single-precision GPU arithmetic may show blocks.");
    }
    b
}

// ---------------------------------------------------------------- Julia set

const JULIA_PRESETS: &[&str] = &[
    "Douady rabbit",
    "Basilica (c = −1)",
    "Dendrite (c = i)",
    "San Marco (c = −3/4)",
    "Cauliflower (c = 1/4)",
    "Siegel disk",
    "Cantor dust (c = 0.4 + 0.4i)",
    "Free (use the sliders)",
];

/// The centre of the period-3 component in the upper half plane: a root of c³ + 2c² + c + 1.
fn rabbit_c() -> DVec2 {
    let mut c = DVec2::new(-0.12, 0.74);
    for _ in 0..60 {
        let c2 = cmul(c, c);
        let f = cmul(c2, c) + 2.0 * c2 + c + DVec2::X;
        let df = 3.0 * c2 + 4.0 * c + DVec2::X;
        let d = df.length_squared();
        c -= DVec2::new(f.x * df.x + f.y * df.y, f.y * df.x - f.x * df.y) / d;
    }
    c
}

/// c = λ/2 − λ²/4 with λ = e^(2πiθ), θ the golden mean (√5 − 1)/2.
fn siegel_c() -> DVec2 {
    let th = (5f64.sqrt() - 1.0) / 2.0;
    let l = DVec2::from_angle(TAU * th);
    0.5 * l - 0.25 * cmul(l, l)
}

fn julia(p: &P) -> Built {
    let preset = p.u("preset");
    let c = match preset {
        0 => rabbit_c(),
        1 => DVec2::new(-1.0, 0.0),
        2 => DVec2::new(0.0, 1.0),
        3 => DVec2::new(-0.75, 0.0),
        4 => DVec2::new(0.25, 0.0),
        5 => siegel_c(),
        6 => DVec2::new(0.4, 0.4),
        _ => DVec2::new(p.f("cre"), p.f("cim")),
    };
    let (cx, cy, zoom, iter) = (p.f("cx"), p.f("cy"), p.f("zoom"), p.u("iter"));
    let hw = 1.6 / zoom;
    let mut b = Built::new(Kind::Flat);
    b.shader = Some(Shader { kind: "julia", params: vec![c.x, c.y, cx, cy, hw, iter as f64] });
    let lo = DVec2::new(cx - hw, cy - hw);
    let hi = DVec2::new(cx + hw, cy + hw);
    b.frame_box = Some((v3(lo), v3(hi)));
    // Every z with |z| > R escapes: |z² + c| ≥ |z|² − |c| > |z| there.
    let r = (1.0 + (1.0 + 4.0 * c.length()).sqrt()) / 2.0;
    let circ = move |t: f64| DVec2::new(r * t.cos(), r * t.sin());
    for run in curve_in_box(&circ, 0.0, TAU, r, lo, hi, hw / 250.0) {
        b.lines.push(faint(run.into_iter().map(v3).collect(), false));
    }
    // The β fixed point always lies on the Julia set.
    let beta = (DVec2::X + csqrt(DVec2::new(1.0 - 4.0 * c.x, -4.0 * c.y))) * 0.5;
    if (beta - DVec2::new(cx, cy)).abs().max_element() < hw * 1.2 {
        cross_mark(&mut b.lines, beta, hw / 40.0);
    }
    let orbit = critical_orbit(c, 2000);
    let (inside, words) = orbit_words(&orbit);
    b.fact(Fact::text("c", &cstr(c)));
    b.fact(Fact::text("Rule", "z is in the filled Julia set when z, z² + c, … stays bounded; the Julia set is its boundary"));
    b.fact(Fact::text("Is c in the Mandelbrot set?", &words));
    b.fact(Fact::text(
        "So the Julia set is",
        if inside { "connected (Fatou and Julia's theorem: the orbit of the critical point 0 stays bounded)" } else { "a Cantor dust: totally disconnected, since the orbit of 0 escapes" },
    ));
    b.fact(Fact::len("Escape radius R", r).exact("(1 + √(1 + 4|c|))/2: every point beyond it escapes"));
    b.fact(Fact::text("Fixed point β (amber cross)", &format!("β = (1 + √(1 − 4c))/2 = {}, always on the Julia set", cstr(beta))));
    if preset == 0 {
        b.note("The rabbit's c is the root of c³ + 2c² + c + 1 = 0 in the upper half plane: 0 returns to itself after three steps.");
    }
    if preset == 5 {
        b.note("c = λ/2 − λ²/4 with λ = e^(2πiθ) and θ = (√5 − 1)/2: the fixed point turns by the golden angle and is surrounded by a Siegel disk.");
    }
    if zoom > 1e4 {
        b.note("At this magnification single-precision GPU arithmetic may show blocks.");
    }
    b
}

// ---------------------------------------------------------- Koch snowflake

fn koch(p: &P) -> Built {
    let n = p.u("depth");
    let s = 3.0;
    let r = s / 3f64.sqrt();
    let tri: Vec<DVec2> = (0..3).map(|i| DVec2::from_angle(PI / 2.0 + TAU * i as f64 / 3.0) * r).collect();
    let mut m = TriMesh::new();
    tri2(&mut m, tri[0], tri[1], tri[2]);
    let mut ring = tri.clone();
    for _ in 0..n {
        let mut next = Vec::with_capacity(ring.len() * 4);
        for i in 0..ring.len() {
            let a = ring[i];
            let d = (ring[(i + 1) % ring.len()] - a) / 3.0;
            let (p1, p2) = (a + d, a + 2.0 * d);
            // Counter-clockwise ring: outward is to the right.
            let apex = p1 + rot(d, -PI / 3.0);
            next.extend([a, p1, apex, p2]);
            tri2(&mut m, p1, apex, p2);
        }
        ring = next;
    }
    let a0 = 3f64.sqrt() / 4.0 * s * s;
    let area = a0 * (1.6 - 0.6 * (4.0f64 / 9.0).powi(n as i32));
    let mut b = Built::new(Kind::Flat);
    b.mesh = m;
    b.lines.push(ink(ring.iter().map(|q| v3(*q)).collect(), true));
    b.lines.push(faint(tri.iter().map(|q| v3(*q)).collect(), true));
    let ni = n as i64;
    b.fact(Fact::count("Stage", ni));
    b.fact(Fact::count("Sides", 3 * 4i64.pow(n as u32)).exact(&format!("3 · 4{}", sup(ni))));
    b.fact(Fact::len("Side of the starting triangle", s));
    b.fact(Fact::len("Side at this stage", s / 3f64.powi(n as i32)).exact(&format!("3 / 3{}", sup(ni))));
    b.fact(Fact::len("Perimeter", 3.0 * s * (4.0f64 / 3.0).powi(n as i32)).exact(&format!("9 · (4/3){} → ∞", sup(ni))));
    b.fact(Fact::area("Area", area).exact(&format!("A₀ (8/5 − (3/5)(4/9){}), A₀ = 9√3/4", sup(ni))));
    b.fact(Fact::area("Area of the limit", 1.6 * a0).exact("(8/5) A₀ = 18√3/5"));
    b.fact(dim_fact(4f64.ln() / 3f64.ln(), "log 4 / log 3"));
    b.fact(Fact::text("Perimeter of the limit", "infinite: it grows by 4/3 at every stage"));
    resolution(&mut b, s / 3f64.powi(n as i32), s / 3f64.powi(n as i32 + 1));
    b
}

// ---------------------------------------------------- Sierpiński triangle

fn sierpinski_triangle(p: &P) -> Built {
    let n = p.u("depth");
    let s = 3.0;
    let h = s * 3f64.sqrt() / 2.0;
    let corners = [DVec2::new(-s / 2.0, -h / 2.0), DVec2::new(s / 2.0, -h / 2.0), DVec2::new(0.0, h / 2.0)];
    let mut m = TriMesh::new();
    m.pos.reserve(3 * 3usize.pow(n as u32));
    m.nrm.reserve(3 * 3usize.pow(n as u32));
    let mut stack = vec![(corners, 0usize)];
    while let Some((t, k)) = stack.pop() {
        if k == n {
            tri2(&mut m, t[0], t[1], t[2]);
            continue;
        }
        let (ab, bc, ca) = ((t[0] + t[1]) * 0.5, (t[1] + t[2]) * 0.5, (t[2] + t[0]) * 0.5);
        stack.push(([t[0], ab, ca], k + 1));
        stack.push(([ab, t[1], bc], k + 1));
        stack.push(([ca, bc, t[2]], k + 1));
    }
    let a0 = 3f64.sqrt() / 4.0 * s * s;
    let ni = n as i64;
    let mut b = Built::new(Kind::Flat);
    b.mesh = m;
    b.lines.push(ink(corners.iter().map(|q| v3(*q)).collect(), true));
    b.fact(Fact::count("Stage", ni));
    b.fact(Fact::count("Triangles", 3i64.pow(n as u32)).exact(&format!("3{}", sup(ni))));
    b.fact(Fact::len("Side of each triangle", s / 2f64.powi(n as i32)).exact(&format!("3 / 2{}", sup(ni))));
    b.fact(Fact::area("Area", a0 * 0.75f64.powi(n as i32)).exact(&format!("(3/4){} A₀, A₀ = 9√3/4", sup(ni))));
    b.fact(Fact::len("Total boundary of the triangles", 3.0 * s * 1.5f64.powi(n as i32)).exact(&format!("9 · (3/2){} → ∞", sup(ni))));
    b.fact(Fact::text("Area of the limit", "0"));
    b.fact(dim_fact(3f64.ln() / 2f64.ln(), "log 3 / log 2"));
    b.fact(Fact::text("Pascal's triangle", "its odd entries, rows 0 to 2ⁿ − 1, form stage n"));
    resolution(&mut b, s / 2f64.powi(n as i32), s / 2f64.powi(n as i32 + 1));
    b
}

// ------------------------------------------------------ Sierpiński carpet

/// Positions where the base-3 digits of x and y are both 1 knock a cell out.
fn digit_ones(mut x: usize, n: usize) -> u32 {
    let mut m = 0u32;
    for k in 0..n {
        if x % 3 == 1 {
            m |= 1 << k;
        }
        x /= 3;
    }
    m
}

/// Cover the filled cells of an `n` × `n` mask with rectangles: runs in each
/// row, stacked while the same run repeats in the next row. Returns
/// `(x0, y0, x1, y1)` in cells, end-exclusive.
fn merge_rects(size: usize, filled: impl Fn(usize, usize) -> bool) -> Vec<(usize, usize, usize, usize)> {
    let mut out = Vec::new();
    // Open rectangles (x0, x1, y0) and this row's runs, both sorted by x0 and disjoint.
    let mut open: Vec<(usize, usize, usize)> = Vec::new();
    let mut runs: Vec<(usize, usize)> = Vec::new();
    for y in 0..=size {
        runs.clear();
        if y < size {
            let mut x = 0;
            while x < size {
                if filled(x, y) {
                    let x0 = x;
                    while x < size && filled(x, y) {
                        x += 1;
                    }
                    runs.push((x0, x));
                } else {
                    x += 1;
                }
            }
        }
        let mut next = Vec::with_capacity(runs.len());
        let (mut i, mut j) = (0, 0);
        while i < open.len() || j < runs.len() {
            let same = i < open.len() && j < runs.len() && open[i].0 == runs[j].0 && open[i].1 == runs[j].1;
            if same {
                next.push(open[i]);
                i += 1;
                j += 1;
            } else if j >= runs.len() || (i < open.len() && open[i].0 <= runs[j].0) {
                let (x0, x1, y0) = open[i];
                out.push((x0, y0, x1, y));
                i += 1;
            } else {
                next.push((runs[j].0, runs[j].1, y));
                j += 1;
            }
        }
        open = next;
    }
    out
}

fn sierpinski_carpet(p: &P) -> Built {
    let n = p.u("depth");
    let s = 3.0;
    let size = 3usize.pow(n as u32);
    let masks: Vec<u32> = (0..size).map(|x| digit_ones(x, n)).collect();
    let rects = merge_rects(size, |x, y| masks[x] & masks[y] == 0);
    let c = s / size as f64;
    let mut m = TriMesh::new();
    for &(x0, y0, x1, y1) in &rects {
        rect2(&mut m, -s / 2.0 + c * x0 as f64, -s / 2.0 + c * y0 as f64, -s / 2.0 + c * x1 as f64, -s / 2.0 + c * y1 as f64);
    }
    let ni = n as i64;
    let mut b = Built::new(Kind::Flat);
    b.mesh = m;
    b.lines.push(ink(vec![DVec3::new(-1.5, -1.5, 0.0), DVec3::new(1.5, -1.5, 0.0), DVec3::new(1.5, 1.5, 0.0), DVec3::new(-1.5, 1.5, 0.0)], true));
    b.fact(Fact::count("Stage", ni));
    b.fact(Fact::count("Squares left", 8i64.pow(n as u32)).exact(&format!("8{}", sup(ni))));
    b.fact(Fact::count("Holes", (8i64.pow(n as u32) - 1) / 7).exact(&format!("(8{} − 1)/7", sup(ni))));
    b.fact(Fact::len("Side of the smallest square", c).exact(&format!("3 / 3{}", sup(ni))));
    b.fact(Fact::area("Area", s * s * (8.0f64 / 9.0).powi(n as i32)).exact(&format!("9 · (8/9){}", sup(ni))));
    b.fact(Fact::text("Area of the limit", "0"));
    b.fact(dim_fact(8f64.ln() / 3f64.ln(), "log 8 / log 3"));
    b.fact(Fact::count("Rectangles in the fill", rects.len() as i64));
    resolution(&mut b, c, c / 3.0);
    b
}

// ------------------------------------------------- Sierpiński tetrahedron

fn tetra_face(m: &mut TriMesh, a: DVec3, b: DVec3, c: DVec3, opposite: DVec3) {
    let mut n = (b - a).cross(c - a);
    let (b, c) = if n.dot(opposite - a) > 0.0 {
        n = -n;
        (c, b)
    } else {
        (b, c)
    };
    let i = m.vertex_n(a, n);
    m.vertex_n(b, n);
    m.vertex_n(c, n);
    m.tri(i, i + 1, i + 2);
}

fn sierpinski_tetrahedron(p: &P) -> Built {
    let n = p.u("depth");
    let a = 3.0;
    let h = a * (2.0f64 / 3.0).sqrt();
    let rb = a / 3f64.sqrt();
    let mut v = [DVec3::new(0.0, 0.0, 0.75 * h); 4];
    for i in 0..3 {
        let t = PI / 2.0 + TAU * i as f64 / 3.0;
        v[i + 1] = DVec3::new(rb * t.cos(), rb * t.sin(), -0.25 * h);
    }
    let mut m = TriMesh::new();
    let leaves = 4usize.pow(n as u32);
    m.pos.reserve(12 * leaves);
    m.nrm.reserve(12 * leaves);
    let mut stack = vec![(v, 0usize)];
    while let Some((t, k)) = stack.pop() {
        if k == n {
            tetra_face(&mut m, t[1], t[2], t[3], t[0]);
            tetra_face(&mut m, t[0], t[2], t[3], t[1]);
            tetra_face(&mut m, t[0], t[1], t[3], t[2]);
            tetra_face(&mut m, t[0], t[1], t[2], t[3]);
            continue;
        }
        for i in 0..4 {
            let mut c = t;
            for j in 0..4 {
                c[j] = (t[i] + t[j]) * 0.5;
            }
            stack.push((c, k + 1));
        }
    }
    let v0 = a * a * a / (6.0 * 2f64.sqrt());
    let ni = n as i64;
    let mut b = Built::new(Kind::Space);
    b.mesh = m;
    b.solid = true;
    b.fact(Fact::count("Stage", ni));
    b.fact(Fact::count("Tetrahedra", 4i64.pow(n as u32)).exact(&format!("4{}", sup(ni))));
    b.fact(Fact::len("Edge of each tetrahedron", a / 2f64.powi(n as i32)).exact(&format!("3 / 2{}", sup(ni))));
    b.fact(Fact::vol("Volume", v0 * 0.5f64.powi(n as i32)).exact(&format!("(1/2){} V₀, V₀ = a³/(6√2) = 9/(2√2)", sup(ni))));
    b.fact(Fact::area("Surface area", 3f64.sqrt() * a * a).exact("√3 a² = 9√3, the same at every stage"));
    b.fact(Fact::text("Volume of the limit", "0, while the surface area stays √3 a²"));
    b.fact(dim_fact(2.0, "log 4 / log 2 = 2"));
    b.fact(Fact::text("Shadow", "seen along a line joining the midpoints of opposite edges it casts a full square"));
    if n < 8 {
        b.note(&format!("Stage 8 is the deepest that fits in 600,000 triangles (4⁹ faces); its smallest edge is 1/256 of the whole. This is stage {n}."));
    } else {
        b.note("Stage 8 is the deepest that fits in 600,000 triangles (each stage multiplies the faces by 4); its smallest edge is 1/256 of the whole, a few pixels on screen.");
    }
    b
}

// ---------------------------------------------------------- Menger sponge

fn menger_sponge(p: &P) -> Built {
    let n = p.u("depth");
    let s = 3.0;
    let size = 3usize.pow(n as u32);
    let masks: Vec<u32> = (0..size).map(|x| digit_ones(x, n)).collect();
    // A cube is kept when no two of its coordinates have a base-3 digit 1 in the same place.
    let grid: Vec<bool> = (0..size * size * size)
        .map(|i| {
            let (a, b, d) = (masks[i % size], masks[(i / size) % size], masks[i / (size * size)]);
            (a & b) | (b & d) | (a & d) == 0
        })
        .collect();
    let solid = |c: [usize; 3]| c.iter().all(|&q| q < size) && grid[c[0] + size * (c[1] + size * c[2])];
    let cell = s / size as f64;
    let at = |q: usize| -s / 2.0 + cell * q as f64;
    let mut m = TriMesh::new();
    let mut up = vec![false; size * size];
    let mut down = vec![false; size * size];
    for axis in 0..3 {
        let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
        for plane in 0..=size {
            // Faces at `plane` facing +axis (solid below, empty above) and −axis.
            for iv in 0..size {
                for iu in 0..size {
                    let mut lo = [usize::MAX; 3];
                    lo[u] = iu;
                    lo[v] = iv;
                    let mut hi = lo;
                    hi[axis] = plane;
                    lo[axis] = plane.wrapping_sub(1);
                    let (a, b) = (solid(lo), solid(hi));
                    up[iv * size + iu] = a && !b;
                    down[iv * size + iu] = !a && b;
                }
            }
            for dir in [1i64, -1] {
                let mask = if dir > 0 { &up } else { &down };
                for (u0, v0, u1, v1) in merge_rects(size, |iu, iv| mask[iv * size + iu]) {
                    let corner = |cu: usize, cv: usize| {
                        let mut q = DVec3::ZERO;
                        q[axis] = at(plane);
                        q[u] = at(cu);
                        q[v] = at(cv);
                        q
                    };
                    let mut quad = [corner(u0, v0), corner(u1, v0), corner(u1, v1), corner(u0, v1)];
                    let mut nrm = DVec3::ZERO;
                    nrm[axis] = dir as f64;
                    if dir < 0 {
                        quad.reverse();
                    }
                    let i = m.vertex_n(quad[0], nrm);
                    for q in &quad[1..] {
                        m.vertex_n(*q, nrm);
                    }
                    m.quad(i, i + 1, i + 2, i + 3);
                }
            }
        }
    }
    let ni = n as i64;
    let mut b = Built::new(Kind::Space);
    b.mesh = m;
    b.solid = true;
    let k = 20.0f64 / 27.0;
    let area = s * s * (2.0 * (20.0f64 / 9.0).powi(n as i32) + 4.0 * (8.0f64 / 9.0).powi(n as i32));
    b.fact(Fact::count("Stage", ni));
    b.fact(Fact::count("Cubes", 20i64.pow(n as u32)).exact(&format!("20{}", sup(ni))));
    b.fact(Fact::len("Side of each cube", cell).exact(&format!("3 / 3{}", sup(ni))));
    b.fact(Fact::vol("Volume", s * s * s * k.powi(n as i32)).exact(&format!("27 · (20/27){} → 0", sup(ni))));
    b.fact(Fact::area("Surface area", area).exact(&format!("9 · (2 (20/9){n} + 4 (8/9){n}) → ∞", n = sup(ni))));
    b.fact(dim_fact(20f64.ln() / 3f64.ln(), "log 20 / log 3"));
    b.fact(Fact::text("Each face", "a Sierpiński carpet"));
    b.fact(Fact::text("Universal curve", "every compact one-dimensional space, such as any curve or graph, has a homeomorphic copy inside it (Menger, 1926)"));
    b.note("Stage 4 is the deepest that fits the drawing budget once coplanar squares are merged; its smallest cube is 1/81 of the side.");
    b
}

// -------------------------------------------------------------- Cantor set

fn cantor(p: &P) -> Built {
    let n = p.u("depth");
    let w = 3.0;
    let gap = 2.6 / (n as f64).max(1.0);
    let bar = gap.min(0.5) * 0.4;
    let top = 0.5 * gap * n as f64;
    let mut m = TriMesh::new();
    let mut b = Built::new(Kind::Flat);
    // Stage k: intervals [a/3ᵏ, (a + 1)/3ᵏ] whose numerator a has only base-3 digits 0 and 2.
    let mut starts: Vec<u64> = vec![0];
    for k in 0..=n {
        let den = 3u64.pow(k as u32) as f64;
        let y = top - gap * k as f64;
        for &a in &starts {
            let (x0, x1) = (-w / 2.0 + w * a as f64 / den, -w / 2.0 + w * (a + 1) as f64 / den);
            rect2(&mut m, x0, y - bar / 2.0, x1, y + bar / 2.0);
            b.lines.push(ink(vec![DVec3::new(x0, y - bar / 2.0, 0.0), DVec3::new(x1, y - bar / 2.0, 0.0), DVec3::new(x1, y + bar / 2.0, 0.0), DVec3::new(x0, y + bar / 2.0, 0.0)], true));
        }
        if k < n {
            starts = starts.iter().flat_map(|&a| [3 * a, 3 * a + 2]).collect();
        }
    }
    b.mesh = m;
    let xq = -w / 2.0 + w / 4.0;
    b.lines.push(accent(vec![DVec3::new(xq, top + bar, 0.0), DVec3::new(xq, top - gap * n as f64 - bar, 0.0)], false));
    let ni = n as i64;
    b.fact(Fact::count("Stages shown", ni + 1));
    b.fact(Fact::count("Intervals at the last stage", 1i64 << n).exact(&format!("2{}", sup(ni))));
    b.fact(Fact::len("Length of each", 1.0 / 3f64.powi(n as i32)).exact(&format!("1/3{}", sup(ni))));
    b.fact(Fact::len("Total length", (2.0f64 / 3.0).powi(n as i32)).exact(&format!("(2/3){} → 0", sup(ni))));
    b.fact(Fact::text("Measure of the limit", "0: the removed thirds add up to 1/3 + 2/9 + 4/27 + … = 1"));
    b.fact(Fact::text("Size", "uncountable: as many points as the whole interval"));
    b.fact(dim_fact(2f64.ln() / 3f64.ln(), "log 2 / log 3"));
    b.fact(Fact::text("Amber line", "x = 1/4 = 0.0202…₃ is in the set at every stage, yet it is never an endpoint"));
    resolution(&mut b, w / 3f64.powi(n as i32), w / 3f64.powi(n as i32 + 1));
    b
}

// ---------------------------------------------------------- dragon curve

const D4: [(i64, i64); 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];

/// The Heighway dragon after `n` folds as lattice points: the k-th turn is
/// left when the odd part of k is 1 mod 4, right otherwise.
fn dragon_points(n: usize) -> Vec<(i64, i64)> {
    let steps = 1usize << n;
    let mut pts = Vec::with_capacity(steps + 1);
    let (mut pos, mut d) = ((0i64, 0i64), 0usize);
    pts.push(pos);
    for k in 0..steps {
        if k > 0 {
            let mut odd = k;
            while odd % 2 == 0 {
                odd /= 2;
            }
            d = if odd % 4 == 1 { (d + 1) % 4 } else { (d + 3) % 4 };
        }
        pos = (pos.0 + D4[d].0, pos.1 + D4[d].1);
        pts.push(pos);
    }
    pts
}

/// Send lattice points to the plane by the similarity taking the first point
/// to (−L/2, 0) and the last to (L/2, 0).
fn place_ends(pts: &[(i64, i64)], len: f64) -> Vec<DVec3> {
    let s = pts[0];
    let e = *pts.last().unwrap();
    let ed = DVec2::new((e.0 - s.0) as f64, (e.1 - s.1) as f64);
    let k = len / ed.length_squared();
    pts.iter()
        .map(|q| {
            let z = DVec2::new((q.0 - s.0) as f64, (q.1 - s.1) as f64);
            let w = DVec2::new(z.x * ed.x + z.y * ed.y, z.y * ed.x - z.x * ed.y) * k;
            DVec3::new(w.x - len / 2.0, w.y, 0.0)
        })
        .collect()
}

fn dragon(p: &P) -> Built {
    let n = p.u("depth");
    let len = 2.4;
    let pts = dragon_points(n);
    let seg = len / 2f64.powf(n as f64 / 2.0);
    let mut b = Built::new(Kind::Flat);
    b.lines.push(faint(vec![DVec3::new(-len / 2.0, 0.0, 0.0), DVec3::new(len / 2.0, 0.0, 0.0)], false));
    b.lines.push(ink(place_ends(&pts, len), false));
    let lam = (1.0 + (28.0 + 3.0 * 87f64.sqrt()).cbrt() + (28.0 - 3.0 * 87f64.sqrt()).cbrt()) / 3.0;
    let ni = n as i64;
    b.fact(Fact::count("Folds", ni));
    b.fact(Fact::count("Segments", 1i64 << n).exact(&format!("2{}", sup(ni))));
    b.fact(Fact::len("Distance between the ends", len));
    b.fact(Fact::len("Segment length", seg).exact(&format!("L / √2{}", sup(ni))));
    b.fact(Fact::len("Length", len * 2f64.powf(n as f64 / 2.0)).exact(&format!("L · √2{} → ∞", sup(ni))));
    b.fact(Fact::area("Area of the limit", len * len / 2.0).exact("L²/2"));
    b.fact(Fact::num("Dimension of the curve", 2.0).exact("2: it fills a region"));
    b.fact(Fact::num("Dimension of its boundary", 2.0 * lam.log2()).exact("2 log₂ λ, λ = (1 + ∛(28 + 3√87) + ∛(28 − 3√87))/3, the real root of λ³ − λ² − 2"));
    b.fact(Fact::text("Self-avoiding", "it touches itself at corners but never runs along the same segment twice"));
    b.fact(Fact::text("Tiling", "four copies turned about one end fill the plane around it"));
    resolution(&mut b, seg, seg / 2f64.sqrt());
    if n == 18 {
        b.note("18 folds is the most that fits in 400,000 segments: every fold doubles them and the path never runs straight on, so none can be merged.");
    }
    b
}

// ---------------------------------------------------------- Hilbert curve

/// Cell of the Hilbert curve of side `side` (a power of 2) at index `d`.
fn hilbert_d2xy(side: u64, d: u64) -> (u64, u64) {
    let (mut x, mut y, mut t) = (0u64, 0u64, d);
    let mut s = 1u64;
    while s < side {
        let rx = 1 & (t / 2);
        let ry = 1 & (t ^ rx);
        if ry == 0 {
            if rx == 1 {
                x = s - 1 - x;
                y = s - 1 - y;
            }
            std::mem::swap(&mut x, &mut y);
        }
        x += s * rx;
        y += s * ry;
        t /= 4;
        s *= 2;
    }
    (x, y)
}

fn grid_curve(cells: &[(i64, i64)], side: usize, s: f64) -> Vec<DVec3> {
    let c = s / side as f64;
    merge_collinear(cells).iter().map(|q| DVec3::new(-s / 2.0 + c * (q.0 as f64 + 0.5), -s / 2.0 + c * (q.1 as f64 + 0.5), 0.0)).collect()
}

fn hilbert_cells(n: usize) -> Vec<(i64, i64)> {
    let side = 1u64 << n;
    (0..side * side).map(|d| hilbert_d2xy(side, d)).map(|(x, y)| (x as i64, y as i64)).collect()
}

fn hilbert(p: &P) -> Built {
    let n = p.u("depth");
    let s = 3.0;
    let side = 1usize << n;
    let cells = hilbert_cells(n);
    let mut b = Built::new(Kind::Flat);
    b.lines.push(faint(vec![DVec3::new(-1.5, -1.5, 0.0), DVec3::new(1.5, -1.5, 0.0), DVec3::new(1.5, 1.5, 0.0), DVec3::new(-1.5, 1.5, 0.0)], true));
    b.lines.push(ink(grid_curve(&cells, side, s), false));
    let c = s / side as f64;
    let ni = n as i64;
    b.fact(Fact::count("Order", ni));
    b.fact(Fact::count("Cells visited", (side * side) as i64).exact(&format!("4{}", sup(ni))));
    b.fact(Fact::len("Step", c).exact(&format!("3 / 2{}", sup(ni))));
    b.fact(Fact::len("Length", s * (side as f64 - 1.0 / side as f64)).exact(&format!("3 (2{} − 2{})", sup(ni), sup(-ni))));
    b.fact(Fact::num("Dimension of the limit", 2.0).exact("2: it passes through every point of the square"));
    b.fact(Fact::text("Limit", "a continuous map from [0, 1] onto the square, nowhere differentiable (Hilbert, 1891)"));
    b.fact(Fact::text("Locality", "points close along the curve are close in the square; it is used to order data in space"));
    resolution(&mut b, c, c / 2.0);
    b
}

// ------------------------------------------------------------ Peano curve

/// Cell of Peano's curve of order `n` at index `i`: Peano's own digit rule.
fn peano_cell(n: usize, i: u64) -> (u64, u64) {
    let mut digits = vec![0u64; 2 * n];
    let mut t = i;
    for k in (0..2 * n).rev() {
        digits[k] = t % 3;
        t /= 3;
    }
    let (mut x, mut y) = (0u64, 0u64);
    let (mut sum_even, mut sum_odd) = (0u64, 0u64);
    for j in 0..n {
        let a = digits[2 * j];
        let bdig = digits[2 * j + 1];
        // x digit flipped by the parity of earlier y-digits, y digit by the x-digits so far.
        let xd = if sum_odd % 2 == 1 { 2 - a } else { a };
        sum_even += a;
        let yd = if sum_even % 2 == 1 { 2 - bdig } else { bdig };
        sum_odd += bdig;
        x = 3 * x + xd;
        y = 3 * y + yd;
    }
    (x, y)
}

fn peano_cells(n: usize) -> Vec<(i64, i64)> {
    let total = 9u64.pow(n as u32);
    (0..total).map(|i| peano_cell(n, i)).map(|(x, y)| (x as i64, y as i64)).collect()
}

fn peano(p: &P) -> Built {
    let n = p.u("depth");
    let s = 3.0;
    let side = 3usize.pow(n as u32);
    let cells = peano_cells(n);
    let mut b = Built::new(Kind::Flat);
    b.lines.push(faint(vec![DVec3::new(-1.5, -1.5, 0.0), DVec3::new(1.5, -1.5, 0.0), DVec3::new(1.5, 1.5, 0.0), DVec3::new(-1.5, 1.5, 0.0)], true));
    b.lines.push(ink(grid_curve(&cells, side, s), false));
    let c = s / side as f64;
    let ni = n as i64;
    b.fact(Fact::count("Order", ni));
    b.fact(Fact::count("Cells visited", (side * side) as i64).exact(&format!("9{}", sup(ni))));
    b.fact(Fact::len("Step", c).exact(&format!("3 / 3{}", sup(ni))));
    b.fact(Fact::len("Length", s * (side as f64 - 1.0 / side as f64)).exact(&format!("3 (3{} − 3{})", sup(ni), sup(-ni))));
    b.fact(Fact::num("Dimension of the limit", 2.0).exact("2: it passes through every point of the square"));
    b.fact(Fact::text("Ends", "opposite corners of the square"));
    b.fact(Fact::text("History", "the first space-filling curve, Giuseppe Peano, 1890"));
    resolution(&mut b, c, c / 3.0);
    b
}

// ----------------------------------------------------------- Gosper curve

const D6: [(i64, i64); 6] = [(1, 0), (0, 1), (-1, 1), (-1, 0), (0, -1), (1, -1)];

/// The flowsnake of order `n` on the triangular lattice (basis 1, e^(iπ/3)):
/// A → A−B−−B+A++AA+B−, B → +A−BB−−B−A++A+B, turns of 60°.
fn gosper_points(n: usize) -> Vec<(i64, i64)> {
    fn walk(sym: u8, n: usize, pos: &mut (i64, i64), dir: &mut usize, out: &mut Vec<(i64, i64)>) {
        if n == 0 {
            pos.0 += D6[*dir].0;
            pos.1 += D6[*dir].1;
            out.push(*pos);
            return;
        }
        let rule: &[u8] = if sym == b'A' { b"A-B--B+A++AA+B-" } else { b"+A-BB--B-A++A+B" };
        for &c in rule {
            match c {
                b'+' => *dir = (*dir + 1) % 6,
                b'-' => *dir = (*dir + 5) % 6,
                _ => walk(c, n - 1, pos, dir, out),
            }
        }
    }
    let mut out = vec![(0, 0)];
    let (mut pos, mut dir) = ((0i64, 0i64), 0usize);
    walk(b'A', n, &mut pos, &mut dir, &mut out);
    out
}

fn tri_lattice(q: (i64, i64)) -> DVec2 {
    DVec2::new(q.0 as f64 + 0.5 * q.1 as f64, 3f64.sqrt() / 2.0 * q.1 as f64)
}

fn gosper(p: &P) -> Built {
    let n = p.u("depth");
    let pts = gosper_points(n);
    let merged = merge_collinear(&pts);
    let flat: Vec<DVec2> = merged.iter().map(|q| tri_lattice(*q)).collect();
    let (mut lo, mut hi) = (DVec2::splat(f64::INFINITY), DVec2::splat(f64::NEG_INFINITY));
    for q in &flat {
        lo = lo.min(*q);
        hi = hi.max(*q);
    }
    let k = 3.4 / (hi - lo).max_element().max(1.0);
    let mid = (lo + hi) * 0.5;
    let mut b = Built::new(Kind::Flat);
    b.lines.push(ink(flat.iter().map(|q| v3((*q - mid) * k)).collect(), false));
    let seg = k;
    let ni = n as i64;
    b.fact(Fact::count("Order", ni));
    b.fact(Fact::count("Segments", 7i64.pow(n as u32)).exact(&format!("7{}", sup(ni))));
    b.fact(Fact::len("Segment length", seg));
    b.fact(Fact::len("Distance between the ends", seg * 7f64.powf(n as f64 / 2.0)).exact(&format!("√7{} segments", sup(ni))));
    b.fact(Fact::num("Dimension of the curve", 2.0).exact("2: it fills the Gosper island"));
    b.fact(Fact::num("Dimension of the island's boundary", 2.0 * 3f64.ln() / 7f64.ln()).exact("2 log 3 / log 7"));
    b.fact(Fact::text("Self-avoiding", "it visits no lattice point twice"));
    b.fact(Fact::text("Gosper island", "seven islands joined make one √7 times larger; they tile the plane"));
    b.fact(Fact::text("Rules", "A → A−B−−B+A++AA+B−, B → +A−BB−−B−A++A+B, turns of 60°"));
    resolution(&mut b, seg, seg / 7f64.sqrt());
    if n == 6 {
        b.note("Order 6 is the deepest that fits the drawing budget: order 7 has 823,543 segments.");
    }
    b
}

// ---------------------------------------------------------- Lévy C curve

/// Step k of the stage-n Lévy C curve points along popcount(k) quarter turns.
fn levy_points(n: usize) -> Vec<(i64, i64)> {
    let steps = 1u64 << n;
    let mut pts = Vec::with_capacity(steps as usize + 1);
    let mut pos = (0i64, 0i64);
    pts.push(pos);
    for k in 0..steps {
        let d = D4[(k.count_ones() % 4) as usize];
        pos = (pos.0 + d.0, pos.1 + d.1);
        pts.push(pos);
    }
    pts
}

fn levy(p: &P) -> Built {
    let n = p.u("depth");
    let len = 2.0;
    let pts = merge_collinear(&levy_points(n));
    let seg = len / 2f64.powf(n as f64 / 2.0);
    let mut b = Built::new(Kind::Flat);
    b.lines.push(faint(vec![DVec3::new(-len / 2.0, 0.0, 0.0), DVec3::new(len / 2.0, 0.0, 0.0)], false));
    b.lines.push(ink(place_ends(&pts, len), false));
    let ni = n as i64;
    b.fact(Fact::count("Stage", ni));
    b.fact(Fact::count("Segments", 1i64 << n).exact(&format!("2{}", sup(ni))));
    b.fact(Fact::len("Segment length", seg).exact(&format!("L / √2{}", sup(ni))));
    b.fact(Fact::len("Length", len * 2f64.powf(n as f64 / 2.0)).exact(&format!("L · √2{} → ∞", sup(ni))));
    b.fact(Fact::num("Dimension of the curve", 2.0).exact("2: the limit has interior points (Lévy, 1938)"));
    b.fact(Fact::num("Dimension of its boundary (not known in closed form)", 1.9340).exact("≈ 1.9340 (Duvall and Keesling, 1999)"));
    b.fact(Fact::text("Overlaps", "unlike the dragon curve it runs over some of its own segments"));
    resolution(&mut b, seg, seg / 2f64.sqrt());
    b
}

// ---------------------------------------------------------- Barnsley fern

/// The four maps (a, b, c, d, e, f): (x, y) ↦ (a x + b y + e, c x + d y + f), with probabilities.
const FERN: [([f64; 6], f64); 4] = [
    ([0.0, 0.0, 0.0, 0.16, 0.0, 0.0], 0.01),
    ([0.85, 0.04, -0.04, 0.85, 0.0, 1.6], 0.85),
    ([0.20, -0.26, 0.23, 0.22, 0.0, 1.6], 0.07),
    ([-0.15, 0.28, 0.26, 0.24, 0.0, 0.44], 0.07),
];

struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Rng {
        Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03)
    }
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
}

fn fern_points(count: usize, seed: u64) -> (Vec<DVec2>, Vec<u8>) {
    let mut rng = Rng::new(seed);
    let mut q = DVec2::ZERO;
    let mut pts = Vec::with_capacity(count);
    let mut which = Vec::with_capacity(count);
    let skip = 20;
    for i in 0..count + skip {
        let r = rng.unit();
        let mut acc = 0.0;
        let mut k = 3;
        for (j, (_, pr)) in FERN.iter().enumerate() {
            acc += pr;
            if r < acc {
                k = j;
                break;
            }
        }
        let m = FERN[k].0;
        q = DVec2::new(m[0] * q.x + m[1] * q.y + m[4], m[2] * q.x + m[3] * q.y + m[5]);
        if i >= skip {
            pts.push(q);
            which.push(k as u8);
        }
    }
    (pts, which)
}

fn barnsley(p: &P) -> Built {
    let count = p.u("points");
    let (pts, which) = fern_points(count, p.u("seed") as u64);
    let k = 0.38;
    let mid = DVec2::new(0.237, 5.0);
    let mut b = Built::new(Kind::Flat);
    b.points = pts.iter().map(|q| v3((*q - mid) * k)).collect();
    b.point_vals = which.iter().map(|&w| w as f32 / 3.0).collect();
    let tip = DVec2::new(640.0 / 241.0, 2400.0 / 241.0);
    cross_mark(&mut b.lines, (tip - mid) * k, 0.06);
    let dets: Vec<f64> = FERN.iter().map(|(m, _)| m[0] * m[3] - m[1] * m[2]).collect();
    let sum: f64 = dets.iter().map(|d| d.abs()).sum();
    b.fact(Fact::text("f1, stem (p = 0.01)", "(x, y) ↦ (0, 0.16 y)"));
    b.fact(Fact::text("f2, ever smaller leaflets (p = 0.85)", "(x, y) ↦ (0.85 x + 0.04 y, −0.04 x + 0.85 y + 1.6)"));
    b.fact(Fact::text("f3, largest left leaflet (p = 0.07)", "(x, y) ↦ (0.20 x − 0.26 y, 0.23 x + 0.22 y + 1.6)"));
    b.fact(Fact::text("f4, largest right leaflet (p = 0.07)", "(x, y) ↦ (−0.15 x + 0.28 y, 0.26 x + 0.24 y + 0.44)"));
    b.fact(Fact::text("Tip of the fern (amber)", "the fixed point of f2, (640/241, 2400/241)"));
    b.fact(Fact::num("Sum of |det| of the maps", sum).exact("0 + 0.7241 + 0.1038 + 0.1088 = 0.9367"));
    b.fact(Fact::text("Area of the fern", "0: it lies in the union of its four images, whose areas add to at most 0.9367 of its own"));
    b.fact(Fact::count("Points drawn", pts.len() as i64));
    b.fact(Fact::text("Colour", "by the map that placed the point"));
    b.note("The walk starts at (0, 0), the fixed point of f1, which lies on the fern, so every point it visits lies on the fern too; the first 20 are skipped all the same.");
    b
}

// ----------------------------------------------------- Apollonian gasket

const APOLLO_ROOTS: &[&str] = &["−1, 2, 2, 3", "−2, 3, 6, 7", "−3, 5, 8, 8", "−6, 11, 14, 15"];
const APOLLO_K: [[i64; 4]; 4] = [[-1, 2, 2, 3], [-2, 3, 6, 7], [-3, 5, 8, 8], [-6, 11, 14, 15]];

#[derive(Clone, Copy, Debug)]
struct Circ {
    /// Curvature, negative for the outer circle.
    k: i64,
    /// Curvature times centre, as a complex number.
    w: DVec2,
    /// The same as Gaussian integers, for the (−1, 2, 2, 3) gasket.
    wi: (i64, i64),
}

/// All circles of the packing with curvature at most `kmax`, generated by
/// Descartes reflections; also returns how many quadruples were checked
/// exactly against Descartes' theorem.
fn apollonian_circles(root: usize, kmax: i64) -> (Vec<Circ>, usize) {
    let ks = APOLLO_K[root];
    let start: [Circ; 4] = if root == 0 {
        // Exact placement: k·z are Gaussian integers.
        let mk = |k: i64, a: i64, b: i64| Circ { k, w: DVec2::new(a as f64, b as f64), wi: (a, b) };
        [mk(-1, 0, 0), mk(2, 1, 0), mk(2, -1, 0), mk(3, 0, 2)]
    } else {
        let a = -ks[0] as f64;
        let (k1, k2, k3) = (ks[1] as f64, ks[2] as f64, ks[3] as f64);
        let z1 = DVec2::new(1.0 / a - 1.0 / k1, 0.0);
        let r2 = 1.0 / a - 1.0 / k2;
        let d12 = 1.0 / k1 + 1.0 / k2;
        let x = (r2 * r2 + z1.x * z1.x - d12 * d12) / (2.0 * z1.x);
        // When the three centres are collinear the square root would only amplify rounding.
        let h2 = r2 * r2 - x * x;
        let z2 = DVec2::new(x, if h2 < 1e-12 { 0.0 } else { h2.sqrt() });
        let (w0, w1, w2) = (DVec2::ZERO, z1 * k1, z2 * k2);
        let s = w0 + w1 + w2;
        let root = csqrt(cmul(w0, w1) + cmul(w1, w2) + cmul(w2, w0)) * 2.0;
        let pick = |w3: DVec2| ((w3 / k3 - z1).length() - (1.0 / k1 + 1.0 / k3)).abs() + ((w3 / k3 - z2).length() - (1.0 / k2 + 1.0 / k3)).abs();
        let w3 = if pick(s + root) < pick(s - root) { s + root } else { s - root };
        [Circ { k: ks[0], w: w0, wi: (0, 0) }, Circ { k: ks[1], w: w1, wi: (0, 0) }, Circ { k: ks[2], w: w2, wi: (0, 0) }, Circ { k: ks[3], w: w3, wi: (0, 0) }]
    };
    let mut circles: Vec<Circ> = start.to_vec();
    let mut checked = 0usize;
    let flip = |a: &Circ, b: &Circ, c: &Circ, old: &Circ| Circ {
        k: 2 * (a.k + b.k + c.k) - old.k,
        w: 2.0 * (a.w + b.w + c.w) - old.w,
        wi: (2 * (a.wi.0 + b.wi.0 + c.wi.0) - old.wi.0, 2 * (a.wi.1 + b.wi.1 + c.wi.1) - old.wi.1),
    };
    let mut stack: Vec<[Circ; 4]> = Vec::new();
    for m in 0..4 {
        let o: Vec<Circ> = (0..4).filter(|&j| j != m).map(|j| start[j]).collect();
        stack.push([o[0], o[1], o[2], start[m]]);
    }
    while let Some([a, b, c, old]) = stack.pop() {
        let n = flip(&a, &b, &c, &old);
        if n.k > kmax {
            continue;
        }
        checked += 1;
        circles.push(n);
        stack.push([a, b, n, c]);
        stack.push([a, c, n, b]);
        stack.push([b, c, n, a]);
    }
    (circles, checked)
}

fn apollonian(p: &P) -> Built {
    let root = p.u("root");
    let cut = p.f("cut");
    let a = -APOLLO_K[root][0];
    let kmax = (cut * a as f64).floor() as i64;
    let (circles, checked) = apollonian_circles(root, kmax);
    let scale = 1.5 * a as f64; // outer radius 1/a drawn as 1.5
    let px = 950.0 / 3.2 * 1.5; // pixels per unit radius of the outer circle, roughly
    let mut b = Built::new(Kind::Flat);
    let mut covered = 0.0;
    for (i, c) in circles.iter().enumerate() {
        let r = 1.0 / (c.k as f64).abs() * scale;
        let centre = if c.k == 0 { DVec2::ZERO } else { c.w / c.k as f64 * scale };
        let segs = ((TAU * r / 1.5 * px / 3.0).ceil() as usize).clamp(8, 360);
        let pts: Vec<DVec3> = (0..segs).map(|j| v3(centre + DVec2::from_angle(TAU * j as f64 / segs as f64) * r)).collect();
        if i < 4 {
            b.lines.push(accent(pts, true));
        } else {
            b.lines.push(ink(pts, true));
        }
        if c.k > 0 {
            covered += (a as f64 / c.k as f64).powi(2);
        }
    }
    let ks = APOLLO_K[root];
    b.fact(Fact::text("Starting curvatures (amber)", &format!("{}, {}, {}, {}", ks[0], ks[1], ks[2], ks[3])));
    b.fact(Fact::text("Descartes' theorem", "(k₁ + k₂ + k₃ + k₄)² = 2(k₁² + k₂² + k₃² + k₄²); the new circle in a gap is k = 2(k₁ + k₂ + k₃) − k_old"));
    b.fact(Fact::text("Centres", "the same rule holds for k·z, curvature times centre as a complex number"));
    b.fact(Fact::count("Circles drawn", circles.len() as i64));
    b.fact(Fact::count("Largest curvature drawn", circles.iter().map(|c| c.k).max().unwrap_or(0)));
    b.fact(Fact::text("Every curvature an integer", &format!("yes: all {} curvatures are whole numbers, each new one 2(k₁ + k₂ + k₃) − k_old of whole numbers", circles.len())));
    if root == 0 {
        b.fact(Fact::text("Exact check", &format!("all {checked} new circles satisfy both Descartes equations exactly in integers, centres included")));
    }
    b.fact(Fact::num("Share of the outer disc covered by the drawn circles", covered).exact("Σ (k_outer / k)² → 1: what is left has area 0"));
    b.fact(Fact::num("Hausdorff dimension (not known in closed form)", 1.305_686_729).exact("≈ 1.305686729 (McMullen, 1998, and later refinements)"));
    b.fact(Fact::text("Counting", "the number of circles with curvature below K grows like K^1.3057… (Kontorovich and Oh, 2011)"));
    b.note("Circles are drawn down to the chosen fraction of the outer radius; the default stops below 1/2000 of it, well under a pixel.");
    b
}

// ------------------------------------------------------- Pythagoras tree

fn pythagoras(p: &P) -> Built {
    let alpha = p.f("angle").to_radians();
    let n = p.u("depth");
    let s = 0.6;
    let mut m = TriMesh::new();
    let mut b = Built::new(Kind::Flat);
    let mut squares = 0usize;
    // Each entry: base from a to b, square built on its left.
    let mut level = vec![(DVec2::new(-s / 2.0, -1.2), DVec2::new(s / 2.0, -1.2))];
    let mut smallest = s;
    for k in 0..=n {
        let mut next = Vec::with_capacity(level.len() * 2);
        for &(a, c) in &level {
            let e = c - a;
            let up = e.perp();
            let (d1, d2) = (c + up, a + up);
            poly2(&mut m, &[a, c, d1, d2]);
            b.lines.push(ink(vec![v3(a), v3(c), v3(d1), v3(d2)], true));
            squares += 1;
            smallest = smallest.min(e.length());
            if k < n {
                let apex = d2 + rot(d1 - d2, alpha) * alpha.cos();
                if k == 0 {
                    b.lines.push(accent(vec![v3(d2), v3(d1), v3(apex)], true));
                }
                next.push((d2, apex));
                next.push((apex, d1));
            }
        }
        level = next;
    }
    b.mesh = m;
    let (c, sn) = (alpha.cos(), alpha.sin());
    let ni = n as i64;
    b.fact(Fact::count("Levels after the first square", ni));
    b.fact(Fact::count("Squares", squares as i64).exact(&format!("2{} − 1", sup(ni + 1))));
    b.fact(Fact::text("Triangle (amber)", &format!("right angle at the top; legs c cos α and c sin α, α = {:.1}°", p.f("angle"))));
    b.fact(Fact::area("Area of the squares on each level", s * s).exact("s² (cos²α + sin²α)ᵏ = s², by Pythagoras"));
    b.fact(Fact::area("Total area of all squares drawn", s * s * (n + 1) as f64).exact(&format!("{} s²", n + 1)));
    b.fact(Fact::len("Side of the first square s", s));
    b.fact(Fact::len("Largest square on the last level", s * c.max(sn).powi(n as i32)).exact(&format!("s · max(cos α, sin α){}", sup(ni))));
    if (p.f("angle") - 45.0).abs() < 1e-9 {
        b.fact(Fact::text("Bounding box of the limit", "6s × 4s"));
    }
    b.fact(Fact::text("Overlaps", "from some level on, squares of different branches overlap; the areas above count each square in full"));
    resolution(&mut b, smallest, smallest * c.max(sn));
    b
}

// -------------------------------------------------------- Vicsek fractal

fn vicsek_cells(n: usize, saltire: bool) -> Vec<(u32, u32)> {
    let keep: [(u32, u32); 5] = if saltire { [(1, 1), (0, 0), (2, 0), (0, 2), (2, 2)] } else { [(1, 1), (0, 1), (2, 1), (1, 0), (1, 2)] };
    let mut cells = vec![(0u32, 0u32)];
    for _ in 0..n {
        cells = cells.iter().flat_map(|&(x, y)| keep.iter().map(move |&(a, c)| (3 * x + a, 3 * y + c))).collect();
    }
    cells
}

fn vicsek(p: &P) -> Built {
    let n = p.u("depth");
    let saltire = p.u("form") == 1;
    let s = 3.0;
    let side = 3usize.pow(n as u32);
    let c = s / side as f64;
    let cells = vicsek_cells(n, saltire);
    let mut m = TriMesh::new();
    if saltire {
        for &(x, y) in &cells {
            rect2(&mut m, -s / 2.0 + c * x as f64, -s / 2.0 + c * y as f64, -s / 2.0 + c * (x + 1) as f64, -s / 2.0 + c * (y + 1) as f64);
        }
    } else {
        let set: HashSet<(u32, u32)> = cells.iter().copied().collect();
        for (x0, y0, x1, y1) in merge_rects(side, |x, y| set.contains(&(x as u32, y as u32))) {
            rect2(&mut m, -s / 2.0 + c * x0 as f64, -s / 2.0 + c * y0 as f64, -s / 2.0 + c * x1 as f64, -s / 2.0 + c * y1 as f64);
        }
    }
    let ni = n as i64;
    let mut b = Built::new(Kind::Flat);
    b.mesh = m;
    b.lines.push(faint(vec![DVec3::new(-1.5, -1.5, 0.0), DVec3::new(1.5, -1.5, 0.0), DVec3::new(1.5, 1.5, 0.0), DVec3::new(-1.5, 1.5, 0.0)], true));
    b.fact(Fact::count("Stage", ni));
    b.fact(Fact::count("Squares", 5i64.pow(n as u32)).exact(&format!("5{}", sup(ni))));
    b.fact(Fact::len("Side of each square", c).exact(&format!("3 / 3{}", sup(ni))));
    b.fact(Fact::area("Area", s * s * (5.0f64 / 9.0).powi(n as i32)).exact(&format!("9 · (5/9){} → 0", sup(ni))));
    b.fact(dim_fact(5f64.ln() / 3f64.ln(), "log 5 / log 3"));
    b.fact(Fact::text(
        if saltire { "Saltire form" } else { "Cross form" },
        if saltire { "the squares meet only at corners; the limit contains both diagonals of the square" } else { "the limit contains the two lines through the middle of the square and is a tree: it has no loops" },
    ));
    resolution(&mut b, c, c / 3.0);
    b
}

// --------------------------------------------------------------- T-square

/// Squares of the T-square through stage n as (centre, side).
fn t_squares(n: usize, s: f64) -> Vec<(DVec2, f64)> {
    let mut out = vec![(DVec2::ZERO, s)];
    // (centre, side, corner direction that points back into the parent)
    let mut front: Vec<(DVec2, f64, Option<DVec2>)> = vec![(DVec2::ZERO, s, None)];
    for _ in 0..n {
        let mut next = Vec::with_capacity(front.len() * 3);
        for &(c, w, back) in &front {
            for d in [DVec2::new(1.0, 1.0), DVec2::new(-1.0, 1.0), DVec2::new(-1.0, -1.0), DVec2::new(1.0, -1.0)] {
                if Some(d) == back {
                    continue;
                }
                let cc = c + d * (w / 2.0);
                next.push((cc, w / 2.0, Some(-d)));
                out.push((cc, w / 2.0));
            }
        }
        front = next;
    }
    out
}

fn t_square(p: &P) -> Built {
    let n = p.u("depth");
    let s = 1.5;
    let sq = t_squares(n, s);
    let mut m = TriMesh::new();
    for &(c, w) in &sq {
        rect2(&mut m, c.x - w / 2.0, c.y - w / 2.0, c.x + w / 2.0, c.y + w / 2.0);
    }
    let mut b = Built::new(Kind::Flat);
    b.mesh = m;
    let box_ = |h: f64| vec![DVec3::new(-h, -h, 0.0), DVec3::new(h, -h, 0.0), DVec3::new(h, h, 0.0), DVec3::new(-h, h, 0.0)];
    b.lines.push(faint(box_(s), true));
    b.lines.push(accent(box_(s / 2.0), true));
    let ni = n as i64;
    let finest = s / 2f64.powi(n as i32);
    b.fact(Fact::count("Stage", ni));
    b.fact(Fact::count("Squares", sq.len() as i64).exact(&format!("2 · 3{} − 1", sup(ni))));
    b.fact(Fact::len("Side of the first square (amber) s", s));
    b.fact(Fact::len("Side of the smallest squares", finest).exact(&format!("s / 2{}", sup(ni))));
    b.fact(Fact::area("Area covered", s * s * (4.0 - 3.0 * 0.75f64.powi(n as i32))).exact(&format!("s² (4 − 3 (3/4){})", sup(ni))));
    b.fact(Fact::area("Area of the limit", 4.0 * s * s).exact("4s²: it fills the square of side 2s (faint)"));
    b.fact(Fact::num("Dimension of the limit", 2.0).exact("2"));
    b.fact(Fact::text("Overlaps", "each new square overlaps only its parent, by a quarter of itself"));
    resolution(&mut b, finest, finest / 2.0);
    b
}

// ------------------------------------------------------------- Mandelbulb

fn mandelbulb(p: &P) -> Built {
    let n = p.i("power");
    let iter = p.i("iter");
    let mut b = Built::new(Kind::Space);
    b.shader = Some(Shader { kind: "mandelbulb", params: vec![n as f64, iter as f64] });
    b.frame_box = Some((DVec3::splat(-1.2), DVec3::splat(1.2)));
    b.fact(Fact::text("Rule", "c is in the set when 0, c, c^n + c, … stays bounded"));
    b.fact(Fact::text("Power formula (White and Nylander, 2009)", "for v = r(sin θ cos φ, sin θ sin φ, cos θ): vⁿ = rⁿ(sin nθ cos nφ, sin nθ sin nφ, cos nθ)"));
    b.fact(Fact::count("Power n", n));
    b.fact(Fact::count("Iterations per ray step", iter));
    b.fact(Fact::count("Turns about the z axis that leave it unchanged", n - 1).exact("n − 1: turning c by 2π/(n − 1) turns every orbit with it"));
    b.fact(Fact::count("Mirror planes through the z axis", n - 1).exact("n − 1, one of them y = 0"));
    b.note("There is no three-dimensional number system that behaves like the complex numbers, so this formula is a chosen analogue of z ↦ zⁿ + c, not a forced one.");
    b
}

// ------------------------------------------------------- Lorenz attractor

fn lorenz_rhs(s: DVec3, sigma: f64, rho: f64, beta: f64) -> DVec3 {
    DVec3::new(sigma * (s.y - s.x), s.x * (rho - s.z) - s.y, s.x * s.y - beta * s.z)
}

/// The tangent map J(s)·v.
fn lorenz_jv(s: DVec3, v: DVec3, sigma: f64, rho: f64, beta: f64) -> DVec3 {
    DVec3::new(sigma * (v.y - v.x), (rho - s.z) * v.x - v.y - s.x * v.z, s.y * v.x + s.x * v.y - beta * v.z)
}

/// One RK4 step of the state with its tangent vector.
fn lorenz_step(s: DVec3, v: DVec3, dt: f64, k: (f64, f64, f64)) -> (DVec3, DVec3) {
    let f = |s: DVec3, v: DVec3| (lorenz_rhs(s, k.0, k.1, k.2), lorenz_jv(s, v, k.0, k.1, k.2));
    let (a1, b1) = f(s, v);
    let (a2, b2) = f(s + a1 * (dt / 2.0), v + b1 * (dt / 2.0));
    let (a3, b3) = f(s + a2 * (dt / 2.0), v + b2 * (dt / 2.0));
    let (a4, b4) = f(s + a3 * dt, v + b3 * dt);
    (s + (a1 + 2.0 * a2 + 2.0 * a3 + a4) * (dt / 6.0), v + (b1 + 2.0 * b2 + 2.0 * b3 + b4) * (dt / 6.0))
}

const LORENZ_DT: f64 = 0.001;
const LORENZ_SKIP: f64 = 10.0;

/// The trajectory after the transient, and the largest Lyapunov exponent measured along it.
fn lorenz_run(k: (f64, f64, f64), time: f64) -> (Vec<DVec3>, f64, Option<f64>) {
    let mut s = DVec3::new(1.0, 1.0, 1.0);
    let mut v = DVec3::X;
    for _ in 0..(LORENZ_SKIP / LORENZ_DT) as usize {
        s = lorenz_step(s, v, LORENZ_DT, k).0;
    }
    let steps = (time / LORENZ_DT).round() as usize;
    let mut out = Vec::with_capacity(steps + 1);
    out.push(s);
    let mut twin = s + DVec3::new(1e-9, 0.0, 0.0);
    let mut parted = None;
    let mut log_sum = 0.0;
    for i in 0..steps {
        let (s2, v2) = lorenz_step(s, v, LORENZ_DT, k);
        let len = v2.length();
        log_sum += len.ln();
        s = s2;
        v = v2 / len;
        out.push(s);
        if parted.is_none() {
            twin = lorenz_step(twin, DVec3::X, LORENZ_DT, k).0;
            if (twin - s).length() > 1.0 {
                parted = Some((i + 1) as f64 * LORENZ_DT);
            }
        }
    }
    (out, log_sum / time, parted)
}

fn lorenz(p: &P) -> Built {
    let (sigma, rho, beta) = (p.f("sigma"), p.f("rho"), p.f("beta"));
    let time = p.f("time");
    let (traj, lyap, parted) = lorenz_run((sigma, rho, beta), time);
    let (mut lo, mut hi) = (DVec3::splat(f64::INFINITY), DVec3::splat(f64::NEG_INFINITY));
    for q in &traj {
        lo = lo.min(*q);
        hi = hi.max(*q);
    }
    let k = 3.2 / (hi - lo).max_element().max(1e-6);
    let mid = (lo + hi) * 0.5;
    let place = |q: DVec3| (q - mid) * k;
    let mut b = Built::new(Kind::Space);
    b.lines.push(ink(traj.iter().map(|q| place(*q)).collect(), false));
    let mark = |b: &mut Built, q: DVec3, r: f64| {
        for d in [DVec3::X, DVec3::Y, DVec3::Z] {
            b.lines.push(accent(vec![place(q) - d * r, place(q) + d * r], false));
        }
    };
    mark(&mut b, DVec3::ZERO, 0.05);
    let classic = (sigma - 10.0).abs() < 1e-9 && (rho - 28.0).abs() < 1e-9 && (beta - 8.0 / 3.0).abs() < 1e-6;
    b.fact(Fact::text("Equations", "x′ = σ(y − x), y′ = x(ρ − z) − y, z′ = xy − βz"));
    b.fact(Fact::text("Parameters", &format!("σ = {}, ρ = {}, β = {}", fmt_num(sigma), fmt_num(rho), if (beta - 8.0 / 3.0).abs() < 1e-6 { "8/3".to_string() } else { fmt_num(beta) })));
    b.fact(Fact::text("Fixed point at the origin", "(0, 0, 0)"));
    if rho > 1.0 {
        let q = (beta * (rho - 1.0)).sqrt();
        mark(&mut b, DVec3::new(q, q, rho - 1.0), 0.05);
        mark(&mut b, DVec3::new(-q, -q, rho - 1.0), 0.05);
        b.fact(Fact::text("Fixed points C± (amber)", &format!("(±√(β(ρ − 1)), ±√(β(ρ − 1)), ρ − 1) = (±{}, ±{}, {})", fmt_num(q), fmt_num(q), fmt_num(rho - 1.0))));
        if sigma > beta + 1.0 {
            let rh = sigma * (sigma + beta + 3.0) / (sigma - beta - 1.0);
            b.fact(Fact::num("C± lose stability for ρ above", rh).exact(if classic { "σ(σ + β + 3)/(σ − β − 1) = 470/19" } else { "σ(σ + β + 3)/(σ − β − 1)" }));
        }
    } else {
        b.fact(Fact::text("Other fixed points", "none: for ρ ≤ 1 every solution falls into the origin"));
    }
    b.fact(Fact::num("Divergence of the flow", -(sigma + 1.0 + beta)).exact(if classic { "−(σ + 1 + β) = −41/3: every volume shrinks by e^(−41t/3)" } else { "−(σ + 1 + β): volumes shrink" }));
    b.fact(Fact::num("Largest Lyapunov exponent, measured on this trajectory", lyap));
    if classic {
        b.fact(Fact::num("Largest Lyapunov exponent, by long computation", 0.9056).exact("≈ 0.9056 (Viswanath, 2004)"));
    }
    b.fact(Fact::text("Method", &format!("fourth-order Runge–Kutta with a fixed step of {} from (1, 1, 1); the first {} time units are discarded", LORENZ_DT, LORENZ_SKIP)));
    b.fact(Fact::len("Time drawn", time));
    b.fact(Fact::text(
        "Sensitivity",
        &match parted {
            Some(t) => format!("a twin started 10⁻⁹ away is more than 1 unit off after t = {:.1}", t),
            None => "a twin started 10⁻⁹ away stays within 1 unit over the time drawn".into(),
        },
    ));
    b.note("Nearby starts separate roughly like e^(0.9t), so the order of loops around C+ and C− cannot be forecast far ahead, though the shape they trace is always the same.");
    b
}

// ------------------------------------------------------------------ tests

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shapes::{build, find};
    use serde_json::json;

    fn built(id: &str, params: serde_json::Value) -> Built {
        build(id, &params).unwrap_or_else(|e| panic!("{id}: {e}")).0
    }

    #[test]
    fn every_name_is_here() {
        let names = [
            "Mandelbrot set", "Julia set", "Koch snowflake", "Sierpiński triangle", "Sierpiński carpet", "Sierpiński tetrahedron", "Menger sponge", "Cantor set",
            "dragon curve", "Heighway dragon", "Hilbert curve", "Peano curve", "Gosper curve", "flowsnake", "Lévy C curve", "Barnsley fern", "Apollonian gasket",
            "Pythagoras tree", "Vicsek fractal", "T-square", "Mandelbulb", "Lorenz attractor",
        ];
        let all = specs();
        for n in names {
            assert!(all.iter().any(|s| s.name.eq_ignore_ascii_case(n) || s.aka.iter().any(|a| a.eq_ignore_ascii_case(n))), "{n}");
        }
    }

    #[test]
    fn koch_areas_and_perimeters_are_exact() {
        for n in 0..=6 {
            let b = built("koch-snowflake", json!({ "depth": n }));
            let ring: Vec<DVec2> = b.lines[0].pts.iter().map(|q| q.truncate()).collect();
            assert_eq!(ring.len(), 3 * 4usize.pow(n));
            let a0 = 9.0 * 3f64.sqrt() / 4.0;
            let want = a0 * (8.0 / 5.0 - 0.6 * (4.0f64 / 9.0).powi(n as i32));
            assert!((polygon_area(&ring) - want).abs() < 1e-9 * want, "n = {n}");
            assert!((b.mesh.area() - want).abs() < 1e-9 * want, "fill n = {n}");
            let per = kit_len(&ring);
            assert!((per - 9.0 * (4.0f64 / 3.0).powi(n as i32)).abs() < 1e-9 * per);
        }
    }

    fn kit_len(r: &[DVec2]) -> f64 {
        (0..r.len()).map(|i| (r[(i + 1) % r.len()] - r[i]).length()).sum()
    }

    #[test]
    fn sierpinski_triangle_counts_and_area() {
        for n in 0..=6u32 {
            let b = built("sierpinski-triangle", json!({ "depth": n }));
            assert_eq!(b.mesh.tri.len(), 3usize.pow(n));
            let a0 = 9.0 * 3f64.sqrt() / 4.0;
            assert!((b.mesh.area() - a0 * 0.75f64.powi(n as i32)).abs() < 1e-9);
        }
    }

    #[test]
    fn carpet_rectangles_cover_exactly_the_kept_cells() {
        for n in 0..=4usize {
            let size = 3usize.pow(n as u32);
            let masks: Vec<u32> = (0..size).map(|x| digit_ones(x, n)).collect();
            let rects = merge_rects(size, |x, y| masks[x] & masks[y] == 0);
            let mut seen = vec![false; size * size];
            for (x0, y0, x1, y1) in rects {
                for y in y0..y1 {
                    for x in x0..x1 {
                        assert!(!seen[y * size + x], "overlap");
                        assert!(masks[x] & masks[y] == 0, "covers a hole");
                        seen[y * size + x] = true;
                    }
                }
            }
            assert_eq!(seen.iter().filter(|&&s| s).count(), 8usize.pow(n as u32));
            let b = built("sierpinski-carpet", json!({ "depth": n }));
            assert!((b.mesh.area() - 9.0 * (8.0f64 / 9.0).powi(n as i32)).abs() < 1e-9);
        }
    }

    #[test]
    fn sierpinski_tetrahedron_keeps_its_surface_and_halves_its_volume() {
        let v0 = 27.0 / (6.0 * 2f64.sqrt());
        for n in 0..=5 {
            let b = built("sierpinski-tetrahedron", json!({ "depth": n }));
            assert_eq!(b.mesh.tri.len(), 4 * 4usize.pow(n));
            assert!((b.mesh.volume() - v0 * 0.5f64.powi(n as i32)).abs() < 1e-9, "n = {n}: {}", b.mesh.volume());
            assert!((b.mesh.area() - 9.0 * 3f64.sqrt()).abs() < 1e-9);
        }
    }

    #[test]
    fn menger_volume_and_surface_are_exact() {
        for n in 0..=3 {
            let b = built("menger-sponge", json!({ "depth": n }));
            let v = 27.0 * (20.0f64 / 27.0).powi(n);
            let a = 9.0 * (2.0 * (20.0f64 / 9.0).powi(n) + 4.0 * (8.0f64 / 9.0).powi(n));
            assert!((b.mesh.volume() - v).abs() < 1e-9 * v, "n = {n}: volume {} want {v}", b.mesh.volume());
            assert!((b.mesh.area() - a).abs() < 1e-9 * a, "n = {n}: area {} want {a}", b.mesh.area());
        }
        let b = built("menger-sponge", json!({ "depth": 4 }));
        assert!((b.mesh.volume() - 27.0 * (20.0f64 / 27.0).powi(4)).abs() < 1e-8);
    }

    #[test]
    fn cantor_stage_lengths() {
        let b = built("cantor-set", json!({ "depth": 5 }));
        // 1 + 2 + … + 32 bars, plus the amber line.
        assert_eq!(b.lines.len(), 63 + 1);
        assert_eq!(b.mesh.tri.len(), 2 * 63);
        // 1/4 = 0.0202…₃ is in every stage.
        let mut starts: Vec<u64> = vec![0];
        for k in 1..=12u32 {
            starts = starts.iter().flat_map(|&a| [3 * a, 3 * a + 2]).collect();
            let den = 3u64.pow(k) as f64;
            assert!(starts.iter().any(|&a| a as f64 / den <= 0.25 && 0.25 <= (a + 1) as f64 / den));
            assert_eq!(starts.len(), 1 << k);
        }
    }

    #[test]
    fn dragon_never_retraces_and_ends_right() {
        for n in 0..=14 {
            let pts = dragon_points(n);
            assert_eq!(pts.len(), (1 << n) + 1);
            let mut edges = HashSet::new();
            for w in pts.windows(2) {
                let e = if w[0] < w[1] { (w[0], w[1]) } else { (w[1], w[0]) };
                assert!(edges.insert(e), "edge used twice at n = {n}");
            }
            let e = pts.last().unwrap();
            assert_eq!(e.0 * e.0 + e.1 * e.1, 1 << n, "|end|² = 2ⁿ");
        }
        let b = built("dragon-curve", json!({ "depth": 18 }));
        let l = &b.lines[1].pts;
        assert!((l[0] - DVec3::new(-1.2, 0.0, 0.0)).length() < 1e-12 && (l[l.len() - 1] - DVec3::new(1.2, 0.0, 0.0)).length() < 1e-9);
        assert_eq!(b.segment_count(), 1 + (1 << 18));
    }

    fn check_space_filling(cells: &[(i64, i64)], side: i64) {
        assert_eq!(cells.len() as i64, side * side);
        let set: HashSet<_> = cells.iter().copied().collect();
        assert_eq!(set.len(), cells.len(), "a cell visited twice");
        assert!(cells.iter().all(|c| c.0 >= 0 && c.1 >= 0 && c.0 < side && c.1 < side));
        for w in cells.windows(2) {
            assert_eq!((w[0].0 - w[1].0).abs() + (w[0].1 - w[1].1).abs(), 1, "jump");
        }
    }

    #[test]
    fn hilbert_visits_every_cell_once() {
        for n in 1..=7 {
            let cells = hilbert_cells(n);
            check_space_filling(&cells, 1 << n);
            assert_eq!(cells[0], (0, 0));
            assert_eq!(*cells.last().unwrap(), ((1 << n) - 1, 0));
        }
    }

    #[test]
    fn peano_visits_every_cell_once_corner_to_corner() {
        for n in 1..=4 {
            let cells = peano_cells(n);
            let side = 3i64.pow(n as u32);
            check_space_filling(&cells, side);
            assert_eq!(cells[0], (0, 0));
            assert_eq!(*cells.last().unwrap(), (side - 1, side - 1));
        }
        let b = built("peano-curve", json!({}));
        assert!(b.segment_count() < crate::shapes::MAX_SEGMENTS);
    }

    #[test]
    fn gosper_is_self_avoiding() {
        for n in 0..=5 {
            let pts = gosper_points(n);
            assert_eq!(pts.len(), 7usize.pow(n as u32) + 1);
            let set: HashSet<_> = pts.iter().copied().collect();
            assert_eq!(set.len(), pts.len(), "a lattice point visited twice at n = {n}");
            let e = tri_lattice(*pts.last().unwrap());
            assert!((e.length_squared() - 7f64.powi(n as i32)).abs() < 1e-6);
        }
    }

    #[test]
    fn levy_ends_and_length() {
        for n in 0..=12 {
            let pts = levy_points(n);
            let e = *pts.last().unwrap();
            assert_eq!(e.0 * e.0 + e.1 * e.1, 1 << n);
        }
        let b = built("levy-c-curve", json!({}));
        assert!(b.segment_count() < crate::shapes::MAX_SEGMENTS);
        let l = &b.lines[1].pts;
        assert!((l[l.len() - 1] - DVec3::new(1.0, 0.0, 0.0)).length() < 1e-9);
    }

    #[test]
    fn fern_points_lie_in_the_attractor_box() {
        let (pts, which) = fern_points(50_000, 7);
        assert_eq!(pts.len(), 50_000);
        assert!(which.iter().all(|&w| w < 4));
        for q in &pts {
            assert!(q.x > -2.1820 - 1e-3 && q.x < 2.6558 + 1e-3 && q.y >= 0.0 && q.y < 9.9983 + 1e-3, "{q}");
        }
        // The tip is the fixed point of f2.
        let m = FERN[1].0;
        let t = DVec2::new(640.0 / 241.0, 2400.0 / 241.0);
        let ft = DVec2::new(m[0] * t.x + m[1] * t.y + m[4], m[2] * t.x + m[3] * t.y + m[5]);
        assert!((ft - t).length() < 1e-12);
        let probs: f64 = FERN.iter().map(|f| f.1).sum();
        assert!((probs - 1.0).abs() < 1e-12);
    }

    #[test]
    fn apollonian_gasket_is_integral_and_exact() {
        let (circles, checked) = apollonian_circles(0, 2000);
        assert_eq!(checked + 4, circles.len());
        let mut set = HashSet::new();
        for c in &circles {
            assert!(set.insert((c.k, c.wi)), "duplicate circle {c:?}");
            assert_eq!(c.w, DVec2::new(c.wi.0 as f64, c.wi.1 as f64));
        }
        // Small curvatures in order.
        let mut ks: Vec<i64> = circles.iter().map(|c| c.k).collect();
        ks.sort();
        // Four circles of curvature 6: each touches the outer circle, one 2-circle and one 3-circle.
        assert_eq!(&ks[..13], &[-1, 2, 2, 3, 3, 6, 6, 6, 6, 11, 11, 11, 11]);
        // Every generated quadruple satisfies both Descartes equations exactly.
        let mut stack: Vec<[Circ; 4]> = Vec::new();
        let s = &circles[..4];
        for m in 0..4 {
            let o: Vec<Circ> = (0..4).filter(|&j| j != m).map(|j| s[j]).collect();
            stack.push([o[0], o[1], o[2], s[m]]);
        }
        let mut n = 0;
        while let Some([a, b, c, old]) = stack.pop() {
            let d = Circ { k: 2 * (a.k + b.k + c.k) - old.k, w: DVec2::ZERO, wi: (2 * (a.wi.0 + b.wi.0 + c.wi.0) - old.wi.0, 2 * (a.wi.1 + b.wi.1 + c.wi.1) - old.wi.1) };
            if d.k > 300 {
                continue;
            }
            let q = [a, b, c, d];
            let sk: i64 = q.iter().map(|x| x.k).sum();
            assert_eq!(sk * sk, 2 * q.iter().map(|x| x.k * x.k).sum::<i64>());
            let (sr, si) = (q.iter().map(|x| x.wi.0).sum::<i64>(), q.iter().map(|x| x.wi.1).sum::<i64>());
            let sq = |x: (i64, i64)| (x.0 * x.0 - x.1 * x.1, 2 * x.0 * x.1);
            let s2 = q.iter().map(|x| sq(x.wi)).fold((0, 0), |acc, v| (acc.0 + v.0, acc.1 + v.1));
            assert_eq!(sq((sr, si)), (2 * s2.0, 2 * s2.1));
            // Tangency of the new circle with the three it fills between.
            let gz = |wi: (i64, i64)| DVec2::new(wi.0 as f64, wi.1 as f64);
            for t in [a, b, c] {
                let (zd, zt) = (gz(d.wi) / d.k as f64, gz(t.wi) / t.k as f64);
                let want = if t.k < 0 { 1.0 / -t.k as f64 - 1.0 / d.k as f64 } else { 1.0 / t.k as f64 + 1.0 / d.k as f64 };
                assert!(((zd - zt).length() - want).abs() < 1e-12);
            }
            n += 1;
            stack.push([a, b, d, c]);
            stack.push([a, c, d, b]);
            stack.push([b, c, d, a]);
        }
        assert!(n > 50);
        // The other root quadruples also close up.
        for root in 1..4 {
            let (cs, _) = apollonian_circles(root, 400);
            let s = &cs[..4];
            for i in 0..4 {
                for j in i + 1..4 {
                    let (zi, zj) = (s[i].w / s[i].k as f64, s[j].w / s[j].k as f64);
                    let (ri, rj) = (1.0 / s[i].k as f64, 1.0 / s[j].k as f64);
                    let want = if s[i].k < 0 { -ri - rj } else { ri + rj };
                    assert!(((zi - zj).length() - want).abs() < 1e-9, "root {root} circles {i}, {j}: {:?} {:?} {} {}", s[i], s[j], (zi - zj).length(), want);
                }
            }
        }
    }

    #[test]
    fn pythagoras_levels_have_equal_area() {
        for angle in [30.0, 45.0, 62.5] {
            let b = built("pythagoras-tree", json!({ "angle": angle, "depth": 6 }));
            assert_eq!(b.lines.len() - 1, 127);
            // Squares as drawn, grouped by level: 1, 2, 4, …
            let mut idx = 0;
            for k in 0..=6 {
                let mut area = 0.0;
                for _ in 0..(1 << k) {
                    while b.lines[idx].tone != crate::shapes::Tone::Ink {
                        idx += 1;
                    }
                    let q: Vec<DVec2> = b.lines[idx].pts.iter().map(|v| v.truncate()).collect();
                    area += polygon_area(&q).abs();
                    idx += 1;
                }
                assert!((area - 0.36).abs() < 1e-12, "angle {angle} level {k}: {area}");
            }
        }
    }

    #[test]
    fn vicsek_counts_and_area() {
        for form in 0..2 {
            for n in 0..=4 {
                let b = built("vicsek-fractal", json!({ "form": form, "depth": n }));
                assert!((b.mesh.area() - 9.0 * (5.0f64 / 9.0).powi(n)).abs() < 1e-9);
                assert_eq!(vicsek_cells(n as usize, form == 1).len(), 5usize.pow(n as u32));
            }
        }
    }

    #[test]
    fn t_square_union_area_is_exact() {
        for n in 0..=5usize {
            let s = 1.0;
            let sq = t_squares(n, s);
            assert_eq!(sq.len(), 2 * 3usize.pow(n as u32) - 1);
            // Rasterise on the grid every square edge lies on.
            let g = 1usize << (n + 2);
            let cell = 2.0 * s / g as f64;
            let mut count = 0;
            for j in 0..g {
                for i in 0..g {
                    let c = DVec2::new(-s + cell * (i as f64 + 0.5), -s + cell * (j as f64 + 0.5));
                    if sq.iter().any(|(q, w)| (c - *q).abs().max_element() < w / 2.0) {
                        count += 1;
                    }
                }
            }
            let want = s * s * (4.0 - 3.0 * 0.75f64.powi(n as i32));
            assert!((count as f64 * cell * cell - want).abs() < 1e-12, "n = {n}");
        }
    }

    #[test]
    fn lorenz_fixed_points_and_exponent() {
        let (s, r, b) = (10.0, 28.0, 8.0 / 3.0);
        let q = (b * (r - 1.0)) as f64;
        for p in [DVec3::ZERO, DVec3::new(q.sqrt(), q.sqrt(), r - 1.0), DVec3::new(-q.sqrt(), -q.sqrt(), r - 1.0)] {
            assert!(lorenz_rhs(p, s, r, b).length() < 1e-12);
        }
        let (traj, lyap, parted) = lorenz_run((s, r, b), 200.0);
        assert!(traj.iter().all(|p| p.is_finite() && p.z > -1.0 && p.z < 60.0));
        assert!((lyap - 0.9056).abs() < 0.06, "{lyap}");
        assert!(parted.is_some());
    }

    #[test]
    fn mandelbrot_membership() {
        assert_eq!(critical_orbit(DVec2::new(0.1, 0.1), 100), Orbit::Cardioid);
        assert_eq!(critical_orbit(DVec2::new(-1.0, 0.1), 100), Orbit::Disk);
        assert!(matches!(critical_orbit(DVec2::new(1.0, 0.0), 100), Orbit::Escapes(_)));
        assert!(matches!(critical_orbit(DVec2::new(0.0, 1.0), 100), Orbit::Cycle(_, 2)));
        assert!(matches!(critical_orbit(DVec2::new(0.4, 0.4), 100), Orbit::Escapes(_)));
        let c = rabbit_c();
        let f = cmul(cmul(c, c), c) + 2.0 * cmul(c, c) + c + DVec2::X;
        assert!(f.length() < 1e-12 && c.y > 0.0);
        let mut z = DVec2::ZERO;
        for _ in 0..3 {
            z = cmul(z, z) + c;
        }
        assert!(z.length() < 1e-10, "the rabbit's 0 has period 3");
        // Points of the drawn cardioid have a neutral fixed point.
        for i in 0..50 {
            let t = TAU * i as f64 / 50.0;
            let c = DVec2::new(0.5 * t.cos() - 0.25 * (2.0 * t).cos(), 0.5 * t.sin() - 0.25 * (2.0 * t).sin());
            let w = csqrt(DVec2::new(1.0 - 4.0 * c.x, -4.0 * c.y));
            assert!(((DVec2::X - w).length() - 1.0).abs() < 1e-9);
        }
        let s = siegel_c();
        assert!((s - DVec2::new(-0.390_540_870_218_4, -0.586_787_907_347)).length() < 1e-9);
    }

    #[test]
    fn view_curve_follows_the_box() {
        let card = |t: f64| DVec2::new(0.5 * t.cos() - 0.25 * (2.0 * t).cos(), 0.5 * t.sin() - 0.25 * (2.0 * t).sin());
        // Whole curve.
        let all = curve_in_box(&card, 0.0, TAU, 1.0, DVec2::splat(-2.0), DVec2::splat(2.0), 0.01);
        let len: f64 = all.iter().map(|r| r.windows(2).map(|w| (w[1] - w[0]).length()).sum::<f64>()).sum();
        assert!((len - 4.0).abs() < 1e-3, "cardioid perimeter {len}");
        // A tiny window near the cusp's neighbour still gets fine steps.
        let c0 = card(1.0);
        let small = curve_in_box(&card, 0.0, TAU, 1.0, c0 - 1e-4, c0 + 1e-4, 1e-6);
        assert!(!small.is_empty());
        assert!(small.iter().flatten().count() < 2000);
    }

    #[test]
    fn default_depths_reach_the_pixel() {
        // Space-filling curves open at a readable stage (at the pixel they fill their region solid); their deepest stage reaches the pixel.
        for id in ["koch-snowflake", "sierpinski-triangle", "sierpinski-carpet", "cantor-set", "hilbert-curve", "peano-curve", "levy-c-curve", "pythagoras-tree", "vicsek-fractal", "t-square"] {
            let max = find(id).unwrap().params.iter().find(|p| p.key == "depth").map_or(0.0, |p| p.max);
            let b = built(id, json!({ "depth": max }));
            assert!(b.notes.iter().any(|n| n == RES_NOTE), "{id}: {:?}", b.notes);
        }
        assert!(find("gosper-curve").is_some());
    }
}
