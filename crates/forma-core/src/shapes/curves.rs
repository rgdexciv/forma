//! Curves: conic sections, classic curves and spirals. Each curve is drawn
//! by adaptive sampling; its measures come from closed forms where they
//! exist and otherwise from adaptive quadrature of the exact parametrisation.
//! Unbounded curves are drawn over a window set by an extent parameter.

use super::flat::{adapt, angle_arc, faint_circle, faint_seg, gcd, mark, polar, quad, spec, CONICS, CURVED, SPIRALS};
use super::kit::{accent, faint, ink, lift};
use super::{Built, Fact, Kind, Param, Spec, P};
use glam::{DVec2, DVec3};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

pub fn specs() -> Vec<Spec> {
    let mut v = conic_specs();
    v.extend(spiral_specs());
    v
}

/// Draw `f` on `[t0, t1]` in ink; returns the points.
fn draw(b: &mut Built, f: impl Fn(f64) -> DVec2, t0: f64, t1: f64, n0: usize, closed: bool) -> Vec<DVec2> {
    let mut pts = adapt(&f, t0, t1, n0, 1e-4);
    if closed {
        pts.pop();
    }
    b.lines.push(ink(lift(&pts), closed));
    pts
}

/// Fill a closed point ring (a simple loop).
fn fill(b: &mut Built, pts: &[DVec2]) {
    b.mesh.region(pts, &[], 0.0);
}

fn arclen(df: impl Fn(f64) -> DVec2, a: f64, b: f64) -> f64 {
    quad(|t| df(t).length(), a, b)
}

/// ½∫(x y' − y x') dt: the area swept, counted with winding.
fn green(f: impl Fn(f64) -> (DVec2, DVec2), a: f64, b: f64) -> f64 {
    quad(
        |t| {
            let (p, d) = f(t);
            0.5 * p.perp_dot(d)
        },
        a,
        b,
    )
}

fn hline(b: &mut Built, y: f64, x0: f64, x1: f64) {
    faint_seg(b, DVec2::new(x0, y), DVec2::new(x1, y));
}

fn vline(b: &mut Built, x: f64, y0: f64, y1: f64) {
    faint_seg(b, DVec2::new(x, y0), DVec2::new(x, y1));
}

/// Complex product and helpers on DVec2.
fn cmul(a: DVec2, b: DVec2) -> DVec2 {
    DVec2::new(a.x * b.x - a.y * b.y, a.x * b.y + a.y * b.x)
}

fn cis(t: f64) -> DVec2 {
    DVec2::new(t.cos(), t.sin())
}

// ------------------------------------------------------------------ specs

fn conic_specs() -> Vec<Spec> {
    let ext = |v: f64| Param::num("ext", "Extent shown", 0.5, 8.0, 0.01, v);
    let ratio = |p: i64, q: i64| vec![Param::int("p", "Ratio numerator p", 1, 12, p), Param::int("q", "Ratio denominator q", 1, 9, q)];
    vec![
        spec(
            "parabola",
            "Parabola",
            CONICS,
            &[],
            &[],
            "The points equally far from a focus and a line, the directrix: y = x²/4f. Its eccentricity is 1, and rays parallel to the axis reflect through the focus.",
            vec![Param::num("f", "Focal length f", 0.1, 2.0, 0.01, 0.5), ext(2.0)],
            parabola,
        ),
        spec(
            "hyperbola",
            "Hyperbola",
            CONICS,
            &[],
            &[],
            "The points whose distances to two foci differ by 2a: x²/a² − y²/b² = 1. Two branches between the asymptotes y = ±(b/a)x.",
            vec![Param::num("a", "Semi-axis a", 0.2, 2.0, 0.01, 1.0), Param::num("b", "Semi-axis b", 0.2, 2.0, 0.01, 0.75), ext(3.0)],
            hyperbola,
        ),
        spec(
            "catenary",
            "Catenary",
            CONICS,
            &[],
            &["chainette"],
            "The curve of a hanging chain, y = a·cosh(x/a). The area under any stretch of it is a times its length.",
            vec![Param::num("a", "Parameter a", 0.2, 3.0, 0.01, 1.0), ext(2.0)],
            catenary,
        ),
        spec(
            "cycloid",
            "Cycloid",
            CONICS,
            &[],
            &[],
            "The path of a point on a rolling circle. One arch is 8r long and encloses 3πr², three times the circle.",
            vec![Param::num("r", "Circle radius", 0.1, 1.0, 0.01, 0.3), Param::int("n", "Arches", 1, 4, 2)],
            cycloid,
        ),
        spec(
            "epicycloid",
            "Epicycloid",
            CONICS,
            &[],
            &[],
            "The path of a point on a circle rolling round the outside of another, radii R : r = p : q. It has p cusps and closes after q turns; total length 8q(R + r).",
            [ratio(3, 1), vec![Param::num("s", "Outer radius", 0.5, 2.5, 0.01, 1.6)]].concat(),
            epicycloid,
        ),
        spec(
            "hypocycloid",
            "Hypocycloid",
            CONICS,
            &[],
            &[],
            "The path of a point on a circle rolling round the inside of another, radii R : r = p : q. It has p cusps; total length 8q(R − r).",
            [ratio(5, 1), vec![Param::num("s", "Fixed radius R", 0.5, 2.5, 0.01, 1.6)]].concat(),
            hypocycloid,
        ),
        spec(
            "epitrochoid",
            "Epitrochoid",
            CONICS,
            &[],
            &[],
            "Like an epicycloid but traced by a pen at distance d from the rolling circle's centre. The area counted with winding is πq[(R + r)² + d²(R + r)/r].",
            [ratio(5, 1), vec![Param::num("d", "Pen distance ÷ r", 0.0, 3.0, 0.01, 0.6), Param::num("s", "Fixed radius R", 0.3, 2.0, 0.01, 1.1)]].concat(),
            epitrochoid,
        ),
        spec(
            "hypotrochoid",
            "Hypotrochoid",
            CONICS,
            &[],
            &["spirograph curve"],
            "A spirograph curve: a pen at distance d from the centre of a circle rolling inside another. The area counted with winding is πq[(R − r)² − d²(R − r)/r].",
            [ratio(5, 3), vec![Param::num("d", "Pen distance ÷ r", 0.0, 3.0, 0.01, 1.6667), Param::num("s", "Fixed radius R", 0.3, 2.5, 0.01, 1.4)]].concat(),
            hypotrochoid,
        ),
        spec("cardioid", "Cardioid", CONICS, &[CURVED], &[], "The heart-shaped epicycloid with one cusp, r = 2a(1 + cos θ). Length 16a, area 6πa².", vec![Param::num("a", "a", 0.1, 1.0, 0.01, 0.6)], cardioid),
        spec("nephroid", "Nephroid", CONICS, &[], &[], "The kidney-shaped epicycloid with two cusps. Length 24a, area 12πa².", vec![Param::num("a", "a", 0.1, 1.0, 0.01, 0.5)], nephroid),
        spec("deltoid", "Deltoid", CONICS, &[], &["Steiner curve", "tricuspoid"], "The hypocycloid with three cusps. Length 16a, area 2πa², and every tangent cuts off a segment 4a long inside it.", vec![Param::num("a", "a", 0.1, 1.0, 0.01, 0.5)], deltoid),
        spec("astroid", "Astroid", CONICS, &[], &["tetracuspid"], "The hypocycloid with four cusps, x = a·cos³t, y = a·sin³t. Length 6a, area 3πa²/8.", vec![Param::num("a", "a", 0.2, 2.5, 0.01, 1.6)], astroid),
        spec(
            "limacon",
            "Limaçon",
            CONICS,
            &[],
            &["limacon", "limaçon of Pascal"],
            "r = b + a·cos θ. With a > b it has an inner loop; with a = b it is a cardioid. Loop areas are exact.",
            vec![Param::num("a", "a", 0.1, 2.0, 0.01, 1.2), Param::num("b", "b", 0.1, 2.0, 0.01, 0.8)],
            limacon,
        ),
        spec(
            "lemniscate",
            "Lemniscate",
            CONICS,
            &[],
            &["lemniscate of Bernoulli"],
            "The figure eight whose points have product of distances to the foci (±c, 0) equal to c². Area 2c²; its length is 2ϖa, ϖ the lemniscate constant, a = c√2.",
            vec![Param::num("c", "Focal distance c", 0.2, 1.5, 0.01, 1.0)],
            lemniscate,
        ),
        spec(
            "cassini-oval",
            "Cassini oval",
            CONICS,
            &[],
            &["Cassini ovals", "Cassinian oval"],
            "The points whose distances to two foci multiply to b². One oval when b > a, two when b < a, the lemniscate when b = a.",
            vec![Param::num("a", "Focal distance a", 0.2, 1.5, 0.01, 1.0), Param::num("b", "b", 0.2, 2.0, 0.01, 1.1)],
            cassini,
        ),
        spec(
            "rose-curve",
            "Rose curve",
            CONICS,
            &[],
            &["rose", "rhodonea"],
            "r = a·cos(kθ) with k = p/q. Whole odd k gives k petals, whole even k gives 2k.",
            [ratio(3, 1), vec![Param::num("a", "Petal length a", 0.3, 2.0, 0.01, 1.6)]].concat(),
            rose,
        ),
        spec(
            "lissajous-curve",
            "Lissajous curve",
            CONICS,
            &[],
            &["Lissajous figure", "Bowditch curve"],
            "x = A·sin(at + δ), y = B·sin(bt): two perpendicular vibrations. With a and b coprime and a phase in general position it crosses itself 2ab − a − b times.",
            vec![
                Param::int("a", "Frequency a", 1, 12, 3),
                Param::int("b", "Frequency b", 1, 12, 2),
                Param::num("d", "Phase δ", 0.0, 180.0, 0.1, 90.0),
                Param::num("w", "Half-width A", 0.3, 2.0, 0.01, 1.6),
                Param::num("h", "Half-height B", 0.3, 2.0, 0.01, 1.2),
            ],
            lissajous,
        ),
        spec(
            "tractrix",
            "Tractrix",
            CONICS,
            &[],
            &["tractory", "equitangential curve"],
            "The path of a weight dragged by a string of length a whose other end moves along a line. Every tangent meets that line at distance a; the area to the line is πa²/2.",
            vec![Param::num("a", "String length a", 0.2, 2.0, 0.01, 1.0), Param::num("t", "Parameter range", 0.5, 6.0, 0.01, 3.0)],
            tractrix,
        ),
        spec(
            "cissoid",
            "Cissoid",
            CONICS,
            &[],
            &["cissoid of Diocles"],
            "y² = x³/(2a − x). Diocles used it to double the cube. The area between it and its asymptote is 3πa², three times the generating circle.",
            vec![Param::num("a", "Circle radius a", 0.1, 1.5, 0.01, 0.5), ext(2.5)],
            cissoid,
        ),
        spec(
            "conchoid",
            "Conchoid",
            CONICS,
            &[],
            &["conchoid of Nicomedes"],
            "Points at distance b either side of a line x = a along every ray from a pole. With b > a the inner branch has a loop of exact area.",
            vec![Param::num("a", "Pole to line a", 0.1, 1.5, 0.01, 0.6), Param::num("b", "Rod b", 0.1, 2.5, 0.01, 1.2), ext(3.0)],
            conchoid,
        ),
        spec(
            "witch-of-agnesi",
            "Witch of Agnesi",
            CONICS,
            &[],
            &["Agnesi curve", "versiera"],
            "y = 8a³/(x² + 4a²). The area between the curve and its asymptote is 4πa², four times the generating circle.",
            vec![Param::num("a", "Circle radius a", 0.1, 1.0, 0.01, 0.5), ext(3.0)],
            witch,
        ),
        spec(
            "folium-of-descartes",
            "Folium of Descartes",
            CONICS,
            &[],
            &["folium"],
            "x³ + y³ = 3axy. Its loop has area 3a²/2, and so does the region between the branches and the asymptote x + y + a = 0.",
            vec![Param::num("a", "a", 0.2, 1.5, 0.01, 0.8), ext(2.5)],
            folium,
        ),
        spec(
            "butterfly-curve",
            "Butterfly curve",
            CONICS,
            &[],
            &["Fay's butterfly"],
            "Temple Fay's transcendental curve r = e^(sin θ) − 2·cos 4θ + sin⁵((2θ − π)/24), closing after θ = 24π. Its measures have no closed form and come from quadrature.",
            vec![Param::num("s", "Scale", 0.1, 1.0, 0.01, 0.42)],
            butterfly,
        ),
        spec(
            "involute",
            "Involute",
            CONICS,
            &[SPIRALS],
            &["involute of a circle"],
            "The path of the end of a taut string unwound from a circle. Its length after unwinding by angle T is aT²/2; gear teeth are shaped by it.",
            vec![Param::num("a", "Circle radius a", 0.05, 1.0, 0.01, 0.3), Param::num("turns", "Turns", 0.1, 4.0, 0.01, 1.5)],
            involute,
        ),
    ]
}

// ------------------------------------------------------------------ conics

fn parabola(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let (f, x) = (p.f("f"), p.f("ext"));
    let y = x * x / (4.0 * f);
    draw(&mut b, |t| DVec2::new(t, t * t / (4.0 * f)), -x, x, 64, false);
    mark(&mut b, DVec2::new(0.0, f), 0.035);
    hline(&mut b, -f, -x, x);
    vline(&mut b, 0.0, -f, y.max(f));
    faint_seg(&mut b, DVec2::new(-2.0 * f, f), DVec2::new(2.0 * f, f));
    // A ray parallel to the axis reflects through the focus.
    let q = DVec2::new(0.5 * x, x * x / (16.0 * f));
    b.lines.push(accent(lift(&[q + DVec2::new(0.0, y.max(f) - q.y + 0.2), q, DVec2::new(0.0, f)]), false));
    let u = x / (2.0 * f);
    b.fact(Fact::text("Focus", &format!("(0, {})", super::flat::g(f))));
    b.fact(Fact::text("Directrix", &format!("y = −{}", super::flat::g(f))));
    b.fact(Fact::num("Eccentricity", 1.0).exact("1"));
    b.fact(Fact::len("Latus rectum", 4.0 * f).exact("4f"));
    b.fact(Fact::len("Length of the drawn arc", 2.0 * f * (u * (1.0 + u * u).sqrt() + u.asinh())).exact("2f[u√(1 + u²) + asinh u], u = X/2f"));
    b.fact(Fact::area("Area between the arc and the chord y = Y", 4.0 * x * y / 3.0).exact("(4/3)·X·Y, Archimedes: 4/3 of the inscribed triangle"));
    b.note("The amber ray comes in parallel to the axis and leaves through the focus.");
    b
}

fn hyperbola(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let (a, bb) = (p.f("a"), p.f("b"));
    let e = p.f("ext").max(1.1 * a);
    let s = (e / bb).asinh().min((e / a).acosh());
    for sg in [1.0, -1.0] {
        draw(&mut b, |t| DVec2::new(sg * a * t.cosh(), bb * t.sinh()), -s, s, 64, false);
    }
    let c = a.hypot(bb);
    for sg in [1.0, -1.0] {
        mark(&mut b, DVec2::new(sg * c, 0.0), 0.035);
        let k = (e / (bb / a)).min(e);
        faint_seg(&mut b, DVec2::new(-k, -sg * k * bb / a), DVec2::new(k, sg * k * bb / a));
        vline(&mut b, sg * a * a / c, -e, e);
    }
    hline(&mut b, 0.0, -e, e);
    let q = DVec2::new(a * 0.8f64.cosh(), bb * 0.8f64.sinh());
    faint_seg(&mut b, DVec2::new(-c, 0.0), q);
    faint_seg(&mut b, DVec2::new(c, 0.0), q);
    let len = 2.0 * arclen(|t| DVec2::new(a * t.sinh(), bb * t.cosh()), -s, s);
    b.fact(Fact::len("Focal distance c", c).exact("√(a² + b²)"));
    b.fact(Fact::num("Eccentricity", c / a).exact("c/a"));
    b.fact(Fact::text("Foci", &format!("(±{}, 0)", super::flat::g(c))));
    b.fact(Fact::text("Asymptotes", &format!("y = ±{}·x", super::flat::g(bb / a))).exact("y = ±(b/a)x"));
    b.fact(Fact::len("Directrices x = ±a²/c", a * a / c).exact("a²/c"));
    b.fact(Fact::len("Latus rectum", 2.0 * bb * bb / a).exact("2b²/a"));
    b.fact(Fact::area("Area between a branch and its chord at the window", a * bb * ((2.0 * s).sinh() / 2.0 - s)).exact("ab(sinh(2S)/2 − S)"));
    b.fact(Fact::len("Length drawn, both branches (by quadrature)", len));
    b
}

fn catenary(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let (a, x) = (p.f("a"), p.f("ext"));
    draw(&mut b, |t| DVec2::new(t, a * (t / a).cosh()), -x, x, 64, false);
    hline(&mut b, 0.0, -x, x);
    b.lines.push(accent(lift(&[DVec2::ZERO, DVec2::new(0.0, a)]), false));
    let len = 2.0 * a * (x / a).sinh();
    b.fact(Fact::len("Length of the drawn arc", len).exact("2a·sinh(X/a)"));
    b.fact(Fact::area("Area under the drawn arc", a * len).exact("2a²·sinh(X/a) = a × length"));
    b.fact(Fact::len("Lowest point height", a).exact("a"));
    b.fact(Fact::len("Radius of curvature at the bottom", a).exact("a"));
    b.fact(Fact::len("Sag (top minus bottom)", a * ((x / a).cosh() - 1.0)).exact("a(cosh(X/a) − 1)"));
    b
}

fn cycloid(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let (r, n) = (p.f("r"), p.u("n").max(1) as f64);
    let ox = -PI * r * n;
    let f = |t: f64| DVec2::new(r * (t - t.sin()) + ox, r * (1.0 - t.cos()));
    draw(&mut b, f, 0.0, TAU * n, 64, false);
    hline(&mut b, 0.0, ox, -ox);
    let t = 0.6 * PI * n + 0.4;
    let c = DVec2::new(r * t + ox, r);
    faint_circle(&mut b, c, r);
    b.lines.push(accent(lift(&[c, f(t)]), false));
    b.fact(Fact::len("Length of one arch", 8.0 * r).exact("8r"));
    b.fact(Fact::area("Area under one arch", 3.0 * PI * r * r).exact("3πr²"));
    b.fact(Fact::len("Total length", 8.0 * r * n).exact("8rN"));
    b.fact(Fact::len("Arch width", TAU * r).exact("2πr"));
    b.note("Upside down, a cycloid is the curve of fastest descent and the one along which every release takes the same time to reach the bottom.");
    b
}

// ---------------------------------------------------------------- roulettes

/// p/q in lowest terms.
fn reduce(p: i64, q: i64) -> (f64, f64) {
    let g = gcd(p.max(1) as u64, q.max(1) as u64) as i64;
    ((p.max(1) / g) as f64, (q.max(1) / g) as f64)
}

/// A point A·e^(it) + B·e^(iβt) and its derivative.
fn two_circles(a: f64, bc: f64, beta: f64) -> impl Fn(f64) -> (DVec2, DVec2) {
    move |t: f64| {
        let (u, w) = (cis(t), cis(beta * t));
        (u * a + w * bc, DVec2::new(-u.y, u.x) * a + DVec2::new(-w.y, w.x) * (bc * beta))
    }
}

fn roulette_facts(b: &mut Built, p: f64, q: f64, len: f64, len_exact: Option<&str>, area: f64, area_exact: &str) {
    b.fact(Fact::text("Ratio R : r", &format!("{p} : {q}")));
    b.fact(Fact::count("Turns to close", q as i64));
    let lf = Fact::len("Length", len);
    b.fact(match len_exact {
        Some(s) => lf.exact(s),
        None => Fact::len("Length (by quadrature)", len),
    });
    b.fact(Fact::area("Area counted with winding", area).exact(area_exact));
}

fn epicycloid(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let (pp, q) = reduce(p.i("p"), p.i("q"));
    let r = p.f("s") / (pp / q + 2.0);
    let rr = r * pp / q;
    let f = two_circles(rr + r, -r, (rr + r) / r);
    let pts = draw(&mut b, |t| f(t).0, 0.0, TAU * q, 256, true);
    if q == 1.0 {
        fill(&mut b, &pts);
    }
    faint_circle(&mut b, DVec2::ZERO, rr);
    let t = 0.3;
    let c = polar(rr + r, t);
    faint_circle(&mut b, c, r);
    b.lines.push(accent(lift(&[c, f(t).0]), false));
    b.fact(Fact::count("Cusps", pp as i64));
    roulette_facts(&mut b, pp, q, 8.0 * q * (rr + r), Some("8q(R + r)"), PI * q * (rr + r) * (rr + 2.0 * r), "πq(R + r)(R + 2r)");
    b
}

fn hypocycloid(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let (mut pp, mut q) = reduce(p.i("p"), p.i("q"));
    if pp <= q {
        pp = q + 1.0;
        (pp, q) = reduce(pp as i64, q as i64);
        b.note("p was raised above q, so the rolling circle fits inside.");
    }
    let rr = p.f("s");
    let r = rr * q / pp;
    let f = two_circles(rr - r, r, -(rr - r) / r);
    let pts = draw(&mut b, |t| f(t).0, 0.0, TAU * q, 256, true);
    if q == 1.0 && pp >= 3.0 {
        fill(&mut b, &pts);
    }
    faint_circle(&mut b, DVec2::ZERO, rr);
    let t = 0.3;
    let c = polar(rr - r, t);
    faint_circle(&mut b, c, r);
    b.lines.push(accent(lift(&[c, f(t).0]), false));
    b.fact(Fact::count("Cusps", pp as i64));
    roulette_facts(&mut b, pp, q, 8.0 * q * (rr - r), Some("8q(R − r)"), PI * q * (rr - r) * (rr - 2.0 * r), "πq(R − r)(R − 2r)");
    if pp == 2.0 * q {
        b.note("With R = 2r the point runs back and forth along a diameter (the Tusi couple).");
    }
    b
}

fn epitrochoid(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let (pp, q) = reduce(p.i("p"), p.i("q"));
    let rr = p.f("s");
    let r = rr * q / pp;
    let d = p.f("d") * r;
    let f = two_circles(rr + r, -d, (rr + r) / r);
    draw(&mut b, |t| f(t).0, 0.0, TAU * q, 512, true);
    faint_circle(&mut b, DVec2::ZERO, rr);
    let c = polar(rr + r, 0.3);
    faint_circle(&mut b, c, r);
    b.lines.push(accent(lift(&[c, f(0.3).0]), false));
    let len = arclen(|t| f(t).1, 0.0, TAU * q);
    roulette_facts(&mut b, pp, q, len, None, PI * q * ((rr + r).powi(2) + d * d * (rr + r) / r), "πq[(R + r)² + d²(R + r)/r]");
    b.fact(Fact::len("Pen distance d", d));
    b
}

fn hypotrochoid(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let (mut pp, mut q) = reduce(p.i("p"), p.i("q"));
    if pp <= q {
        (pp, q) = reduce(q as i64 + 1, q as i64);
        b.note("p was raised above q, so the rolling circle fits inside.");
    }
    let rr = p.f("s");
    let r = rr * q / pp;
    let d = p.f("d") * r;
    let f = two_circles(rr - r, d, -(rr - r) / r);
    draw(&mut b, |t| f(t).0, 0.0, TAU * q, 512, true);
    faint_circle(&mut b, DVec2::ZERO, rr);
    let c = polar(rr - r, 0.3);
    faint_circle(&mut b, c, r);
    b.lines.push(accent(lift(&[c, f(0.3).0]), false));
    let len = arclen(|t| f(t).1, 0.0, TAU * q);
    roulette_facts(&mut b, pp, q, len, None, PI * q * ((rr - r).powi(2) - d * d * (rr - r) / r), "πq[(R − r)² − d²(R − r)/r]");
    b.fact(Fact::len("Pen distance d", d));
    b
}

fn cardioid(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let a = p.f("a");
    let f = |t: f64| polar(2.0 * a * (1.0 + t.cos()), t);
    let pts = draw(&mut b, f, 0.0, TAU, 256, true);
    fill(&mut b, &pts);
    faint_circle(&mut b, DVec2::new(a, 0.0), a);
    b.fact(Fact::len("Length", 16.0 * a).exact("16a"));
    b.fact(Fact::area("Area", 6.0 * PI * a * a).exact("6πa²"));
    b.fact(Fact::text("Polar equation", "r = 2a(1 + cos θ), cusp at the origin"));
    b.fact(Fact::len("Greatest width (along the axis)", 4.0 * a).exact("4a"));
    b
}

fn nephroid(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let a = p.f("a");
    let f = |t: f64| DVec2::new(a * (3.0 * t.cos() - (3.0 * t).cos()), a * (3.0 * t.sin() - (3.0 * t).sin()));
    let pts = draw(&mut b, f, 0.0, TAU, 256, true);
    fill(&mut b, &pts);
    faint_circle(&mut b, DVec2::ZERO, 2.0 * a);
    b.fact(Fact::len("Length", 24.0 * a).exact("24a"));
    b.fact(Fact::area("Area", 12.0 * PI * a * a).exact("12πa²"));
    b.fact(Fact::count("Cusps", 2));
    b.fact(Fact::text("Cusps at", &format!("(±{}, 0)", super::flat::g(2.0 * a))));
    b
}

fn deltoid(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let a = p.f("a");
    let f = |t: f64| DVec2::new(2.0 * a * t.cos() + a * (2.0 * t).cos(), 2.0 * a * t.sin() - a * (2.0 * t).sin());
    let pts = draw(&mut b, f, 0.0, TAU, 256, true);
    fill(&mut b, &pts);
    faint_circle(&mut b, DVec2::ZERO, 3.0 * a);
    b.fact(Fact::len("Length", 16.0 * a).exact("16a"));
    b.fact(Fact::area("Area", 2.0 * PI * a * a).exact("2πa², twice the rolling circle"));
    b.fact(Fact::count("Cusps", 3));
    b.fact(Fact::len("Tangent segment inside", 4.0 * a).exact("4a for every tangent"));
    b
}

fn astroid(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let a = p.f("a");
    let f = |t: f64| DVec2::new(a * t.cos().powi(3), a * t.sin().powi(3));
    let pts = draw(&mut b, f, 0.0, TAU, 256, true);
    fill(&mut b, &pts);
    faint_circle(&mut b, DVec2::ZERO, a);
    // A ladder of length a sliding between the axes touches the astroid.
    let t = 0.9f64;
    b.lines.push(accent(lift(&[DVec2::new(a * t.cos(), 0.0), DVec2::new(0.0, a * t.sin())]), false));
    b.fact(Fact::len("Length", 6.0 * a).exact("6a"));
    b.fact(Fact::area("Area", 3.0 * PI * a * a / 8.0).exact("3πa²/8"));
    b.fact(Fact::count("Cusps", 4));
    b.fact(Fact::len("Tangent segment between the axes", a).exact("a for every tangent"));
    b
}

fn limacon(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let (a, bb) = (p.f("a"), p.f("b"));
    let r = |t: f64| bb + a * t.cos();
    let f = |t: f64| polar(r(t), t);
    let pts = draw(&mut b, f, 0.0, TAU, 256, true);
    // Antiderivative of ½r².
    let big_f = |t: f64| 0.5 * ((bb * bb + 0.5 * a * a) * t + 2.0 * a * bb * t.sin() + 0.25 * a * a * (2.0 * t).sin());
    let len = arclen(|t| DVec2::new(r(t), -a * t.sin()), 0.0, TAU);
    b.fact(Fact::area("½∫r² dθ over a turn", PI * (bb * bb + 0.5 * a * a)).exact("π(b² + a²/2)"));
    if a > bb {
        let t0 = (-bb / a).acos();
        let outer = big_f(t0) - big_f(-t0);
        let inner = big_f(TAU - t0) - big_f(t0);
        let ring: Vec<DVec2> = adapt(&f, -t0, t0, 256, 1e-4);
        fill(&mut b, &ring);
        b.fact(Fact::area("Inside the outer loop", outer).exact("F(θ₀) − F(−θ₀), F = ½[(b² + a²/2)θ + 2ab·sin θ + (a²/4)·sin 2θ], cos θ₀ = −b/a"));
        b.fact(Fact::area("Inner loop", inner).exact("F(2π − θ₀) − F(θ₀)"));
        b.fact(Fact::area("Between the loops", outer - inner));
    } else {
        fill(&mut b, &pts);
        b.fact(Fact::area("Area", PI * (bb * bb + 0.5 * a * a)).exact("π(b² + a²/2)"));
    }
    b.fact(Fact::len("Length (by quadrature)", len));
    b.fact(Fact::text(
        "Kind",
        if a > bb {
            "with an inner loop"
        } else if a == bb {
            "a cardioid"
        } else if bb < 2.0 * a {
            "dimpled"
        } else {
            "convex"
        },
    ));
    b
}

/// The lemniscate constant ϖ = Γ(1/4)²/(2√(2π)).
pub(super) const VARPI: f64 = 2.622_057_554_292_119_8;

fn lemniscate_pt(c: f64, t: f64) -> (DVec2, DVec2) {
    let k = c * 2f64.sqrt();
    let (s, co) = t.sin_cos();
    let d = 1.0 + s * s;
    let p = DVec2::new(k * co / d, k * s * co / d);
    let dd = 2.0 * s * co;
    let dx = k * (-s * d - co * dd) / (d * d);
    let dy = k * ((co * co - s * s) * d - s * co * dd) / (d * d);
    (p, DVec2::new(dx, dy))
}

/// Both loops filled and the figure eight in ink.
fn lemniscate_into(b: &mut Built, c: f64) {
    for (t0, t1) in [(-FRAC_PI_2, FRAC_PI_2), (FRAC_PI_2, 1.5 * PI)] {
        let mut lp = adapt(&|t| lemniscate_pt(c, t).0, t0, t1, 128, 1e-4);
        lp.pop();
        fill(b, &lp);
    }
    draw(b, |t| lemniscate_pt(c, t).0, 0.0, TAU, 256, true);
}

fn lemniscate(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let c = p.f("c");
    lemniscate_into(&mut b, c);
    for s in [-1.0, 1.0] {
        mark(&mut b, DVec2::new(s * c, 0.0), 0.03);
    }
    let q = lemniscate_pt(c, 0.6).0;
    faint_seg(&mut b, DVec2::new(-c, 0.0), q);
    faint_seg(&mut b, DVec2::new(c, 0.0), q);
    let a = c * 2f64.sqrt();
    b.fact(Fact::area("Area (both loops)", 2.0 * c * c).exact("2c² = a²"));
    b.fact(Fact::len("Length", 2.0 * VARPI * a).exact("2ϖa, ϖ = Γ(1/4)²/(2√(2π)), a = c√2"));
    b.fact(Fact::len("Half-width a", a).exact("c√2"));
    b.fact(Fact::text("Product of focal distances", &format!("c² = {} for every point", super::flat::g(c * c))));
    b.fact(Fact::text("Equation", "(x² + y²)² = 2c²(x² − y²), or r² = 2c²·cos 2θ"));
    b
}

/// Cassini oval point from z² = a² + b²·e^(iφ), with the square root's
/// branch followed continuously; `sign` picks the left oval when b < a.
fn cassini_pt(a: f64, b: f64, phi: f64, sign: f64) -> (DVec2, DVec2) {
    let (a2, b2) = (a * a, b * b);
    let w = DVec2::new(a2 + b2 * phi.cos(), b2 * phi.sin());
    let arg = if b > a { phi + (-a2 * phi.sin()).atan2(b2 + a2 * phi.cos()) } else { w.y.atan2(w.x) };
    let z = polar(w.length().sqrt(), 0.5 * arg) * sign;
    // dz/dφ = i·b²·e^(iφ)/(2z).
    let num = DVec2::new(-b2 * phi.sin(), b2 * phi.cos());
    let inv = DVec2::new(z.x, -z.y) / z.length_squared();
    (z, cmul(num, inv) * 0.5)
}

fn cassini(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let a = p.f("a");
    let bb = p.f("b");
    for s in [-1.0, 1.0] {
        mark(&mut b, DVec2::new(s * a, 0.0), 0.03);
    }
    if (bb - a).abs() < 1e-12 {
        lemniscate_into(&mut b, a);
        b.fact(Fact::text("Kind", "b = a: the lemniscate of Bernoulli"));
        b.fact(Fact::area("Area", 2.0 * a * a).exact("2a²"));
        b.fact(Fact::len("Length", 2.0 * VARPI * a * 2f64.sqrt()).exact("2√2·ϖ·a"));
        return b;
    }
    let (area, len) = if bb > a {
        let pts = draw(&mut b, |t| cassini_pt(a, bb, t, 1.0).0, 0.0, 2.0 * TAU, 256, true);
        fill(&mut b, &pts);
        (green(|t| cassini_pt(a, bb, t, 1.0), 0.0, 2.0 * TAU), arclen(|t| cassini_pt(a, bb, t, 1.0).1, 0.0, 2.0 * TAU))
    } else {
        for s in [1.0, -1.0] {
            let pts = draw(&mut b, |t| cassini_pt(a, bb, t, s).0, 0.0, TAU, 256, true);
            fill(&mut b, &pts);
        }
        (2.0 * green(|t| cassini_pt(a, bb, t, 1.0), 0.0, TAU), 2.0 * arclen(|t| cassini_pt(a, bb, t, 1.0).1, 0.0, TAU))
    };
    b.fact(Fact::text("Kind", if bb > a { if bb >= a * 2f64.sqrt() { "one convex oval" } else { "one oval, pinched" } } else { "two ovals" }));
    b.fact(Fact::text("Product of focal distances", &format!("b² = {}", super::flat::g(bb * bb))));
    b.fact(Fact::area("Area (by quadrature)", area));
    b.fact(Fact::len("Length (by quadrature)", len));
    b.fact(Fact::text("Equation", "(x² + y²)² − 2a²(x² − y²) = b⁴ − a⁴"));
    b
}

fn rose(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let (pp, q) = reduce(p.i("p"), p.i("q"));
    let a = p.f("a");
    let k = pp / q;
    let odd = (pp as i64) % 2 == 1 && (q as i64) % 2 == 1;
    let range = if odd { PI * q } else { TAU * q };
    let f = |t: f64| polar(a * (k * t).cos(), t);
    draw(&mut b, f, 0.0, range, 512, true);
    faint_circle(&mut b, DVec2::ZERO, a);
    let petals = if odd { pp } else { 2.0 * pp };
    let len = arclen(|t| DVec2::new(a * (k * t).cos(), -a * k * (k * t).sin()), 0.0, range);
    b.fact(Fact::text("k = p/q", &format!("{pp}/{q}")));
    b.fact(Fact::count("Petals", petals as i64));
    let area = a * a * range / 4.0;
    if q == 1.0 {
        b.fact(Fact::area("Area", area).exact(if odd { "πa²/4" } else { "πa²/2" }));
    } else {
        b.fact(Fact::area("½∫r² dθ over one trace (overlaps counted twice)", area).exact("a²·(θ range)/4"));
    }
    b.fact(Fact::len("Length (by quadrature)", len));
    b.fact(Fact::text("Closes after", if odd { "θ = πq" } else { "θ = 2πq" }));
    b
}

fn lissajous(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let (fa, fb) = (p.i("a").max(1), p.i("b").max(1));
    let g = gcd(fa as u64, fb as u64) as i64;
    let (ra, rb) = ((fa / g) as f64, (fb / g) as f64);
    let d = p.f("d").to_radians();
    let (w, h) = (p.f("w"), p.f("h"));
    let f = |t: f64| DVec2::new(w * (ra * t + d).sin(), h * (rb * t).sin());
    draw(&mut b, f, 0.0, TAU, 512, true);
    b.lines.push(faint(lift(&[DVec2::new(-w, -h), DVec2::new(w, -h), DVec2::new(w, h), DVec2::new(-w, h)]), true));
    let len = arclen(|t| DVec2::new(w * ra * (ra * t + d).cos(), h * rb * (rb * t).cos()), 0.0, TAU);
    // At these phases the curve runs back and forth over one arc.
    let degenerate = (0..(2 * rb as i64)).any(|m| {
        let c = PI * (2 * m + 1) as f64 / rb;
        let x = (ra * c + 2.0 * d - PI) / TAU;
        (x - x.round()).abs() < 1e-9
    });
    b.fact(Fact::text("Frequency ratio", &format!("{ra} : {rb}")));
    b.fact(Fact::len("Length of one period (by quadrature)", if degenerate { 0.5 * len } else { len }));
    if degenerate {
        b.fact(Fact::text("Self-crossings", "none: at this phase the curve runs back and forth along one arc"));
    } else {
        b.fact(Fact::count("Self-crossings", (2.0 * ra * rb - ra - rb) as i64).exact("2ab − a − b"));
    }
    if g > 1 {
        b.note("The frequencies share a factor, so the curve repeats; the ratio is shown in lowest terms.");
    }
    b
}

fn tractrix(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let (a, tt) = (p.f("a"), p.f("t"));
    let f = |t: f64| DVec2::new(a * (t - t.tanh()), a / t.cosh());
    draw(&mut b, f, -tt, tt, 128, false);
    let xe = a * (tt - tt.tanh());
    hline(&mut b, 0.0, -xe, xe);
    // Tangents reach the asymptote after length a.
    for t in [0.6, 1.4, -1.0] {
        let q = f(t);
        let foot = DVec2::new(a * t, 0.0);
        if t == 1.4 {
            b.lines.push(accent(lift(&[q, foot]), false));
        } else {
            faint_seg(&mut b, q, foot);
        }
    }
    let gd = |t: f64| 2.0 * (0.5 * t).tanh().atan();
    b.fact(Fact::len("Tangent length to the asymptote", a).exact("a, at every point"));
    b.fact(Fact::area("Area between the whole curve and the asymptote", 0.5 * PI * a * a).exact("πa²/2"));
    b.fact(Fact::area("Area under the drawn part", a * a * (gd(tt) - tt.tanh() / tt.cosh())).exact("a²(gd T − sech T·tanh T)"));
    b.fact(Fact::len("Length of the drawn part", 2.0 * a * tt.cosh().ln()).exact("2a·ln cosh T"));
    b.fact(Fact::text("Cusp", &format!("(0, {})", super::flat::g(a))));
    b
}

fn cissoid(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let (a, e) = (p.f("a"), p.f("ext"));
    let y = |t: f64| 2.0 * a * t.powi(3) / (1.0 + t * t);
    // Parameter where |y| reaches the window (y increases with t).
    let (mut lo, mut hi) = (0.0, 1.0);
    while y(hi) < e {
        hi *= 2.0;
    }
    for _ in 0..100 {
        let m = 0.5 * (lo + hi);
        if y(m) < e {
            lo = m;
        } else {
            hi = m;
        }
    }
    let tt = 0.5 * (lo + hi);
    let f = |t: f64| DVec2::new(2.0 * a * t * t / (1.0 + t * t), y(t));
    let df = |t: f64| {
        let d = 1.0 + t * t;
        DVec2::new(4.0 * a * t / (d * d), 2.0 * a * t * t * (3.0 + t * t) / (d * d))
    };
    draw(&mut b, f, -tt, tt, 128, false);
    faint_circle(&mut b, DVec2::new(a, 0.0), a);
    vline(&mut b, 2.0 * a, -e, e);
    let drawn = quad(|t| (2.0 * a - f(t).x) * df(t).y, -tt, tt);
    b.fact(Fact::text("Asymptote", &format!("x = {}", super::flat::g(2.0 * a))).exact("x = 2a"));
    b.fact(Fact::area("Area between the curve and the asymptote", 3.0 * PI * a * a).exact("3πa²"));
    b.fact(Fact::area("Part of it inside the window (by quadrature)", drawn));
    b.fact(Fact::len("Length drawn (by quadrature)", arclen(df, -tt, tt)));
    b.fact(Fact::text("Equation", "y²(2a − x) = x³, cusp at the origin"));
    b
}

fn conchoid(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let (a, bb, e) = (p.f("a"), p.f("b"), p.f("ext"));
    // Branches P = (a ± b·cos θ, a·tan θ ± b·sin θ).
    let tmax = (e / a).atan().min(1.55);
    for s in [1.0, -1.0] {
        draw(&mut b, |t| DVec2::new(a + s * bb * t.cos(), a * t.tan() + s * bb * t.sin()), -tmax, tmax, 256, false);
    }
    vline(&mut b, a, -e, e);
    mark(&mut b, DVec2::ZERO, 0.03);
    let t = 0.5;
    let q = DVec2::new(a, a * f64::tan(t));
    b.lines.push(accent(lift(&[q - polar(bb, t), q + polar(bb, t)]), false));
    faint_seg(&mut b, DVec2::ZERO, q - polar(bb, t));
    b.fact(Fact::text("Asymptote", &format!("x = {}", super::flat::g(a))).exact("x = a"));
    b.fact(Fact::text("Polar equation", "r = a·sec θ ± b"));
    if bb > a {
        let t0 = (a / bb).acos();
        let s = (bb * bb - a * a).sqrt();
        b.fact(Fact::area("Loop area", a * s - 2.0 * a * bb * ((bb + s) / a).ln() + bb * bb * t0).exact("a√(b² − a²) − 2ab·ln((b + √(b² − a²))/a) + b²·arccos(a/b)"));
        b.fact(Fact::len("Loop length (by quadrature)", arclen(|t| DVec2::new(bb * t.sin(), a / t.cos().powi(2) - bb * t.cos()), -t0, t0)));
    } else {
        b.fact(Fact::text("Loop", if bb == a { "none: a cusp at the pole" } else { "none (b < a)" }));
    }
    b.note("The amber rod has length b on each side of the line x = a, along a ray from the pole.");
    b
}

fn witch(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let (a, x) = (p.f("a"), p.f("ext"));
    let y = |t: f64| 8.0 * a.powi(3) / (t * t + 4.0 * a * a);
    draw(&mut b, |t| DVec2::new(t, y(t)), -x, x, 128, false);
    faint_circle(&mut b, DVec2::new(0.0, a), a);
    hline(&mut b, 0.0, -x, x);
    hline(&mut b, 2.0 * a, -x, x);
    let xi = 2.0 * a / 3f64.sqrt();
    for s in [-1.0, 1.0] {
        mark(&mut b, DVec2::new(s * xi, 1.5 * a), 0.025);
    }
    let len = arclen(|t| DVec2::new(1.0, -16.0 * a.powi(3) * t / (t * t + 4.0 * a * a).powi(2)), -x, x);
    b.fact(Fact::area("Area between the curve and the asymptote", 4.0 * PI * a * a).exact("4πa², four times the circle"));
    b.fact(Fact::area("Area under the drawn part", 8.0 * a * a * (x / (2.0 * a)).atan()).exact("8a²·arctan(X/2a)"));
    b.fact(Fact::len("Height", 2.0 * a).exact("2a"));
    b.fact(Fact::text("Inflection points", &format!("(±{}, {})", super::flat::g(xi), super::flat::g(1.5 * a))).exact("(±2a/√3, 3a/2)"));
    b.fact(Fact::len("Length drawn (by quadrature)", len));
    b
}

fn folium_r(a: f64, t: f64) -> f64 {
    let (s, c) = t.sin_cos();
    3.0 * a * s * c / (s.powi(3) + c.powi(3))
}

fn folium(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let (a, e) = (p.f("a"), p.f("ext"));
    let f = |t: f64| polar(folium_r(a, t), t);
    let inside = |t: f64| {
        let q = f(t);
        q.x.abs().max(q.y.abs()) <= e
    };
    // Window ends of the branches, found by bisection toward the asymptote's direction.
    let edge = |good: f64, bad: f64| {
        let (mut g, mut x) = (good, bad);
        for _ in 0..80 {
            let m = 0.5 * (g + x);
            if inside(m) {
                g = m;
            } else {
                x = m;
            }
        }
        g
    };
    let t0 = edge(0.0, -0.25 * PI + 1e-12);
    let t1 = edge(FRAC_PI_2, 0.75 * PI - 1e-12);
    draw(&mut b, f, t0, t1, 512, false);
    let mut lp = adapt(&f, 0.0, FRAC_PI_2, 256, 1e-4);
    lp.pop();
    fill(&mut b, &lp);
    faint_seg(&mut b, DVec2::new(-e, e - a), DVec2::new(e - a, -e));
    // Loop length from the rational parametrisation x = 3at/(1 + t³), y = 3at²/(1 + t³), t = tan u.
    let dl = |u: f64| {
        let t = u.tan();
        let d = 1.0 + t.powi(3);
        let dx = 3.0 * a * (1.0 - 2.0 * t.powi(3)) / (d * d);
        let dy = 3.0 * a * t * (2.0 - t.powi(3)) / (d * d);
        DVec2::new(dx, dy) / u.cos().powi(2)
    };
    b.fact(Fact::area("Loop area", 1.5 * a * a).exact("3a²/2"));
    b.fact(Fact::area("Between the branches and the asymptote", 1.5 * a * a).exact("3a²/2"));
    b.fact(Fact::text("Asymptote", "x + y + a = 0"));
    b.fact(Fact::text("Tip of the loop", &format!("({0}, {0})", super::flat::g(1.5 * a))).exact("(3a/2, 3a/2)"));
    b.fact(Fact::len("Loop length (by quadrature)", arclen(dl, 0.0, FRAC_PI_2 - 1e-12)));
    b
}

fn butterfly(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let s = p.f("s");
    let r = |t: f64| t.sin().exp() - 2.0 * (4.0 * t).cos() + ((2.0 * t - PI) / 24.0).sin().powi(5);
    let dr = |t: f64| t.cos() * t.sin().exp() + 8.0 * (4.0 * t).sin() + 5.0 / 12.0 * ((2.0 * t - PI) / 24.0).sin().powi(4) * ((2.0 * t - PI) / 24.0).cos();
    let f = |t: f64| polar(s * r(t), t + FRAC_PI_2);
    draw(&mut b, f, 0.0, 12.0 * TAU, 4096, true);
    let len = s * quad(|t| (r(t).powi(2) + dr(t).powi(2)).sqrt(), 0.0, 12.0 * TAU);
    let swept = 0.5 * s * s * quad(|t| r(t).powi(2), 0.0, 12.0 * TAU);
    b.fact(Fact::len("Length (by quadrature)", len));
    b.fact(Fact::area("½∫r² dθ over 0 … 24π (by quadrature, overlaps counted)", swept));
    b.fact(Fact::text("Closes after", "θ = 24π (twelve turns)"));
    b
}

fn involute(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let (a, turns) = (p.f("a"), p.f("turns"));
    let tt = TAU * turns;
    let f = |t: f64| DVec2::new(a * (t.cos() + t * t.sin()), a * (t.sin() - t * t.cos()));
    draw(&mut b, f, 0.0, tt, 256, false);
    faint_circle(&mut b, DVec2::ZERO, a);
    b.lines.push(accent(lift(&[polar(a, tt), f(tt)]), false));
    b.fact(Fact::len("Length", 0.5 * a * tt * tt).exact("aT²/2"));
    b.fact(Fact::area("Area swept by the string", a * a * tt.powi(3) / 6.0).exact("a²T³/6"));
    b.fact(Fact::len("String unwound", a * tt).exact("aT"));
    b.fact(Fact::len("Gap between turns", TAU * a).exact("2πa"));
    b.fact(Fact::text("Radius of curvature", "a·t, the length of string unwound"));
    b
}

// ------------------------------------------------------------------ spirals

fn spiral_specs() -> Vec<Spec> {
    vec![
        spec(
            "archimedean-spiral",
            "Archimedean spiral",
            SPIRALS,
            &[],
            &["arithmetic spiral", "spiral of Archimedes"],
            "r = bθ: each turn lies the same distance 2πb outside the last. Its length has a closed form.",
            vec![Param::num("b", "Growth b", 0.01, 0.5, 0.001, 0.07), Param::num("turns", "Turns", 0.5, 10.0, 0.01, 3.5)],
            archimedean,
        ),
        spec(
            "logarithmic-spiral",
            "Logarithmic spiral",
            SPIRALS,
            &[],
            &["equiangular spiral", "spira mirabilis"],
            "r = a·e^(kθ): it crosses every ray at the same angle and has finite length from its pole, r√(1 + k²)/k.",
            vec![Param::num("a", "Outer radius", 0.3, 2.0, 0.01, 1.6), Param::num("k", "Growth k", 0.02, 1.0, 0.001, 0.15), Param::num("turns", "Turns drawn", 0.5, 12.0, 0.01, 4.0)],
            logarithmic,
        ),
        spec(
            "golden-spiral",
            "Golden spiral",
            SPIRALS,
            &[],
            &[],
            "The logarithmic spiral that grows by the golden ratio φ every quarter turn, k = 2·ln φ/π. Its curvature changes smoothly, unlike the Fibonacci spiral.",
            vec![Param::num("a", "Outer radius", 0.3, 2.0, 0.01, 1.6), Param::num("turns", "Turns drawn", 0.5, 8.0, 0.01, 3.0)],
            golden,
        ),
        spec(
            "fibonacci-spiral",
            "Fibonacci spiral",
            SPIRALS,
            &[],
            &[],
            "Quarter circles drawn in squares whose sides are Fibonacci numbers. It is not the golden spiral: its curvature jumps at every square, though the two stay close.",
            vec![Param::int("n", "Squares", 2, 20, 10)],
            fibonacci,
        ),
        spec(
            "fermats-spiral",
            "Fermat's spiral",
            SPIRALS,
            &[],
            &["Fermat spiral", "parabolic spiral"],
            "r = ±a√θ, two arms. The area between neighbouring turns of one arm is always 2π²a²; sunflower seeds sit on it at the golden angle.",
            vec![Param::num("a", "a", 0.1, 1.0, 0.01, 0.45), Param::num("turns", "Turns", 0.5, 8.0, 0.01, 3.0)],
            fermat,
        ),
        spec(
            "hyperbolic-spiral",
            "Hyperbolic spiral",
            SPIRALS,
            &[],
            &["reciprocal spiral"],
            "r = a/θ: it winds into the pole without reaching it and runs out toward the asymptote y = a. Both ways it is infinitely long.",
            vec![Param::num("a", "a", 0.1, 2.0, 0.01, 1.0), Param::num("turns", "Turns", 0.5, 8.0, 0.01, 3.0), Param::num("ext", "Extent shown", 1.0, 8.0, 0.01, 3.0)],
            hyperbolic,
        ),
        spec(
            "euler-spiral",
            "Euler spiral",
            SPIRALS,
            &[],
            &["clothoid", "Cornu spiral", "spiro"],
            "The curve whose curvature grows in proportion to arc length, κ = s/a². Its points are Fresnel integrals; it winds into the limit points (±a√π/2, ±a√π/2).",
            vec![Param::num("a", "Scale a", 0.3, 3.0, 0.01, 1.6), Param::num("l", "Arm length ÷ a", 0.5, 8.0, 0.01, 4.0)],
            euler,
        ),
        Spec {
            id: "helix",
            name: "Helix",
            family: SPIRALS,
            also: &[],
            aka: &["circular helix"],
            about: "A curve on a cylinder rising at a constant rate. Curvature r/(r² + c²) and torsion c/(r² + c²) are the same at every point.",
            kind: Kind::Space,
            params: vec![Param::num("r", "Radius", 0.1, 2.0, 0.01, 1.0), Param::num("pitch", "Rise per turn", 0.05, 3.0, 0.01, 0.8), Param::num("turns", "Turns", 0.5, 10.0, 0.01, 3.0)],
            build: helix,
        },
    ]
}

fn archimedean(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let (bb, turns) = (p.f("b"), p.f("turns"));
    let th = TAU * turns;
    draw(&mut b, |t| polar(bb * t, t), 0.0, th, 256, false);
    let n = turns.floor() as i64;
    if n >= 2 {
        b.lines.push(accent(lift(&[DVec2::new(bb * TAU * (n - 1) as f64, 0.0), DVec2::new(bb * TAU * n as f64, 0.0)]), false));
    }
    hline(&mut b, 0.0, 0.0, bb * th);
    let len = 0.5 * bb * (th * (1.0 + th * th).sqrt() + th.asinh());
    b.fact(Fact::len("Gap between turns", TAU * bb).exact("2πb"));
    b.fact(Fact::len("Length", len).exact("(b/2)[θ√(1 + θ²) + asinh θ]"));
    b.fact(Fact::area("Area swept by the radius", bb * bb * th.powi(3) / 6.0).exact("b²θ³/6"));
    b.fact(Fact::len("Outer radius", bb * th).exact("bθ"));
    b
}

fn log_spiral(b: &mut Built, a: f64, k: f64, turns: f64) {
    let th = TAU * turns;
    draw(b, |t| polar(a * (k * t).exp(), t), -th, 0.0, 512, false);
    // The constant angle between the radius and the tangent.
    let t = -PI;
    let q = polar(a * (k * t).exp(), t);
    let tang = (polar(k, t) + polar(1.0, t + FRAC_PI_2)).normalize();
    faint_seg(b, DVec2::ZERO, q * 1.25);
    faint_seg(b, q - tang * 0.3, q + tang * 0.3);
    angle_arc(b, q, q, tang, 0.12);
    let len_pole = a * (1.0 + k * k).sqrt() / k;
    b.fact(Fact::num("Growth k", k));
    b.fact(Fact::deg("Angle between radius and tangent", (1.0 / k).atan()).exact("arctan(1/k), the same everywhere"));
    b.fact(Fact::num("Growth per turn", (TAU * k).exp()).exact("e^(2πk)"));
    b.fact(Fact::len("Length from the pole to the outer end", len_pole).exact("r√(1 + k²)/k"));
    b.fact(Fact::len("Length drawn", len_pole * (1.0 - (-k * th).exp())).exact("(r√(1 + k²)/k)(1 − e^(−kθ))"));
    b.fact(Fact::area("Area swept by the radius from the pole", a * a / (4.0 * k)).exact("r²/(4k)"));
}

fn logarithmic(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    log_spiral(&mut b, p.f("a"), p.f("k"), p.f("turns"));
    b
}

/// φ = (1 + √5)/2.
const PHI: f64 = 1.618_033_988_749_895;

fn golden(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let k = 2.0 * PHI.ln() / PI;
    log_spiral(&mut b, p.f("a"), k, p.f("turns"));
    b.fact(Fact::num("Growth per quarter turn", PHI).exact("φ = (1 + √5)/2"));
    b.fact(Fact::num("k", k).exact("2·ln φ/π"));
    b.note("The Fibonacci spiral of quarter circles is a close stand-in, but a different curve: its curvature jumps at each square.");
    b
}

/// Fibonacci squares, each with its quarter arc: (corner, side, arc centre, start angle).
pub(super) fn fibonacci_squares(n: usize) -> Vec<(DVec2, f64, DVec2, f64)> {
    let mut fib = vec![1.0f64, 1.0];
    while fib.len() < n {
        let k = fib.len();
        fib.push(fib[k - 1] + fib[k - 2]);
    }
    let mut out = vec![(DVec2::ZERO, 1.0, DVec2::new(1.0, 1.0), PI)];
    let (mut lo, mut hi) = (DVec2::ZERO, DVec2::new(1.0, 1.0));
    for (i, &s) in fib.iter().enumerate().take(n).skip(1) {
        // Squares go right, up, left, down; each arc continues the last.
        let (corner, centre, a0) = match (i - 1) % 4 {
            0 => (DVec2::new(hi.x, lo.y), DVec2::new(hi.x, hi.y), -FRAC_PI_2),
            1 => (DVec2::new(lo.x, hi.y), DVec2::new(lo.x, hi.y), 0.0),
            2 => (DVec2::new(lo.x - s, lo.y), DVec2::new(lo.x, lo.y), FRAC_PI_2),
            _ => (DVec2::new(lo.x, lo.y - s), DVec2::new(hi.x, lo.y), PI),
        };
        lo = lo.min(corner);
        hi = hi.max(corner + DVec2::splat(s));
        out.push((corner, s, centre, a0));
    }
    out
}

fn fibonacci(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let n = p.u("n").max(2);
    let sq = fibonacci_squares(n);
    let (mut lo, mut hi) = (sq[0].0, sq[0].0);
    for (c, s, _, _) in &sq {
        lo = lo.min(*c);
        hi = hi.max(*c + DVec2::splat(*s));
    }
    let scale = 3.6 / (hi - lo).max_element();
    let o = -0.5 * (lo + hi);
    let tr = |q: DVec2| (q + o) * scale;
    let mut path = Vec::new();
    for (c, s, cen, a0) in &sq {
        let ring = [*c, *c + DVec2::new(*s, 0.0), *c + DVec2::splat(*s), *c + DVec2::new(0.0, *s)].map(tr);
        b.lines.push(faint(lift(&ring), true));
        let m = 256;
        path.extend((0..m).map(|j| tr(*cen + polar(*s, a0 + FRAC_PI_2 * j as f64 / m as f64))));
    }
    let (_, _, cenl, al) = sq[n - 1];
    path.push(tr(cenl + polar(sq[n - 1].1, al + FRAC_PI_2)));
    b.lines.push(ink(lift(&path), false));
    let fib: Vec<f64> = sq.iter().map(|q| q.1).collect();
    let total: f64 = fib.iter().sum();
    b.fact(Fact::count("Squares", n as i64));
    b.fact(Fact::len("Length (in units of the first square)", FRAC_PI_2 * total).exact("(π/2)(F₁ + … + Fₙ) = (π/2)(Fₙ₊₂ − 1)"));
    b.fact(Fact::area("Area of all squares (same units)", fib[n - 1] * if n >= 2 { fib[n - 1] + fib[n - 2] } else { 1.0 }).exact("Fₙ·Fₙ₊₁"));
    if n >= 3 {
        b.fact(Fact::num("Ratio of the last two radii", fib[n - 1] / fib[n - 2]).exact("Fₙ/Fₙ₋₁ → φ"));
    }
    b.note("Each quarter circle meets the next with the same tangent but a different radius, so the curvature jumps by the ratio of neighbouring Fibonacci numbers; the golden spiral's never does.");
    b
}

fn fermat(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let (a, turns) = (p.f("a"), p.f("turns"));
    let th = TAU * turns;
    // In u = √θ both arms are smooth through the pole.
    draw(&mut b, |u| polar(a * u, u * u), -th.sqrt(), th.sqrt(), 512, false);
    let len = a * quad(|u| (4.0 * u.powi(4) + 1.0).sqrt(), 0.0, th.sqrt());
    b.fact(Fact::area("Area between neighbouring turns of one arm", 2.0 * PI * PI * a * a).exact("2π²a², the same for every turn"));
    b.fact(Fact::len("Length of each arm (by quadrature)", len).exact("a∫₀^√θ √(4u⁴ + 1) du"));
    b.fact(Fact::area("Area swept by one arm's radius", a * a * th * th / 4.0).exact("a²θ²/4"));
    b.fact(Fact::len("Outer radius", a * th.sqrt()).exact("a√θ"));
    b
}

fn hyperbolic(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let (a, turns, e) = (p.f("a"), p.f("turns"), p.f("ext"));
    let t0 = (a / e).min(1.0);
    let t1 = t0 + TAU * turns;
    draw(&mut b, |t| polar(a / t, t), t0, t1, 512, false);
    hline(&mut b, a, -e, e);
    let anti = |t: f64| a * (-(1.0 + t * t).sqrt() / t + t.asinh());
    b.fact(Fact::text("Asymptote", &format!("y = {}", super::flat::g(a))).exact("y = a"));
    b.fact(Fact::len("Length drawn", anti(t1) - anti(t0)).exact("a[−√(1 + θ²)/θ + asinh θ] between the ends"));
    b.fact(Fact::text("Total length", "infinite both ways: toward the asymptote and into the pole"));
    b.fact(Fact::area("Area swept by the radius on the drawn part", 0.5 * a * a * (1.0 / t0 - 1.0 / t1)).exact("(a²/2)(1/θ₀ − 1/θ₁)"));
    b
}

fn euler(p: &P) -> Built {
    let mut b = Built::new(Kind::Flat);
    let (a, l) = (p.f("a"), p.f("l") * p.f("a"));
    // Fresnel integrals accumulated over short steps: each step is integrated to rounding.
    let n = 2000;
    let mut arm = vec![DVec2::ZERO];
    let mut q = DVec2::ZERO;
    for i in 0..n {
        let (s0, s1) = (l * i as f64 / n as f64, l * (i + 1) as f64 / n as f64);
        q += DVec2::new(quad(|s| (s * s / (2.0 * a * a)).cos(), s0, s1), quad(|s| (s * s / (2.0 * a * a)).sin(), s0, s1));
        arm.push(q);
    }
    let mut path: Vec<DVec2> = arm.iter().rev().map(|q| -*q).collect();
    path.extend(arm.iter().skip(1));
    b.lines.push(ink(lift(&path), false));
    let lim = a * PI.sqrt() / 2.0;
    for s in [-1.0, 1.0] {
        mark(&mut b, DVec2::splat(s * lim), 0.025);
    }
    b.fact(Fact::text("Curvature", "κ = s/a², proportional to arc length"));
    b.fact(Fact::len("Length drawn", 2.0 * l).exact("2L (arc length is the parameter)"));
    b.fact(Fact::text("Limit points", &format!("(±{0}, ±{0})", super::flat::g(lim))).exact("(±a√π/2, ±a√π/2)"));
    b.fact(Fact::text("End of the arm (by quadrature)", &format!("({}, {})", super::flat::g(q.x), super::flat::g(q.y))).exact("a·(C(L/a), S(L/a)), C, S Fresnel integrals with ∫cos(u²/2)"));
    b.fact(Fact::num("Curvature at the end", l / (a * a)).exact("L/a²"));
    b.note("Railways and roads use this curve to ease from straight track into a bend: the steering turns at a steady rate.");
    b
}

fn helix(p: &P) -> Built {
    let mut b = Built::new(Kind::Space);
    let (r, pitch, turns) = (p.f("r"), p.f("pitch"), p.f("turns"));
    let c = pitch / TAU;
    let tt = TAU * turns;
    let z0 = -0.5 * c * tt;
    let n = (turns * 256.0).ceil() as usize;
    let pts: Vec<DVec3> = (0..=n).map(|i| {
        let t = tt * i as f64 / n as f64;
        DVec3::new(r * t.cos(), r * t.sin(), c * t + z0)
    }).collect();
    super::kit::tube(&mut b.mesh, &pts, false, 0.025 * r.max(0.4), 10);
    b.lines.push(ink(pts, false));
    b.lines.push(faint(vec![DVec3::new(0.0, 0.0, z0), DVec3::new(0.0, 0.0, -z0)], false));
    for z in [z0, -z0] {
        b.lines.push(faint((0..256).map(|i| (polar(r, TAU * i as f64 / 256.0)).extend(z)).collect(), true));
    }
    let k = r * r + c * c;
    b.fact(Fact::num("Curvature", r / k).exact("r/(r² + c²), c = pitch/2π"));
    b.fact(Fact::num("Torsion", c / k).exact("c/(r² + c²)"));
    b.fact(Fact::len("Length per turn", TAU * k.sqrt()).exact("2π√(r² + c²)"));
    b.fact(Fact::len("Total length", tt * k.sqrt()).exact("2πN√(r² + c²)"));
    b.fact(Fact::len("Rise per turn (pitch)", pitch).exact("2πc"));
    b.fact(Fact::deg("Climb angle", c.atan2(r)).exact("arctan(c/r)"));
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

    fn close(a: f64, b: f64, tol: f64) {
        assert!((a - b).abs() <= tol * b.abs().max(1.0), "{a} vs {b}");
    }

    #[test]
    fn classic_lengths_and_areas() {
        let r = 0.7;
        // Cycloid arch: length 8r and area 3πr².
        let arch = arclen(|t| DVec2::new(r * (1.0 - t.cos()), r * t.sin()), 0.0, TAU);
        close(arch, 8.0 * r, 1e-12);
        let under = quad(|t| r * (1.0 - t.cos()) * r * (1.0 - t.cos()), 0.0, TAU);
        close(under, 3.0 * PI * r * r, 1e-12);
        // Cardioid r = 2a(1 + cos θ): length 16a, area 6πa².
        let a = 0.6;
        let f = |t: f64| (polar(2.0 * a * (1.0 + t.cos()), t), polar(-2.0 * a * t.sin(), t) + polar(2.0 * a * (1.0 + t.cos()), t + FRAC_PI_2));
        close(arclen(|t| f(t).1, 0.0, TAU), 16.0 * a, 1e-12);
        close(green(f, 0.0, TAU), 6.0 * PI * a * a, 1e-12);
        // Astroid: 6a and 3πa²/8.
        let g = |t: f64| (DVec2::new(a * t.cos().powi(3), a * t.sin().powi(3)), DVec2::new(-3.0 * a * t.cos().powi(2) * t.sin(), 3.0 * a * t.sin().powi(2) * t.cos()));
        close(arclen(|t| g(t).1, 0.0, TAU), 6.0 * a, 1e-12);
        close(green(g, 0.0, TAU), 3.0 * PI * a * a / 8.0, 1e-12);
    }

    #[test]
    fn roulettes_match_their_closed_forms() {
        for (p, q) in [(1, 1), (2, 1), (5, 2), (7, 3)] {
            let (pp, qq) = reduce(p, q);
            let r = 0.3;
            let rr = r * pp / qq;
            let f = two_circles(rr + r, -r, (rr + r) / r);
            close(arclen(|t| f(t).1, 0.0, TAU * qq), 8.0 * qq * (rr + r), 1e-10);
            close(green(&f, 0.0, TAU * qq), PI * qq * (rr + r) * (rr + 2.0 * r), 1e-11);
            let d = 0.37;
            let f = two_circles(rr + r, -d, (rr + r) / r);
            close(green(&f, 0.0, TAU * qq), PI * qq * ((rr + r).powi(2) + d * d * (rr + r) / r), 1e-11);
        }
        for (p, q) in [(3, 1), (4, 1), (5, 2), (7, 3)] {
            let (pp, qq) = reduce(p, q);
            let rr = 1.3;
            let r = rr * qq / pp;
            let f = two_circles(rr - r, r, -(rr - r) / r);
            close(arclen(|t| f(t).1, 0.0, TAU * qq), 8.0 * qq * (rr - r), 1e-10);
            close(green(&f, 0.0, TAU * qq), PI * qq * (rr - r) * (rr - 2.0 * r), 1e-11);
        }
    }

    #[test]
    fn lemniscate_and_cassini() {
        let c = 0.9;
        close(arclen(|t| lemniscate_pt(c, t).1, 0.0, TAU), 2.0 * VARPI * c * 2f64.sqrt(), 1e-10);
        close(green(|t| lemniscate_pt(c, t), -FRAC_PI_2, FRAC_PI_2), c * c, 1e-12);
        close(VARPI, super::super::flat::gamma(0.25).powi(2) / (2.0 * (TAU).sqrt()), 1e-14);
        // Points of a Cassini oval have focal distances multiplying to b².
        for (a, b) in [(1.0, 1.3), (1.0, 0.8)] {
            for i in 0..50 {
                let z = cassini_pt(a, b, 0.25 * i as f64, 1.0).0;
                let prod = (z - DVec2::new(a, 0.0)).length() * (z + DVec2::new(a, 0.0)).length();
                close(prod, b * b, 1e-12);
            }
        }
        // As b → a the area tends to the lemniscate's 2a².
        let a: f64 = 1.0;
        let b: f64 = 1.0 + 1e-7;
        let area = green(|t| cassini_pt(a, b, t, 1.0), 0.0, 2.0 * TAU);
        close(area, 2.0 * a * a, 1e-5);
    }

    #[test]
    fn unbounded_curves_have_the_right_finite_areas() {
        let a: f64 = 0.7;
        // Witch of Agnesi: 4πa² to the asymptote.
        close(quad(|u| { let x = u.tan(); 8.0 * a.powi(3) / (x * x + 4.0 * a * a) / u.cos().powi(2) }, -FRAC_PI_2 + 1e-12, FRAC_PI_2 - 1e-12), 4.0 * PI * a * a, 1e-9);
        // Cissoid: 3πa² between the curve and x = 2a.
        let cis = |t: f64| { let d = 1.0 + t * t; (2.0 * a / d) * 2.0 * a * t * t * (3.0 + t * t) / (d * d) };
        close(quad(|u| cis(u.tan()) / u.cos().powi(2), -FRAC_PI_2 + 1e-9, FRAC_PI_2 - 1e-9), 3.0 * PI * a * a, 1e-8);
        // Tractrix: πa²/2 between the curve and its asymptote.
        close(quad(|t| { let s = 1.0 / t.cosh(); a * s * a * t.tanh().powi(2) }, -40.0, 40.0), 0.5 * PI * a * a, 1e-12);
        // Folium loop: 3a²/2.
        close(0.5 * quad(|t| folium_r(a, t).powi(2), 0.0, FRAC_PI_2), 1.5 * a * a, 1e-12);
        // Conchoid loop against its closed form.
        let (ca, cb): (f64, f64) = (0.6, 1.2);
        let t0 = (ca / cb).acos();
        let s = (cb * cb - ca * ca).sqrt();
        let exact = ca * s - 2.0 * ca * cb * ((cb + s) / ca).ln() + cb * cb * t0;
        close(0.5 * quad(|t| (ca / t.cos() - cb).powi(2), -t0, t0), exact, 1e-12);
    }

    #[test]
    fn lissajous_crossings_match_2ab_minus_a_minus_b() {
        // Count crossings of a fine polyline of the 3 : 2 curve.
        let f = |t: f64| DVec2::new((3.0 * t + 1.0).sin(), (2.0 * t).sin());
        let n = 6000;
        let pts: Vec<DVec2> = (0..n).map(|i| f(TAU * i as f64 / n as f64)).collect();
        let mut crossings = 0;
        for i in 0..n {
            for j in i + 2..n {
                if i == 0 && j == n - 1 {
                    continue;
                }
                let (p1, p2, q1, q2) = (pts[i], pts[(i + 1) % n], pts[j], pts[(j + 1) % n]);
                let d = (p2 - p1).perp_dot(q2 - q1);
                if d.abs() < 1e-15 {
                    continue;
                }
                let s = (q1 - p1).perp_dot(q2 - q1) / d;
                let u = (q1 - p1).perp_dot(p2 - p1) / d;
                if (0.0..1.0).contains(&s) && (0.0..1.0).contains(&u) {
                    crossings += 1;
                }
            }
        }
        assert_eq!(crossings, 2 * 3 * 2 - 3 - 2);
    }

    #[test]
    fn spirals_and_helix() {
        let b = built("archimedean-spiral", json!({}));
        let (bb, th) = (0.07, TAU * 3.5);
        close(fact(&b, "Length"), arclen(|t| DVec2::new(bb, bb * t), 0.0, th), 1e-12);
        let k = 0.15;
        let a = 1.6;
        let b = built("logarithmic-spiral", json!({}));
        close(fact(&b, "Length drawn"), arclen(|t| DVec2::new(a * k * (k * t).exp(), a * (k * t).exp()), -TAU * 4.0, 0.0), 1e-12);
        let b = built("hyperbolic-spiral", json!({}));
        let t0: f64 = 1.0 / 3.0;
        close(fact(&b, "Length drawn"), arclen(|t| DVec2::new(-1.0 / (t * t), 1.0 / t), t0, t0 + TAU * 3.0), 1e-12);
        // Fibonacci arcs join end to end.
        let sq = fibonacci_squares(12);
        for w in sq.windows(2) {
            let end = w[0].2 + polar(w[0].1, w[0].3 + FRAC_PI_2);
            let start = w[1].2 + polar(w[1].1, w[1].3);
            assert!((end - start).length() < 1e-9, "{end} {start}");
        }
        // Euler spiral end point against the Fresnel integrals' limit.
        let b = built("euler-spiral", json!({ "l": 8.0 }));
        let (a, l) = (1.6f64, 12.8);
        let end = b.lines[0].pts.last().unwrap();
        close(end.x, quad(|s| (s * s / (2.0 * a * a)).cos(), 0.0, l), 1e-10);
        close(end.y, quad(|s| (s * s / (2.0 * a * a)).sin(), 0.0, l), 1e-10);
        // The limit point: ∫₀^∞ cos(u²/2a²) du = a√π/2, from Γ(1/2)·cos(π/4)·a√2/2.
        close(a * PI.sqrt() / 2.0, super::super::flat::gamma(0.5) * (PI / 4.0).cos() * a * 2f64.sqrt() / 2.0, 1e-15);
        let h = built("helix", json!({}));
        let c: f64 = 0.8 / TAU;
        close(fact(&h, "Length per turn"), super::super::kit::arc_length(|t| DVec3::new(-t.sin(), t.cos(), c), 0.0, TAU), 1e-12);
        close(fact(&h, "Curvature"), 1.0 / (1.0 + c * c), 1e-14);
    }

    #[test]
    fn default_builds_are_quick_and_light() {
        for s in specs() {
            let t = std::time::Instant::now();
            let b = built(s.id, json!({}));
            let ms = t.elapsed().as_secs_f64() * 1e3;
            assert!(ms < 400.0, "{} took {ms:.0} ms", s.id);
            println!("{:<26} {ms:7.2} ms {:7} segments {:7} triangles", s.id, b.segment_count(), b.mesh.tri.len());
            assert!(b.segment_count() < 60_000, "{}: {} segments", s.id, b.segment_count());
        }
    }
}
