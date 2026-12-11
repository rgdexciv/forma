//! Topological shapes: one-sided surfaces, knots, links and wild spheres.
//!
//! Measures come from the exact curves and surfaces, never from the drawn
//! triangles: lengths, areas and volumes by adaptive quadrature, linking
//! numbers by the Gauss integral. Euler characteristics and orientability
//! are counted on the triangles themselves, with seams glued by index (not
//! by position), so sheets that pass through each other are never stitched.

use super::kit::{self, TriMesh};
use super::{Built, Fact, Frame, Kind, Line, Param, Spec, P};
use glam::{DMat3, DQuat, DVec2, DVec3};
use std::collections::HashMap;
use std::f64::consts::{PI, TAU};

const FAM: &str = "Topological shapes";

pub fn specs() -> Vec<Spec> {
    vec![
        Spec {
            id: "mobius-strip",
            name: "Möbius strip",
            family: FAM,
            also: &[],
            aka: &["Möbius band", "Mobius strip", "Mobius band", "Moebius strip"],
            about: "A strip with a half-twist joined end to end: one side and one edge. Thicken it and it becomes a solid band with a true volume.",
            kind: Kind::Space,
            params: vec![Param::int("twists", "Half-twists", 1, 6, 1), Param::num("width", "Width", 0.2, 2.0, 0.05, 1.0), Param::num("thickness", "Thickness", 0.0, 0.3, 0.01, 0.0)],
            build: mobius,
        },
        Spec {
            id: "klein-bottle",
            name: "Klein bottle",
            family: FAM,
            also: &[],
            aka: &["Klein surface"],
            about: "A closed surface with one side and no edge. In three dimensions it can only be drawn passing through itself; the amber curve is where it does.",
            kind: Kind::Space,
            params: vec![Param::choice("form", "Form", &["Bottle", "Figure-8"], 0)],
            build: klein,
        },
        Spec {
            id: "boys-surface",
            name: "Boy's surface",
            family: FAM,
            also: &[],
            aka: &["Boy surface", "Bryant–Kusner surface"],
            about: "The real projective plane immersed in space without pinch points, here in the Bryant–Kusner parametrization. Three sheets meet at one triple point.",
            kind: Kind::Space,
            params: vec![],
            build: boys,
        },
        Spec {
            id: "roman-surface",
            name: "Roman surface",
            family: FAM,
            also: &[],
            aka: &["Steiner surface", "Steiner's Roman surface"],
            about: "Steiner's map of the projective plane into space, (x, y, z) ↦ (yz, xz, xy) on the sphere. It crosses itself along three segments and has six pinch points.",
            kind: Kind::Space,
            params: vec![],
            build: roman,
        },
        Spec {
            id: "cross-cap",
            name: "Cross-cap",
            family: FAM,
            also: &[],
            aka: &["crosscap", "cross cap"],
            about: "A projective plane drawn as a cap that passes through itself along one segment, (x, y, z) ↦ (yz, 2xy, x² − y²) on the sphere. Both ends of the segment are pinch points.",
            kind: Kind::Space,
            params: vec![],
            build: cross_cap,
        },
        Spec {
            id: "double-torus",
            name: "Double torus",
            family: FAM,
            also: &[],
            aka: &["genus-2 surface", "two-holed torus", "genus 2 surface"],
            about: "A closed surface with two holes: the boundary of a thickened figure-eight, given exactly by a polynomial equation.",
            kind: Kind::Space,
            params: vec![Param::num("eps", "Tube size ε", 0.06, 0.22, 0.01, 0.15)],
            build: double_torus,
        },
        Spec {
            id: "trefoil-knot",
            name: "Trefoil knot",
            family: FAM,
            also: &[],
            aka: &["3₁ knot", "overhand knot"],
            about: "The simplest knot: three crossings, and it cannot be undone without cutting. It is the torus knot T(2, 3).",
            kind: Kind::Space,
            params: vec![Param::num("r", "Tube radius", 0.05, 0.3, 0.01, 0.15)],
            build: trefoil,
        },
        Spec {
            id: "figure-eight-knot",
            name: "Figure-eight knot",
            family: FAM,
            also: &[],
            aka: &["4₁ knot", "figure-8 knot", "Listing's knot"],
            about: "The knot with four crossings. It can be turned into its own mirror image.",
            kind: Kind::Space,
            params: vec![Param::num("r", "Tube radius", 0.05, 0.25, 0.01, 0.12)],
            build: figure_eight,
        },
        Spec {
            id: "torus-knot",
            name: "Torus knot",
            family: FAM,
            also: &[],
            aka: &["torus link", "T(p, q)"],
            about: "A curve on a torus that winds p times around its axis and q times through its hole. When p and q share a factor it falls into several linked loops.",
            kind: Kind::Space,
            params: vec![Param::int("p", "Turns around the axis p", 1, 7, 2), Param::int("q", "Turns through the hole q", 1, 9, 3), Param::num("r", "Tube radius", 0.03, 0.2, 0.01, 0.1)],
            build: torus_knot,
        },
        Spec {
            id: "hopf-link",
            name: "Hopf link",
            family: FAM,
            also: &[],
            aka: &["Hopf rings"],
            about: "Two round circles, each passing through the disc of the other. The simplest link: they cannot be pulled apart.",
            kind: Kind::Space,
            params: vec![Param::num("r", "Tube radius", 0.04, 0.3, 0.01, 0.14)],
            build: hopf,
        },
        Spec {
            id: "borromean-rings",
            name: "Borromean rings",
            family: FAM,
            also: &[],
            aka: &["Borromean link"],
            about: "Three loops linked together although no two of them are linked: remove any one and the other two fall apart.",
            kind: Kind::Space,
            params: vec![Param::num("r", "Tube radius", 0.04, 0.24, 0.01, 0.12)],
            build: borromean,
        },
        Spec {
            id: "seifert-surface",
            name: "Seifert surface",
            family: FAM,
            also: &[],
            aka: &["Milnor fibre", "Milnor fiber"],
            about: "An orientable surface whose edge is a knot. These are the exact pages of the Milnor fibration of zᵖ + w^q on the 3-sphere, whose edge is the torus knot T(p, q).",
            kind: Kind::Space,
            params: vec![Param::int("p", "p", 2, 3, 2), Param::int("q", "q", 2, 5, 3), Param::num("theta", "Page angle θ (degrees)", 0.0, 360.0, 1.0, 0.0)],
            build: seifert,
        },
        Spec {
            id: "alexander-horned-sphere",
            name: "Alexander horned sphere",
            family: FAM,
            also: &[],
            aka: &["horned sphere"],
            about: "A sphere whose horns hook into each other like linked clamps, each tip splitting into a smaller pair, forever. It is a sphere, yet a loop outside it cannot always be shrunk.",
            kind: Kind::Space,
            params: vec![Param::num("zoom", "Zoom", 1.0, 1e6, 0.01, 1.0).log(), Param::choice("follow", "Follow", &["Left horn each time", "Right horn each time", "Left, then right, …", "Right, then left, …"], 0)],
            build: horned_sphere,
        },
    ]
}

// ---------------------------------------------------------------- numbers

/// A complex number, for the Bryant–Kusner formula and the 3-sphere.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Cx {
    re: f64,
    im: f64,
}

impl Cx {
    const fn new(re: f64, im: f64) -> Cx {
        Cx { re, im }
    }
    fn polar(r: f64, a: f64) -> Cx {
        Cx::new(r * a.cos(), r * a.sin())
    }
    fn conj(self) -> Cx {
        Cx::new(self.re, -self.im)
    }
    fn norm2(self) -> f64 {
        self.re * self.re + self.im * self.im
    }
    fn scale(self, k: f64) -> Cx {
        Cx::new(self.re * k, self.im * k)
    }
    fn powi(self, n: u32) -> Cx {
        let mut r = Cx::new(1.0, 0.0);
        for _ in 0..n {
            r = r * self;
        }
        r
    }
}

impl std::ops::Add for Cx {
    type Output = Cx;
    fn add(self, o: Cx) -> Cx {
        Cx::new(self.re + o.re, self.im + o.im)
    }
}
impl std::ops::Sub for Cx {
    type Output = Cx;
    fn sub(self, o: Cx) -> Cx {
        Cx::new(self.re - o.re, self.im - o.im)
    }
}
impl std::ops::Mul for Cx {
    type Output = Cx;
    fn mul(self, o: Cx) -> Cx {
        Cx::new(self.re * o.re - self.im * o.im, self.re * o.im + self.im * o.re)
    }
}

// ------------------------------------------------------------- quadrature

const XGK: [f64; 8] = [0.991_455_371_120_812_6, 0.949_107_912_342_758_5, 0.864_864_423_359_769_1, 0.741_531_185_599_394_4, 0.586_087_235_467_691_1, 0.405_845_151_377_397_2, 0.207_784_955_007_898_5, 0.0];
const WGK: [f64; 8] = [0.022_935_322_010_529_22, 0.063_092_092_629_978_55, 0.104_790_010_322_250_18, 0.140_653_259_715_525_92, 0.169_004_726_639_267_9, 0.190_350_578_064_785_4, 0.204_432_940_075_298_9, 0.209_482_141_084_727_83];
const WG: [f64; 4] = [0.129_484_966_168_869_7, 0.279_705_391_489_276_7, 0.381_830_050_505_118_9, 0.417_959_183_673_469_4];

/// ∫ₐᵇ f by adaptive Gauss–Kronrod (7, 15) to an absolute tolerance.
/// kit::integrate always aims at 1e-13 of the answer; the double integrals
/// here ask for a little less so that they stay quick.
fn quad(f: &dyn Fn(f64) -> f64, a: f64, b: f64, tol: f64) -> f64 {
    fn gk(f: &dyn Fn(f64) -> f64, a: f64, b: f64) -> (f64, f64) {
        let c = 0.5 * (a + b);
        let h = 0.5 * (b - a);
        let fc = f(c);
        let mut k = fc * WGK[7];
        let mut g = fc * WG[3];
        for j in 0..7 {
            let x = h * XGK[j];
            let s = f(c - x) + f(c + x);
            k += WGK[j] * s;
            if j % 2 == 1 {
                g += WG[j / 2] * s;
            }
        }
        (k * h, ((k - g) * h).abs())
    }
    fn rec(f: &dyn Fn(f64) -> f64, a: f64, b: f64, whole: f64, err: f64, tol: f64, depth: u32) -> f64 {
        // The relative floor stops rounding noise from forcing endless splits.
        if err <= tol.max(1e-14 * whole.abs()) || depth == 0 {
            return whole;
        }
        let m = 0.5 * (a + b);
        let (l, el) = gk(f, a, m);
        let (r, er) = gk(f, m, b);
        rec(f, a, m, l, el, tol * 0.5, depth - 1) + rec(f, m, b, r, er, tol * 0.5, depth - 1)
    }
    if a == b {
        return 0.0;
    }
    let (whole, err) = gk(f, a, b);
    rec(f, a, b, whole, err, tol, 26)
}

/// ∫∫ f(u, v) dv du over a rectangle, by nested adaptive quadrature.
fn quad2(f: &dyn Fn(f64, f64) -> f64, u: (f64, f64), v: (f64, f64), tol: f64) -> f64 {
    let inner = 0.2 * tol / (u.1 - u.0).abs().max(1e-12);
    quad(&|x| quad(&|y| f(x, y), v.0, v.1, inner), u.0, u.1, tol)
}

/// Derivative by the five-point stencil (error of order h⁴).
fn d5(f: &dyn Fn(f64) -> DVec3, x: f64, h: f64) -> DVec3 {
    (8.0 * (f(x + h) - f(x - h)) - (f(x + 2.0 * h) - f(x - 2.0 * h))) / (12.0 * h)
}

/// |∂f/∂u × ∂f/∂v|: the area element of a parametric surface.
fn area_element(f: &dyn Fn(f64, f64) -> DVec3, u: f64, v: f64, h: f64) -> f64 {
    d5(&|s| f(s, v), u, h).cross(d5(&|s| f(u, s), v, h)).length()
}

/// The nearest whole number, when `x` is within 1e-6 of it.
fn whole(x: f64) -> Option<i64> {
    let r = x.round();
    ((x - r).abs() < 1e-6).then_some(r as i64)
}

// ---------------------------------------------------------------- topology

struct Dsu {
    p: Vec<u32>,
}

impl Dsu {
    fn new(n: usize) -> Dsu {
        Dsu { p: (0..n as u32).collect() }
    }
    fn find(&mut self, mut x: usize) -> usize {
        while self.p[x] as usize != x {
            let g = self.p[self.p[x] as usize];
            self.p[x] = g;
            x = g as usize;
        }
        x
    }
    fn union(&mut self, a: usize, b: usize) {
        let (ra, rb) = (self.find(a), self.find(b));
        if ra != rb {
            self.p[ra.max(rb)] = ra.min(rb) as u32;
        }
    }
}

/// What the way the triangles are joined says about the surface.
#[allow(dead_code)]
#[derive(Clone, Debug)]
struct Topo {
    verts: usize,
    edges: usize,
    faces: usize,
    boundary_edges: usize,
    /// Closed curves made by the boundary edges.
    loops: usize,
    /// Pieces, and V − E + F of each.
    parts: Vec<i64>,
    /// Every edge has one or two triangles.
    manifold: bool,
    /// Some choice of facing makes every pair of neighbours agree.
    orientable: bool,
    /// The facing as given already agrees everywhere.
    oriented: bool,
}

impl Topo {
    fn chi(&self) -> i64 {
        self.verts as i64 - self.edges as i64 + self.faces as i64
    }
}

/// Count vertices, edges and faces, find the boundary curves, and try to
/// face every triangle the same way: a breadth-first walk that hits a
/// contradiction proves the surface one-sided.
fn topology(tris: &[[u32; 3]]) -> Topo {
    let n = tris.iter().flatten().map(|&i| i as usize + 1).max().unwrap_or(0);
    let mut used = vec![false; n];
    for t in tris {
        for &i in t {
            used[i as usize] = true;
        }
    }
    let mut he: Vec<(u64, u32, i8)> = Vec::with_capacity(tris.len() * 3);
    for (ti, t) in tris.iter().enumerate() {
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            let (lo, hi, d) = if a < b { (a, b, 1) } else { (b, a, -1) };
            he.push(((lo as u64) << 32 | hi as u64, ti as u32, d));
        }
    }
    he.sort_unstable_by_key(|h| h.0);
    let mut parts = Dsu::new(n);
    let mut bnd = Dsu::new(n);
    let mut on_b = vec![false; n];
    let mut adj: Vec<Vec<(u32, i8)>> = vec![Vec::new(); tris.len()];
    let mut edge_at: Vec<usize> = Vec::new();
    let (mut bedges, mut manifold, mut oriented) = (0usize, true, true);
    let mut i = 0;
    while i < he.len() {
        let mut j = i + 1;
        while j < he.len() && he[j].0 == he[i].0 {
            j += 1;
        }
        let (a, b) = ((he[i].0 >> 32) as usize, (he[i].0 & 0xffff_ffff) as usize);
        edge_at.push(a);
        parts.union(a, b);
        match j - i {
            1 => {
                bedges += 1;
                bnd.union(a, b);
                on_b[a] = true;
                on_b[b] = true;
            }
            2 => {
                // Neighbours agree when they run along the edge in opposite directions.
                let r = -he[i].2 * he[i + 1].2;
                if r < 0 {
                    oriented = false;
                }
                adj[he[i].1 as usize].push((he[i + 1].1, r));
                adj[he[i + 1].1 as usize].push((he[i].1, r));
            }
            _ => manifold = false,
        }
        i = j;
    }
    let mut flip = vec![0i8; tris.len()];
    let mut orientable = manifold;
    let mut stack = Vec::new();
    for s in 0..tris.len() {
        if flip[s] != 0 {
            continue;
        }
        flip[s] = 1;
        stack.push(s);
        while let Some(t) = stack.pop() {
            for &(u, r) in &adj[t] {
                let want = r * flip[t];
                let u = u as usize;
                if flip[u] == 0 {
                    flip[u] = want;
                    stack.push(u);
                } else if flip[u] != want {
                    orientable = false;
                }
            }
        }
    }
    fn slot(r: usize, part_of: &mut HashMap<usize, usize>, counts: &mut Vec<(i64, i64, i64)>) -> usize {
        *part_of.entry(r).or_insert_with(|| {
            counts.push((0, 0, 0));
            counts.len() - 1
        })
    }
    let mut part_of: HashMap<usize, usize> = HashMap::new();
    let mut counts: Vec<(i64, i64, i64)> = Vec::new();
    let mut verts = 0;
    for v in 0..n {
        if used[v] {
            verts += 1;
            let r = parts.find(v);
            let s = slot(r, &mut part_of, &mut counts);
            counts[s].0 += 1;
        }
    }
    for &a in &edge_at {
        let r = parts.find(a);
        let s = slot(r, &mut part_of, &mut counts);
        counts[s].1 += 1;
    }
    for t in tris {
        let r = parts.find(t[0] as usize);
        let s = slot(r, &mut part_of, &mut counts);
        counts[s].2 += 1;
    }
    let mut roots: Vec<usize> = (0..n).filter(|&v| on_b[v]).map(|v| bnd.find(v)).collect();
    roots.sort_unstable();
    roots.dedup();
    Topo {
        verts,
        edges: edge_at.len(),
        faces: tris.len(),
        boundary_edges: bedges,
        loops: roots.len(),
        parts: counts.iter().map(|c| c.0 - c.1 + c.2).collect(),
        manifold,
        orientable,
        oriented,
    }
}

/// A grid of (nu + 1) × (nv + 1) samples of f(u, v) for u, v in [0, 1].
/// Returns the sheet to draw and the same triangles with the seams glued:
/// `glue(i, j)` names a grid point that is the same point of the surface
/// as (i, j). Gluing goes by index, so the topology never depends on where
/// sheets happen to cross in space.
fn glued_sheet(nu: usize, nv: usize, f: &dyn Fn(f64, f64) -> DVec3, glue: &dyn Fn(usize, usize) -> (usize, usize)) -> (TriMesh, Vec<[u32; 3]>) {
    let w = nu + 1;
    let id = |i: usize, j: usize| j * w + i;
    let mut m = TriMesh::new();
    for j in 0..=nv {
        for i in 0..=nu {
            m.vertex(f(i as f64 / nu as f64, j as f64 / nv as f64));
        }
    }
    let mut dsu = Dsu::new(w * (nv + 1));
    for j in 0..=nv {
        for i in 0..=nu {
            let (a, b) = glue(i, j);
            dsu.union(id(i, j), id(a, b));
        }
    }
    let canon: Vec<u32> = (0..w * (nv + 1)).map(|k| dsu.find(k) as u32).collect();
    let mut topo = Vec::with_capacity(2 * nu * nv);
    for j in 0..nv {
        for i in 0..nu {
            let q = [id(i, j), id(i + 1, j), id(i + 1, j + 1), id(i, j + 1)];
            for t in [[q[0], q[1], q[2]], [q[0], q[2], q[3]]] {
                let g = t.map(|k| canon[k]);
                if g[0] != g[1] && g[1] != g[2] && g[0] != g[2] {
                    m.tri(t[0] as u32, t[1] as u32, t[2] as u32);
                    topo.push(g);
                }
            }
        }
    }
    (m, topo)
}

/// Push a triangle turned to face along `out`.
fn tri_out(m: &mut TriMesh, a: u32, b: u32, c: u32, out: DVec3) {
    let (pa, pb, pc) = (m.pos[a as usize], m.pos[b as usize], m.pos[c as usize]);
    if (pb - pa).cross(pc - pa).dot(out) < 0.0 {
        m.tri(a, c, b);
    } else {
        m.tri(a, b, c);
    }
}

fn yes_no(b: bool) -> &'static str {
    if b {
        "Yes"
    } else {
        "No"
    }
}

/// The facts every surface here shares, from its glued triangles.
fn surface_facts(b: &mut Built, t: &Topo) {
    b.fact(Fact::count("Euler characteristic V − E + F", t.chi()));
    b.fact(Fact::text(
        "Orientable",
        if t.orientable { "Yes — the triangles can all be turned to face one way (checked on the mesh)" } else { "No — the triangles cannot all be turned to face one way (checked on the mesh)" },
    ));
    b.fact(Fact::count("Boundary curves", t.loops as i64));
}

// ------------------------------------------------------------ Möbius strip

const MOB_R: f64 = 1.3;

fn mobius(p: &P) -> Built {
    let k = p.i("twists").max(1);
    let kf = k as f64;
    let w = p.f("width");
    let t = p.f("thickness");
    let hw = w / 2.0;
    let odd = k % 2 == 1;
    let f = move |u: f64, v: f64| {
        let (s, c) = (kf * u / 2.0).sin_cos();
        DVec3::new((MOB_R + v * c) * u.cos(), (MOB_R + v * c) * u.sin(), v * s)
    };
    let fu = move |u: f64, v: f64| {
        let (s, c) = (kf * u / 2.0).sin_cos();
        let r = MOB_R + v * c;
        DVec3::new(-r * u.sin() - v * kf / 2.0 * s * u.cos(), r * u.cos() - v * kf / 2.0 * s * u.sin(), v * kf / 2.0 * c)
    };
    let fv = move |u: f64, _v: f64| {
        let (s, c) = (kf * u / 2.0).sin_cos();
        DVec3::new(c * u.cos(), c * u.sin(), s)
    };
    let nrm = move |u: f64, v: f64| fu(u, v).cross(fv(u, v)).normalize();
    // |f_u × f_v| = |f_u| because f_v is a unit vector at right angles to f_u.
    let da = move |u: f64, v: f64| {
        let c = (kf * u / 2.0).cos();
        ((MOB_R + v * c).powi(2) + kf * kf * v * v / 4.0).sqrt()
    };
    let area = quad2(&da, (0.0, TAU), (-hw, hw), 1e-10);
    let edge_len = quad(&|u| da(u, hw) + da(u, -hw), 0.0, TAU, 1e-11);

    let mut b = Built::new(Kind::Space);
    let nu = (120 + 40 * k) as usize;
    let nv = 12;
    let (sheet, glued) = glued_sheet(nu, nv, &|a, bb| f(TAU * a, -hw + w * bb), &|i, j| if i == nu { (0, if odd { nv - j } else { j }) } else { (i, j) });
    let strip = topology(&glued);

    // Edges: one curve going round twice for an odd count, two curves otherwise.
    let edge_pts = |v: f64, turns: f64| -> Vec<DVec3> { (0..(nu as f64 * turns) as usize).map(|i| f(TAU * i as f64 / nu as f64, v)).collect() };
    if odd {
        b.lines.push(kit::ink(edge_pts(hw, 2.0), true));
    } else {
        b.lines.push(kit::ink(edge_pts(hw, 1.0), true));
        b.lines.push(kit::ink(edge_pts(-hw, 1.0), true));
    }
    b.lines.push(kit::faint(edge_pts(0.0, 1.0), true));

    // Linking: of the edge with the centre line (odd), of the two edges (even).
    let lk = if odd {
        let e: Curve = (Box::new(move |s: f64| f(2.0 * s, hw)), Box::new(move |s: f64| 2.0 * fu(2.0 * s, hw)));
        let c: Curve = (Box::new(|s: f64| DVec3::new(MOB_R * s.cos(), MOB_R * s.sin(), 0.0)), Box::new(|s: f64| DVec3::new(-MOB_R * s.sin(), MOB_R * s.cos(), 0.0)));
        gauss_link(&e, &c)
    } else {
        let e1: Curve = (Box::new(move |s: f64| f(s, hw)), Box::new(move |s: f64| fu(s, hw)));
        let e2: Curve = (Box::new(move |s: f64| f(s, -hw)), Box::new(move |s: f64| fu(s, -hw)));
        gauss_link(&e1, &e2)
    };

    b.fact(Fact::count("Half-twists", k));
    b.fact(Fact::text("Sides", if strip.orientable { "Two" } else { "One" }));
    b.fact(Fact::count("Edges (boundary curves)", strip.loops as i64));
    b.fact(Fact::text(
        "Orientable",
        if strip.orientable { "Yes — an even number of half-twists gives a two-sided band (checked on the mesh)" } else { "No — one side, one edge: the triangles cannot all be turned to face one way (checked on the mesh)" },
    ));
    b.fact(Fact::count("Euler characteristic V − E + F", strip.chi()));
    b.fact(Fact::area("Surface area", area));
    b.fact(Fact::len("Edge length", edge_len));
    b.fact(Fact::len("Centre line length", TAU * MOB_R).exact("2π · 1.3"));
    let lk_label = if odd { "Linking number of edge and centre line" } else { "Linking number of the two edges" };
    match whole(lk) {
        Some(n) => b.fact(Fact::count(lk_label, n.abs())),
        None => b.fact(Fact::num(lk_label, lk)),
    };
    if odd {
        let kind = match k {
            1 => "Unknot — a single circle that goes round twice".to_string(),
            3 => "Trefoil, the torus knot T(2, 3)".to_string(),
            5 => "Cinquefoil, the torus knot T(2, 5)".to_string(),
            _ => format!("The torus knot T(2, {k})"),
        };
        b.fact(Fact::text("Edge as a knot", &kind));
    }

    if t <= 0.0 {
        b.mesh = sheet;
        b.solid = false;
        b.fact(Fact::text("Volume", "None — a surface has no inside. Set a thickness to make the solid band."));
    } else {
        let (mesh, topo, corners) = thick_band(nu, 10, 3, hw, t, odd, &f, &nrm);
        b.mesh = mesh;
        b.solid = true;
        b.lines.extend(corners);
        let n_u = move |u: f64, v: f64| d5(&|x| nrm(x, v), u, 1e-4);
        let n_v = move |u: f64, v: f64| d5(&|y| nrm(u, y), v, 1e-4);
        // ∬ K dA = ∬ det(n_u, n_v, n) du dv; the mean-curvature term cancels
        // over a slab symmetric about the strip.
        let ktot = quad2(&|u, v| n_u(u, v).cross(n_v(u, v)).dot(nrm(u, v)), (0.0, TAU), (-hw, hw), 1e-9);
        let vol = t * area + t.powi(3) / 12.0 * ktot;
        let sheet_el = |u: f64, v: f64, s: f64| (fu(u, v) + s * n_u(u, v)).cross(fv(u, v) + s * n_v(u, v)).dot(nrm(u, v)).abs();
        let faces = quad2(&|u, v| sheet_el(u, v, t / 2.0) + sheet_el(u, v, -t / 2.0), (0.0, TAU), (-hw, hw), 1e-9);
        let walls = quad2(&|u, s| (fu(u, hw) + s * n_u(u, hw)).cross(nrm(u, hw)).length() + (fu(u, -hw) + s * n_u(u, -hw)).cross(nrm(u, -hw)).length(), (0.0, TAU), (-t / 2.0, t / 2.0), 1e-10);
        // No focal points: the offset sheets never fold back over the strip.
        let mut fold_free = true;
        for i in 0..72 {
            for j in 0..=12 {
                let (u, v) = (TAU * i as f64 / 72.0, -hw + w * j as f64 / 12.0);
                for s in [t / 2.0, -t / 2.0] {
                    let d = (fu(u, v) + s * n_u(u, v)).cross(fv(u, v) + s * n_v(u, v)).dot(nrm(u, v));
                    fold_free &= d > 0.0;
                }
            }
        }
        b.fact(Fact::vol("Volume of the solid band", vol).exact("t·A + (t³/12)·∬K dA"));
        b.fact(Fact::num("Total curvature of the strip ∬K dA", ktot));
        b.fact(Fact::area("Surface area of the solid band", faces + walls));
        b.fact(Fact::text("Solid band", &format!("A solid torus: its surface has χ = {} and is orientable: {} (checked on the mesh)", topo.chi(), yes_no(topo.orientable).to_lowercase())));
        b.note(&format!("The thickened band has a volume, {:.6}; the strip itself has none, because a surface has no inside.", vol));
        if !fold_free {
            b.note("At this thickness the offset surfaces fold over themselves, so the volume formula no longer holds.");
        }
    }

    let nf = 120;
    b.frames = (0..=nf)
        .map(|i| {
            let u = TAU * i as f64 / nf as f64;
            let nn = nrm(u, 0.0);
            Frame { pos: f(u, 0.0) + nn * (t / 2.0), rot: DQuat::from_rotation_arc(DVec3::Z, nn) }
        })
        .collect();
    b.frames_mode = "marker";
    b.note(if odd {
        "Play the animation: a normal arrow carried once along the centre line comes back pointing the other way."
    } else {
        "Play the animation: a normal arrow carried once along the centre line comes back pointing the same way."
    });
    b.note("Area, lengths and volume come from the exact surface by adaptive quadrature; the counts come from the triangles, with the seam glued by index.");
    b
}

/// The strip thickened along its normal: a closed surface made of the two
/// offset sheets and the two edge walls, with creases at the corners.
#[allow(clippy::too_many_arguments)]
fn thick_band(nu: usize, nv: usize, ns: usize, hw: f64, t: f64, odd: bool, f: &dyn Fn(f64, f64) -> DVec3, nrm: &dyn Fn(f64, f64) -> DVec3) -> (TriMesh, Topo, Vec<Line>) {
    // Columns of one cross-section, going round it: top, outer wall, bottom, inner wall.
    let mut cols: Vec<(f64, f64, u8)> = Vec::new();
    for j in 0..=nv {
        cols.push((-hw + 2.0 * hw * j as f64 / nv as f64, t / 2.0, 0));
    }
    for i in 0..=ns {
        cols.push((hw, t / 2.0 - t * i as f64 / ns as f64, 1));
    }
    for j in 0..=nv {
        cols.push((hw - 2.0 * hw * j as f64 / nv as f64, -t / 2.0, 2));
    }
    for i in 0..=ns {
        cols.push((-hw, -t / 2.0 + t * i as f64 / ns as f64, 3));
    }
    let nc = cols.len();
    let half = nc / 2;
    let mut m = TriMesh::new();
    for r in 0..=nu {
        let u = TAU * r as f64 / nu as f64;
        for &(v, s, _) in &cols {
            m.vertex(f(u, v) + s * nrm(u, v));
        }
    }
    let id = |r: usize, c: usize| r * nc + c;
    let mut dsu = Dsu::new((nu + 1) * nc);
    for r in 0..=nu {
        for c in 0..nc {
            if c + 1 < nc && cols[c].2 != cols[c + 1].2 {
                dsu.union(id(r, c), id(r, c + 1));
            }
        }
        dsu.union(id(r, nc - 1), id(r, 0));
    }
    for c in 0..nc {
        // One turn brings the top round to the bottom when the twist count is odd.
        dsu.union(id(nu, c), id(0, if odd { (c + half) % nc } else { c }));
    }
    let mut topo = Vec::new();
    for r in 0..nu {
        let u = TAU * (r as f64 + 0.5) / nu as f64;
        for c in 0..nc - 1 {
            if cols[c].2 != cols[c + 1].2 {
                continue;
            }
            let v = 0.5 * (cols[c].0 + cols[c + 1].0);
            let out = match cols[c].2 {
                0 => nrm(u, v),
                2 => -nrm(u, v),
                1 => d5(&|y| f(u, y), hw, 1e-4),
                _ => -d5(&|y| f(u, y), -hw, 1e-4),
            };
            let q = [id(r, c), id(r + 1, c), id(r + 1, c + 1), id(r, c + 1)].map(|x| x as u32);
            for tri in [[q[0], q[1], q[2]], [q[0], q[2], q[3]]] {
                tri_out(&mut m, tri[0], tri[1], tri[2], out);
                let last = *m.tri.last().unwrap_or(&tri);
                topo.push(last.map(|x| dsu.find(x as usize) as u32));
            }
        }
    }
    let corner = |v: f64, s: f64| -> Line { kit::ink((0..=nu).map(|r| { let u = TAU * r as f64 / nu as f64; f(u, v) + s * nrm(u, v) }).collect(), false) };
    let lines = vec![corner(hw, t / 2.0), corner(hw, -t / 2.0), corner(-hw, t / 2.0), corner(-hw, -t / 2.0)];
    (m, topology(&topo), lines)
}

// ------------------------------------------------------------ Klein bottle

/// The classic bottle (a polynomial in cos u, sin u, cos v, sin v), stood up.
fn bottle(u: f64, v: f64) -> DVec3 {
    let (su, cu) = u.sin_cos();
    let (sv, cv) = v.sin_cos();
    let c2 = cu * cu;
    let c3 = c2 * cu;
    let c4 = c2 * c2;
    let c5 = c4 * cu;
    let c6 = c3 * c3;
    let c7 = c6 * cu;
    let x = -2.0 / 15.0 * cu * (3.0 * cv - 30.0 * su + 90.0 * c4 * su - 60.0 * c6 * su + 5.0 * cu * cv * su);
    let y = -1.0 / 15.0 * su * (3.0 * cv - 3.0 * c2 * cv - 48.0 * c4 * cv + 48.0 * c6 * cv - 60.0 * su + 5.0 * cu * cv * su - 5.0 * c3 * cv * su - 80.0 * c5 * cv * su + 80.0 * c7 * cv * su);
    let z = 2.0 / 15.0 * (3.0 + 5.0 * cu * su) * sv;
    // Turn so the bottle stands on z, then centre and size it.
    0.8 * DVec3::new(x - 0.1534, -z, y - 2.1032)
}

const FIG8_A: f64 = 2.0;
const FIG8_K: f64 = 0.6;

/// The figure-8 immersion: a figure-eight cross-section swept round a
/// circle with a half-turn.
fn figure8(u: f64, v: f64) -> DVec3 {
    let (sh, ch) = (u / 2.0).sin_cos();
    let r = FIG8_A + ch * v.sin() - sh * (2.0 * v).sin();
    FIG8_K * DVec3::new(r * u.cos(), r * u.sin(), sh * v.sin() + ch * (2.0 * v).sin())
}

/// Solve f(u1, v1) = f(u2, v2) for (u1, u2, v2) by Newton's method.
fn self_meet(f: &dyn Fn(f64, f64) -> DVec3, v1: f64, mut x: DVec3) -> Option<DVec3> {
    for _ in 0..40 {
        let r = f(x.x, v1) - f(x.y, x.z);
        if r.length() < 1e-14 {
            return Some(x);
        }
        let j = DMat3::from_cols(d5(&|s| f(s, v1), x.x, 1e-4), -d5(&|s| f(s, x.z), x.y, 1e-4), -d5(&|s| f(x.y, s), x.z, 1e-4));
        if j.determinant().abs() < 1e-16 {
            return None;
        }
        x -= j.inverse() * r;
    }
    ((f(x.x, v1) - f(x.y, x.z)).length() < 1e-11).then_some(x)
}

/// The bottle's self-intersection: where the neck (u ≈ 2.55) passes through
/// the wall (u ≈ 0.5). For each angle v1 round the neck there is one point.
fn bottle_seam(n: usize) -> Vec<(f64, DVec3)> {
    let mut x = DVec3::new(2.5507, 0.5124, 0.0);
    let mut out = Vec::with_capacity(n + 1);
    for i in 0..=n {
        let v1 = TAU * i as f64 / n as f64;
        if let Some(y) = self_meet(&bottle, v1, x) {
            x = y;
            out.push((v1, x));
        }
    }
    out
}

fn klein(p: &P) -> Built {
    let fig8 = p.u("form") == 1;
    let mut b = Built::new(Kind::Space);
    let f: &dyn Fn(f64, f64) -> DVec3 = if fig8 { &figure8 } else { &bottle };
    let umax = if fig8 { TAU } else { PI };
    let (nu, nv) = (180, 72);
    let (mesh, glued) = if fig8 {
        glued_sheet(nu, nv, &|a, c| figure8(TAU * a, TAU * c), &|i, j| if i == nu { (0, (nv - j % nv) % nv) } else if j == nv { (i, 0) } else { (i, j) })
    } else {
        // (π, v) is the same point as (0, π − v): the gluing that makes it one-sided.
        glued_sheet(nu, nv, &|a, c| bottle(PI * a, TAU * c), &|i, j| if i == nu { (0, (nv / 2 + nv - j % nv) % nv) } else if j == nv { (i, 0) } else { (i, j) })
    };
    b.mesh = mesh;
    b.solid = false;
    let topo = topology(&glued);
    let area = quad2(&|u, v| area_element(f, u, v, 1e-3), (0.0, umax), (0.0, TAU), 1e-9);

    let (seam_len, exact) = if fig8 {
        let r = FIG8_A * FIG8_K;
        b.lines.push(kit::accent((0..240).map(|i| { let a = TAU * i as f64 / 240.0; DVec3::new(r * a.cos(), r * a.sin(), 0.0) }).collect(), true));
        (TAU * r, Some("2π · 1.2"))
    } else {
        let seam = bottle_seam(360);
        b.lines.push(kit::accent(seam.iter().take(360).map(|(v1, x)| bottle(x.x, *v1)).collect(), true));
        // Length by quadrature of |dP/dv1|, with dP/dv1 from the implicit function theorem.
        let speed = |v1: f64| -> f64 {
            let guess = seam[((v1 / TAU * 360.0).round() as usize).min(seam.len() - 1)].1;
            let Some(x) = self_meet(&bottle, v1, guess) else { return 0.0 };
            let fv1 = d5(&|s| bottle(x.x, s), v1, 1e-4);
            let fu1 = d5(&|s| bottle(s, v1), x.x, 1e-4);
            let j = DMat3::from_cols(fu1, -d5(&|s| bottle(s, x.z), x.y, 1e-4), -d5(&|s| bottle(x.y, s), x.z, 1e-4));
            let xp = -(j.inverse() * fv1);
            (fu1 * xp.x + fv1).length()
        };
        (quad(&speed, 0.0, TAU, 1e-9), None)
    };

    b.fact(Fact::text("Form", if fig8 { "Figure-8 immersion" } else { "Bottle" }));
    surface_facts(&mut b, &topo);
    b.fact(Fact::text("Sides", "One"));
    b.fact(Fact::area("Surface area", area));
    b.fact(Fact::text("Volume", "None — one-sided, so it encloses nothing"));
    let mut sl = Fact::len("Self-intersection curve length", seam_len);
    if let Some(e) = exact {
        sl = sl.exact(e);
    }
    b.fact(sl);
    b.fact(Fact::text("Self-intersection", if fig8 { "One circle, where the figure-eight cross-section crosses itself" } else { "One closed curve, where the neck passes through the wall" }));
    b.note("In four dimensions it does not pass through itself: see Klein bottle in four dimensions.");
    b.note("A glass Klein bottle holds water only because the 3D model passes through itself; the surface itself has one side and no inside.");
    b.note("The amber curve is the self-intersection, found by Newton's method on the exact parametrization. The area is by adaptive quadrature.");
    b
}

// ------------------------------------------------- the projective plane, three ways

/// A hemisphere grid glued into the projective plane: the pole is one point
/// and opposite points of the rim are the same point.
fn rp2_sheet(map: &dyn Fn(DVec3) -> DVec3, nphi: usize, nth: usize) -> (TriMesh, Vec<[u32; 3]>) {
    glued_sheet(
        nphi,
        nth,
        &|a, c| {
            let (st, ct) = (c * PI / 2.0).sin_cos();
            let (sp, cp) = (a * TAU).sin_cos();
            map(DVec3::new(st * cp, st * sp, ct))
        },
        &|i, j| {
            if j == 0 {
                (0, 0)
            } else if i == nphi {
                (0, j)
            } else if j == nth {
                ((i + nphi / 2) % nphi, j)
            } else {
                (i, j)
            }
        },
    )
}

/// Area of the image of the hemisphere under a map of the sphere, from the
/// map's derivative `dm(s, v)` in direction v at s.
fn rp2_area(dm: &dyn Fn(DVec3, DVec3) -> DVec3, phi_max: f64, copies: f64) -> f64 {
    copies
        * quad2(
            &|th, ph| {
                let (st, ct) = th.sin_cos();
                let (sp, cp) = ph.sin_cos();
                let s = DVec3::new(st * cp, st * sp, ct);
                let a = DVec3::new(ct * cp, ct * sp, -st);
                let c = DVec3::new(-st * sp, st * cp, 0.0);
                dm(s, a).cross(dm(s, c)).length()
            },
            (0.0, PI / 2.0),
            (0.0, phi_max),
            1e-10,
        )
}

const ROMAN_K: f64 = 3.0;

fn roman_map(s: DVec3) -> DVec3 {
    ROMAN_K * DVec3::new(s.y * s.z, s.x * s.z, s.x * s.y)
}

fn roman(_p: &P) -> Built {
    let mut b = Built::new(Kind::Space);
    let (mesh, glued) = rp2_sheet(&roman_map, 192, 64);
    b.mesh = mesh;
    let topo = topology(&glued);
    let dm = |s: DVec3, v: DVec3| ROMAN_K * DVec3::new(v.y * s.z + s.y * v.z, v.x * s.z + s.x * v.z, v.x * s.y + s.x * v.y);
    // Turning the sphere a quarter-turn about z moves the surface rigidly, so a quarter of the rim angle is enough.
    let area = rp2_area(&dm, PI / 2.0, 4.0);
    let h = ROMAN_K / 2.0;
    for axis in [DVec3::X, DVec3::Y, DVec3::Z] {
        b.lines.push(kit::accent(vec![-h * axis, h * axis], false));
        b.points.push(h * axis);
        b.points.push(-h * axis);
    }
    b.points.push(DVec3::ZERO);
    b.fact(Fact::text("Equation", "x²y² + y²z² + z²x² = 3xyz"));
    surface_facts(&mut b, &topo);
    b.fact(Fact::area("Surface area", area));
    b.fact(Fact::text("Volume", "None — one-sided, so it encloses nothing"));
    b.fact(Fact::count("Triple points", 1));
    b.fact(Fact::count("Pinch points", 6));
    b.fact(Fact::text("Self-intersection", "Three segments along the axes, crossing at the triple point"));
    b.fact(Fact::len("Length of each double segment", 2.0 * h).exact("3"));
    b.note("The amber segments are where the surface passes through itself; their ends are pinch points, where the surface folds to a point like a Whitney umbrella.");
    b.note("The projective plane is made from a hemisphere by joining opposite points of its rim. The area is by adaptive quadrature of the exact map.");
    b
}

const CROSS_K: f64 = 1.5;

fn cross_map(s: DVec3) -> DVec3 {
    CROSS_K * DVec3::new(s.y * s.z, 2.0 * s.x * s.y, s.x * s.x - s.y * s.y)
}

fn cross_cap(_p: &P) -> Built {
    let mut b = Built::new(Kind::Space);
    let (mesh, glued) = rp2_sheet(&cross_map, 192, 64);
    b.mesh = mesh;
    let topo = topology(&glued);
    let dm = |s: DVec3, v: DVec3| CROSS_K * DVec3::new(v.y * s.z + s.y * v.z, 2.0 * (v.x * s.y + s.x * v.y), 2.0 * (s.x * v.x - s.y * v.y));
    // A half-turn of the sphere about z only flips the sign of x: half the rim is enough.
    let area = rp2_area(&dm, PI, 2.0);
    b.lines.push(kit::accent(vec![DVec3::ZERO, DVec3::new(0.0, 0.0, CROSS_K)], false));
    b.points.push(DVec3::ZERO);
    b.points.push(DVec3::new(0.0, 0.0, CROSS_K));
    surface_facts(&mut b, &topo);
    b.fact(Fact::area("Surface area", area));
    b.fact(Fact::text("Volume", "None — one-sided, so it encloses nothing"));
    b.fact(Fact::count("Pinch points", 2));
    b.fact(Fact::len("Self-intersection segment", CROSS_K).exact("1.5"));
    b.note("The amber segment is where the surface passes through itself: (x, 0, z) and (x, 0, −z) land on the same point. Its two ends are pinch points.");
    b.note("The cross-cap is a Möbius strip with its edge sewn to a disc. The area is by adaptive quadrature of the exact map.");
    b
}

const BOY_Z: f64 = 0.778_699_7;
const BOY_K: f64 = 1.3;

/// Bryant–Kusner: X = g/|g|² with g a minimal surface with three planar
/// ends. Written so that nothing is divided by zero where the denominator
/// w⁶ + √5 w³ − 1 vanishes (there X passes through the origin).
fn boy_raw(w: Cx) -> DVec3 {
    let s5 = 5f64.sqrt();
    let one = Cx::new(1.0, 0.0);
    let w3 = w * w * w;
    let w4 = w3 * w;
    let w6 = w3 * w3;
    let d = w6 + w3.scale(s5) - one;
    let dc = d.conj();
    let h = DVec3::new(-1.5 * (w * (one - w4) * dc).im, -1.5 * (w * (one + w4) * dc).re, ((one + w6) * dc).im - 0.5 * d.norm2());
    let hh = h.length_squared();
    if hh == 0.0 {
        return DVec3::ZERO;
    }
    h * (d.norm2() / hh)
}

fn boy(w: Cx) -> DVec3 {
    BOY_K * (boy_raw(w) + DVec3::new(0.0, 0.0, BOY_Z))
}

/// One loop of the double curve, traced from the triple point along the
/// crossing of sheets a and b by predictor–corrector continuation.
fn boy_petal(wa: Cx, wb: Cx) -> Vec<DVec3> {
    let x = |v: [f64; 4]| boy_raw(Cx::new(v[0], v[1])) - boy_raw(Cx::new(v[2], v[3]));
    let jac = |v: [f64; 4]| -> [DVec3; 4] {
        let h = 1e-7;
        let mut out = [DVec3::ZERO; 4];
        for (k, o) in out.iter_mut().enumerate() {
            let (mut a, mut c) = (v, v);
            a[k] += h;
            c[k] -= h;
            *o = (x(a) - x(c)) / (2.0 * h);
        }
        out
    };
    // The null direction of a 3 × 4 Jacobian, by signed 3 × 3 minors.
    let null = |j: &[DVec3; 4]| -> [f64; 4] {
        let det = |a: DVec3, b: DVec3, c: DVec3| a.dot(b.cross(c));
        let t = [det(j[1], j[2], j[3]), -det(j[0], j[2], j[3]), det(j[0], j[1], j[3]), -det(j[0], j[1], j[2])];
        let n = t.iter().map(|v| v * v).sum::<f64>().sqrt();
        t.map(|v| v / n)
    };
    let correct = |mut v: [f64; 4]| -> Option<[f64; 4]> {
        for _ in 0..12 {
            let r = x(v);
            if r.length() < 1e-13 {
                return Some(v);
            }
            let j = jac(v);
            // Smallest step that cancels r: Jᵀ (J Jᵀ)⁻¹ r.
            let jjt = DMat3::from_cols_array(&[
                j.iter().map(|c| c.x * c.x).sum::<f64>(), j.iter().map(|c| c.x * c.y).sum::<f64>(), j.iter().map(|c| c.x * c.z).sum::<f64>(),
                j.iter().map(|c| c.y * c.x).sum::<f64>(), j.iter().map(|c| c.y * c.y).sum::<f64>(), j.iter().map(|c| c.y * c.z).sum::<f64>(),
                j.iter().map(|c| c.z * c.x).sum::<f64>(), j.iter().map(|c| c.z * c.y).sum::<f64>(), j.iter().map(|c| c.z * c.z).sum::<f64>(),
            ]);
            if jjt.determinant().abs() < 1e-30 {
                return None;
            }
            let y = jjt.inverse() * r;
            for k in 0..4 {
                v[k] -= j[k].dot(y);
            }
        }
        (x(v).length() < 1e-10).then_some(v)
    };
    // Leave the triple point along the line where the tangent planes of a and b meet.
    let plane = |w: Cx| -> (DVec3, DVec3) {
        let h = 1e-6;
        (
            (boy_raw(Cx::new(w.re + h, w.im)) - boy_raw(Cx::new(w.re - h, w.im))) / (2.0 * h),
            (boy_raw(Cx::new(w.re, w.im + h)) - boy_raw(Cx::new(w.re, w.im - h))) / (2.0 * h),
        )
    };
    let (a1, a2) = plane(wa);
    let (b1, b2) = plane(wb);
    let dir = a1.cross(a2).cross(b1.cross(b2)).normalize();
    let lift = |c1: DVec3, c2: DVec3, target: DVec3| -> (f64, f64) {
        let m = DMat3::from_cols(c1, c2, c1.cross(c2));
        let s = m.inverse() * target;
        (s.x, s.y)
    };
    let eps = 0.004;
    let (da, ea) = lift(a1, a2, dir * eps);
    let (db, eb) = lift(b1, b2, dir * eps);
    let Some(mut v) = correct([wa.re + da, wa.im + ea, wb.re + db, wb.im + eb]) else { return Vec::new() };
    let mut pts = vec![DVec3::ZERO, boy_raw(Cx::new(v[0], v[1]))];
    let mut t_prev = {
        let t = null(&jac(v));
        let img = jac_img(&v, &t);
        if img.dot(dir) < 0.0 { t.map(|c| -c) } else { t }
    };
    let step = 0.01;
    let mut far = false;
    for _ in 0..4000 {
        let mut t = null(&jac(v));
        if t.iter().zip(t_prev.iter()).map(|(a, b)| a * b).sum::<f64>() < 0.0 {
            t = t.map(|c| -c);
        }
        // Scale the step so the image moves about `step`.
        let speed = jac_img(&v, &t).length().max(1e-9);
        let mut h = step / speed;
        let mut next = None;
        for _ in 0..8 {
            let guess = [v[0] + h * t[0], v[1] + h * t[1], v[2] + h * t[2], v[3] + h * t[3]];
            if let Some(y) = correct(guess) {
                next = Some(y);
                break;
            }
            h *= 0.5;
        }
        let Some(y) = next else { break };
        v = y;
        t_prev = t;
        let pt = boy_raw(Cx::new(v[0], v[1]));
        if pt.length() > 0.1 {
            far = true;
        }
        if far && pt.length() < 1.5 * step {
            break;
        }
        pts.push(pt);
    }
    pts.push(DVec3::ZERO);
    pts
}

/// How fast the image moves along direction t of the pair space.
fn jac_img(v: &[f64; 4], t: &[f64; 4]) -> DVec3 {
    let h = 1e-7;
    let a = boy_raw(Cx::new(v[0] + h * t[0], v[1] + h * t[1]));
    let c = boy_raw(Cx::new(v[0] - h * t[0], v[1] - h * t[1]));
    (a - c) / (2.0 * h)
}

/// The three points of the disc that land on the triple point: the roots of
/// w⁶ + √5 w³ − 1 inside the unit circle.
fn boy_triple_roots() -> [Cx; 3] {
    let r = ((3.0 - 5f64.sqrt()) / 2.0).cbrt();
    [0.0, 1.0, 2.0].map(|k| Cx::polar(r, TAU * k / 3.0))
}

fn boys(_p: &P) -> Built {
    let mut b = Built::new(Kind::Space);
    let (nphi, nrho) = (240, 80);
    let (mesh, glued) = glued_sheet(nphi, nrho, &|a, c| boy(Cx::polar(c, TAU * a)), &|i, j| {
        if j == 0 {
            (0, 0)
        } else if i == nphi {
            (0, j)
        } else if j == nrho {
            ((i + nphi / 2) % nphi, j)
        } else {
            (i, j)
        }
    });
    b.mesh = mesh;
    let topo = topology(&glued);
    // Area: the map turns by 120° when w does, so one third of the disc is enough.
    let el = |rho: f64, phi: f64| {
        let w = Cx::polar(rho, phi);
        let h = 1e-4;
        let fx = d5(&|s| boy(Cx::new(s, w.im)), w.re, h);
        let fy = d5(&|s| boy(Cx::new(w.re, s)), w.im, h);
        fx.cross(fy).length() * rho
    };
    let area = 3.0 * quad2(&|phi, rho| el(rho, phi), (0.0, TAU / 3.0), (0.0, 1.0), 1e-9);
    let roots = boy_triple_roots();
    for k in 0..3 {
        let petal = boy_petal(roots[k], roots[(k + 1) % 3]);
        if petal.len() > 2 {
            b.lines.push(kit::accent(petal.iter().map(|p| BOY_K * (*p + DVec3::new(0.0, 0.0, BOY_Z))).collect(), false));
        }
    }
    let triple = BOY_K * DVec3::new(0.0, 0.0, BOY_Z);
    b.points.push(triple);
    // An immersion: the area element never vanishes on the closed disc.
    let mut least = f64::INFINITY;
    for i in 0..60 {
        for j in 1..=30 {
            let (rho, phi) = (j as f64 / 30.0, TAU * i as f64 / 60.0);
            least = least.min(el(rho, phi) / rho);
        }
    }
    surface_facts(&mut b, &topo);
    b.fact(Fact::area("Surface area", area));
    b.fact(Fact::text("Volume", "None — one-sided, so it encloses nothing"));
    b.fact(Fact::count("Triple points", 1));
    b.fact(Fact::text("Triple point", "The three roots of w⁶ + √5 w³ − 1 inside the disc all land here: there the minimal surface runs off to infinity, so its inversion passes through one point"));
    b.fact(Fact::text("Self-intersection", "One curve of three loops, each through the triple point"));
    b.fact(Fact::count("Pinch points", 0));
    b.fact(Fact::num("Smallest area stretch of the map (never zero: no pinch points)", least));
    b.fact(Fact::text("Symmetry", "Three-fold, about the vertical axis"));
    b.note("Boy's surface is an immersion: unlike the Roman surface and the cross-cap it never pinches. The amber loops are where it passes through itself, traced by Newton's method.");
    b.note("Bryant–Kusner: the image under inversion of a minimal surface with three flat ends. The area is by adaptive quadrature.");
    b
}

// ------------------------------------------------------------- implicit meshes

/// The surface f = 0 in a box, by marching tetrahedra on cubes of side h.
/// Only cubes where f changes sign are visited; each vertex is moved onto
/// the surface along its edge by a few secant steps. Triangles face toward
/// increasing f.
fn march(f: &dyn Fn(DVec3) -> f64, lo: DVec3, hi: DVec3, h: f64) -> TriMesh {
    let n = ((hi - lo) / h).ceil();
    let (nx, ny, nz) = (n.x.max(1.0) as usize, n.y.max(1.0) as usize, n.z.max(1.0) as usize);
    let (sx, sy) = (nx + 1, ny + 1);
    let idx = |i: usize, j: usize, k: usize| (k * sy + j) * sx + i;
    let at = |id: usize| lo + DVec3::new((id % sx) as f64, ((id / sx) % sy) as f64, (id / (sx * sy)) as f64) * h;
    let mut vals = vec![0.0f64; sx * sy * (nz + 1)];
    for k in 0..=nz {
        for j in 0..=ny {
            for i in 0..=nx {
                vals[idx(i, j, k)] = f(lo + DVec3::new(i as f64, j as f64, k as f64) * h);
            }
        }
    }
    let gh = h * 1e-3;
    let grad = |p: DVec3| DVec3::new(f(p + DVec3::X * gh) - f(p - DVec3::X * gh), f(p + DVec3::Y * gh) - f(p - DVec3::Y * gh), f(p + DVec3::Z * gh) - f(p - DVec3::Z * gh));
    let mut m = TriMesh::new();
    let mut cache: HashMap<u64, u32> = HashMap::new();
    const C: [(usize, usize, usize); 8] = [(0, 0, 0), (1, 0, 0), (1, 1, 0), (0, 1, 0), (0, 0, 1), (1, 0, 1), (1, 1, 1), (0, 1, 1)];
    const T: [[usize; 4]; 6] = [[0, 5, 1, 6], [0, 1, 2, 6], [0, 2, 3, 6], [0, 3, 7, 6], [0, 7, 4, 6], [0, 4, 5, 6]];
    let mut edge = |m: &mut TriMesh, a: usize, b: usize, va: f64, vb: f64| -> u32 {
        let key = (a.min(b) as u64) << 32 | a.max(b) as u64;
        if let Some(&v) = cache.get(&key) {
            return v;
        }
        let (pa, pb) = (at(a), at(b));
        // Illinois secant steps keep the root bracketed.
        let (mut t0, mut t1, mut f0, mut f1) = (0.0, 1.0, va, vb);
        let mut t = f0 / (f0 - f1);
        for _ in 0..4 {
            let ft = f(pa + (pb - pa) * t);
            if ft == 0.0 {
                break;
            }
            if (ft < 0.0) == (f0 < 0.0) {
                t0 = t;
                f0 = ft;
                f1 *= 0.5;
            } else {
                t1 = t;
                f1 = ft;
                f0 *= 0.5;
            }
            t = t0 + (t1 - t0) * f0 / (f0 - f1);
        }
        let p = pa + (pb - pa) * t.clamp(0.0, 1.0);
        let v = m.vertex_n(p, grad(p));
        cache.insert(key, v);
        v
    };
    let push = |m: &mut TriMesh, a: u32, b: u32, c: u32| {
        if a == b || b == c || a == c {
            return;
        }
        let g = m.nrm[a as usize] + m.nrm[b as usize] + m.nrm[c as usize];
        tri_out(m, a, b, c, g);
    };
    for k in 0..nz {
        for j in 0..ny {
            for i in 0..nx {
                let ids = C.map(|(dx, dy, dz)| idx(i + dx, j + dy, k + dz));
                let v = ids.map(|q| vals[q]);
                let neg = v.iter().filter(|&&x| x < 0.0).count();
                if neg == 0 || neg == 8 {
                    continue;
                }
                for tet in T {
                    let (ti, tv) = (tet.map(|q| ids[q]), tet.map(|q| v[q]));
                    let mut ins = [0usize; 4];
                    let mut outs = [0usize; 4];
                    let (mut ni, mut no) = (0, 0);
                    for q in 0..4 {
                        if tv[q] < 0.0 {
                            ins[ni] = q;
                            ni += 1;
                        } else {
                            outs[no] = q;
                            no += 1;
                        }
                    }
                    let mut ev = |m: &mut TriMesh, p: usize, q: usize| edge(m, ti[p], ti[q], tv[p], tv[q]);
                    match ni {
                        1 => {
                            let s = ins[0];
                            let (a, b, c) = (ev(&mut m, s, outs[0]), ev(&mut m, s, outs[1]), ev(&mut m, s, outs[2]));
                            push(&mut m, a, b, c);
                        }
                        3 => {
                            let s = outs[0];
                            let (a, b, c) = (ev(&mut m, s, ins[0]), ev(&mut m, s, ins[1]), ev(&mut m, s, ins[2]));
                            push(&mut m, a, b, c);
                        }
                        2 => {
                            let (p, q, r, s) = (ins[0], ins[1], outs[0], outs[1]);
                            let a = ev(&mut m, p, r);
                            let b = ev(&mut m, p, s);
                            let c = ev(&mut m, q, s);
                            let d = ev(&mut m, q, r);
                            push(&mut m, a, b, c);
                            push(&mut m, a, c, d);
                        }
                        _ => {}
                    }
                }
            }
        }
    }
    m
}

/// Keep the part of a mesh where g ≥ 0, cutting triangles along g = 0.
/// Returns the cut mesh and which of its vertices lie on the cut.
fn clip(m: &TriMesh, g: &dyn Fn(DVec3) -> f64) -> (TriMesh, Vec<bool>) {
    let gv: Vec<f64> = m.pos.iter().map(|p| g(*p)).collect();
    let mut out = TriMesh::new();
    let mut remap: Vec<u32> = vec![u32::MAX; m.pos.len()];
    let mut on_cut: Vec<bool> = Vec::new();
    let mut cuts: HashMap<u64, u32> = HashMap::new();
    let mut keep = |out: &mut TriMesh, on_cut: &mut Vec<bool>, i: u32| -> u32 {
        if remap[i as usize] == u32::MAX {
            remap[i as usize] = out.vertex_n(m.pos[i as usize], m.nrm[i as usize]);
            on_cut.push(false);
        }
        remap[i as usize]
    };
    for t in &m.tri {
        let pos: Vec<usize> = (0..3).filter(|&k| gv[t[k] as usize] >= 0.0).collect();
        match pos.len() {
            0 => continue,
            3 => {
                let a = keep(&mut out, &mut on_cut, t[0]);
                let b = keep(&mut out, &mut on_cut, t[1]);
                let c = keep(&mut out, &mut on_cut, t[2]);
                out.tri(a, b, c);
            }
            n => {
                // Turn the triangle so the odd one out comes first; the order keeps its facing.
                let first = (0..3).find(|&k| (gv[t[k] as usize] >= 0.0) == (n == 1)).unwrap_or(0);
                let r = [t[first], t[(first + 1) % 3], t[(first + 2) % 3]];
                let mut cut = |out: &mut TriMesh, on_cut: &mut Vec<bool>, a: u32, b: u32| -> u32 {
                    let key = (a.min(b) as u64) << 32 | a.max(b) as u64;
                    if let Some(&v) = cuts.get(&key) {
                        return v;
                    }
                    let (pa, pb, ga, gb) = (m.pos[a as usize], m.pos[b as usize], gv[a as usize], gv[b as usize]);
                    let mut s = ga / (ga - gb);
                    for _ in 0..3 {
                        let q = pa + (pb - pa) * s;
                        let gs = g(q);
                        let dg = (g(pa + (pb - pa) * (s + 1e-6)) - gs) / 1e-6;
                        if dg.abs() < 1e-300 {
                            break;
                        }
                        s = (s - gs / dg).clamp(0.0, 1.0);
                    }
                    let v = out.vertex_n(pa + (pb - pa) * s, m.nrm[a as usize] + m.nrm[b as usize]);
                    on_cut.push(true);
                    cuts.insert(key, v);
                    v
                };
                if n == 1 {
                    let p0 = keep(&mut out, &mut on_cut, r[0]);
                    let c1 = cut(&mut out, &mut on_cut, r[0], r[1]);
                    let c2 = cut(&mut out, &mut on_cut, r[0], r[2]);
                    out.tri(p0, c1, c2);
                } else {
                    let c1 = cut(&mut out, &mut on_cut, r[0], r[1]);
                    let p1 = keep(&mut out, &mut on_cut, r[1]);
                    let p2 = keep(&mut out, &mut on_cut, r[2]);
                    let c2 = cut(&mut out, &mut on_cut, r[0], r[2]);
                    out.tri(c1, p1, p2);
                    out.tri(c1, p2, c2);
                }
            }
        }
    }
    (out, on_cut)
}

// ------------------------------------------------------------ double torus

/// The lemniscate of Gerono, y² = x² − x⁴, thickened: (x² − x⁴ − y²)² + z² = ε².
fn dt_f(p: DVec3, eps: f64) -> f64 {
    let g = p.x * p.x - p.x.powi(4) - p.y * p.y;
    g * g + p.z * p.z - eps * eps
}

const DT_K: f64 = 1.6;

/// An integral over the part x ≥ 0 of the level curve g = c, in a variable
/// θ that makes its ends smooth: x = x₂ sin θ (c ≤ 0) or x = m + w sin θ
/// (c > 0). The integrand gets x, J = dx/dθ and s with y = √(x² − x⁴ − c) = J·s
/// exactly: the roots are factored out, so nothing cancels near the ends.
fn dt_level(c: f64, tol: f64, f: &dyn Fn(f64, f64, f64) -> f64) -> f64 {
    if c >= 0.25 {
        return 0.0;
    }
    let r = (1.0 - 4.0 * c).sqrt();
    let x2 = ((1.0 + r) / 2.0).sqrt();
    if c <= 0.0 {
        let n1 = -2.0 * c / (1.0 + r);
        quad(
            &|th: f64| {
                let x = x2 * th.sin();
                f(x, x2 * th.cos(), (x * x + n1).sqrt())
            },
            0.0,
            PI / 2.0,
            tol,
        )
    } else {
        let x1 = (2.0 * c / (1.0 + r)).sqrt();
        let (m, hw) = (0.5 * (x1 + x2), 0.5 * (x2 - x1));
        quad(
            &|th: f64| {
                let x = m + hw * th.sin();
                f(x, hw * th.cos(), ((x + x1) * (x2 + x)).sqrt())
            },
            -PI / 2.0,
            PI / 2.0,
            tol,
        )
    }
}

/// Volume and area of the double torus in its own units, by quadrature.
fn dt_measures(eps: f64) -> (f64, f64) {
    // Volume by slices: at height z the section is |g| ≤ ρ, ρ = √(ε² − z²), of
    // area 4∫(√(a + ρ) − √(a − ρ)) dx over x ≥ 0; z = ε sin ψ takes the root away.
    let half = |c: f64| dt_level(c, 1e-12, &|_, j, s| j * j * s);
    let slab = |psi: f64| {
        let rho = eps * psi.cos();
        4.0 * (half(-rho) - half(rho)) * psi.cos()
    };
    let vol = 2.0 * eps * quad(&slab, 0.0, PI / 2.0, 1e-11);
    // Area: the surface is (x, ±√(a(x) − ε cos φ), ε sin φ), x of either sign.
    // Its area element over dx dφ is √(z'²(4y² + a'²) + ε² sin²φ)/(2y); the
    // 1/y cancels against dx/dθ.
    let strip = |phi: f64| -> f64 {
        let zp = eps * phi.cos();
        let es = eps * phi.sin();
        dt_level(eps * phi.cos(), 1e-10, &|x, j, s| {
            let y2 = (j * s).powi(2);
            let da = 2.0 * x - 4.0 * x.powi(3);
            (zp * zp * (4.0 * y2 + da * da) + es * es).sqrt() / (2.0 * s)
        })
    };
    // The level through the crossing (φ = π/2) gives a logarithmic peak: split there.
    let area = 8.0 * (quad(&strip, 0.0, PI / 2.0, 1e-9) + quad(&strip, PI / 2.0, PI, 1e-9));
    (vol, area)
}

fn double_torus(p: &P) -> Built {
    let eps = p.f("eps");
    let mut b = Built::new(Kind::Space);
    let xm = ((1.0 + (1.0 + 4.0 * eps).sqrt()) / 2.0).sqrt() + 0.04;
    let ym = (0.25 + eps).sqrt() + 0.04;
    let zm = eps + 0.04;
    // A box offset by an irrational amount so no grid point lands on the surface.
    let off = DVec3::new(0.001_234_5, 0.000_987_6, 0.000_456_7);
    let mut m = march(&|q| dt_f(q, eps), DVec3::new(-xm, -ym, -zm) + off, DVec3::new(xm, ym, zm), 0.025);
    m.scale(DT_K);
    for n in &mut m.nrm {
        *n = n.normalize_or_zero();
    }
    let topo = topology(&m.tri);
    b.mesh = m;
    b.solid = true;
    let (vol, area) = dt_measures(eps);
    let genus = (2 - topo.chi()) / 2;
    b.fact(Fact::text("Equation", &format!("(x² − x⁴ − y²)² + z² = ε², ε = {eps}, drawn ×{DT_K}")));
    b.fact(Fact::count("Euler characteristic V − E + F", topo.chi()));
    b.fact(Fact::count("Genus (holes)", genus).exact("(2 − χ)/2"));
    b.fact(Fact::text("Closed", if topo.boundary_edges == 0 { "Yes — no edge (checked on the mesh)" } else { "No" }));
    b.fact(Fact::text("Orientable", &format!("{} (checked on the mesh)", yes_no(topo.orientable))));
    b.fact(Fact::vol("Volume", vol * DT_K.powi(3)));
    b.fact(Fact::area("Surface area", area * DT_K.powi(2)));
    b.note("The surface is the boundary of the region within ε of the figure-eight y² = x² − x⁴, measured by the polynomial g = x² − x⁴ − y².");
    b.note("Volume: horizontal slices integrated by adaptive quadrature. Area: quadrature over the exact parametrization (x, √(x² − x⁴ − ε cos φ), ε sin φ). Neither comes from the mesh.");
    b
}

// ------------------------------------------------------------ knots and links

/// A closed curve on t ∈ [0, 2π] and its derivative.
type Curve = (Box<dyn Fn(f64) -> DVec3>, Box<dyn Fn(f64) -> DVec3>);

/// The Gauss linking integral (1/4π) ∮∮ (a − b)·(da × db)/|a − b|³.
fn gauss_link(a: &Curve, b: &Curve) -> f64 {
    let inner = |s: f64| {
        let (p, dp) = ((a.0)(s), (a.1)(s));
        quad(
            &|t| {
                let r = p - (b.0)(t);
                r.dot(dp.cross((b.1)(t))) / r.length().powi(3)
            },
            0.0,
            TAU,
            1e-11,
        )
    };
    quad(&inner, 0.0, TAU, 1e-10) / (4.0 * PI)
}

/// What the tube check found.
struct TubeCheck {
    lengths: Vec<f64>,
    kmax: f64,
    clearance: f64,
    ok: bool,
    /// Samples per strand used for drawing.
    drawn: Vec<Vec<DVec3>>,
}

/// Tubes of radius r round closed curves, with the check that makes
/// πr²L and 2πrL exact: curvature below 1/r, and strands that are not
/// neighbours along the curve keep more than 2r apart.
fn tubes(b: &mut Built, strands: &[Curve], r: f64) -> TubeCheck {
    let mut lengths = Vec::new();
    let mut drawn = Vec::new();
    let mut kmax: f64 = 0.0;
    for s in strands {
        let len = kit::arc_length(|t| (s.1)(t), 0.0, TAU);
        lengths.push(len);
        let n = ((len / 0.02) as usize).clamp(240, 1400);
        let pts: Vec<DVec3> = (0..n).map(|i| (s.0)(TAU * i as f64 / n as f64)).collect();
        kit::tube(&mut b.mesh, &pts, true, r, 20);
        drawn.push(pts);
        for i in 0..2000 {
            let t = TAU * i as f64 / 2000.0;
            let d1 = (s.1)(t);
            let d2 = d5(&|x| (s.1)(x), t, 1e-4);
            kmax = kmax.max(d1.cross(d2).length() / d1.length().powi(3));
        }
    }
    // Arc-length positions of evenly spaced samples, for the clearance check.
    let samples: Vec<(Vec<DVec3>, Vec<f64>, f64)> = strands
        .iter()
        .map(|s| {
            let n = 900;
            let pts: Vec<DVec3> = (0..n).map(|i| (s.0)(TAU * i as f64 / n as f64)).collect();
            let mut acc = vec![0.0; n];
            for i in 1..n {
                acc[i] = acc[i - 1] + (pts[i] - pts[i - 1]).length();
            }
            let total = acc[n - 1] + (pts[0] - pts[n - 1]).length();
            (pts, acc, total)
        })
        .collect();
    let mut clearance = f64::INFINITY;
    for (i, (pa, sa, la)) in samples.iter().enumerate() {
        for (j, (pb, sb, _)) in samples.iter().enumerate().skip(i) {
            for (x, p) in pa.iter().enumerate() {
                for (y, q) in pb.iter().enumerate() {
                    if i == j {
                        if y <= x {
                            continue;
                        }
                        let d = (sb[y] - sa[x]).abs();
                        if d.min(la - d) <= PI * r {
                            continue;
                        }
                    }
                    clearance = clearance.min((*p - *q).length());
                }
            }
        }
    }
    let ok = kmax * r < 1.0 && clearance > 2.0 * r;
    TubeCheck { lengths, kmax, clearance, ok, drawn }
}

/// The facts every tube shares: length, radius, the check, volume and area.
fn tube_facts(b: &mut Built, c: &TubeCheck, r: f64) {
    let total: f64 = c.lengths.iter().sum();
    if c.lengths.len() == 1 {
        b.fact(Fact::len("Length of the core curve", total));
    } else {
        for (i, l) in c.lengths.iter().enumerate() {
            b.fact(Fact::len(&format!("Length of loop {}", i + 1), *l));
        }
    }
    b.fact(Fact::len("Tube radius", r));
    b.fact(Fact::num("Largest curvature × radius", c.kmax * r));
    b.fact(Fact::len("Closest approach of distant strands", c.clearance));
    b.solid = true;
    if c.ok {
        b.fact(Fact::vol("Tube volume", PI * r * r * total).exact("πr²L"));
        b.fact(Fact::area("Tube surface area", TAU * r * total).exact("2πrL"));
        b.note("The tube does not touch itself (curvature × radius < 1 and distant strands more than 2r apart), so πr²L and 2πrL are exact. L is by adaptive quadrature.");
    } else {
        b.note("At this radius the tube runs into itself, so πr²L and 2πrL would overcount; no volume is given.");
    }
}

/// Crossings in the view from above: segment pairs that cross in x and y.
fn crossings_from_above(strands: &[Vec<DVec3>]) -> usize {
    let segs: Vec<(DVec2, DVec2, usize, usize, usize)> = strands
        .iter()
        .enumerate()
        .flat_map(|(si, s)| (0..s.len()).map(move |i| (s[i].truncate(), s[(i + 1) % s.len()].truncate(), si, i, s.len())))
        .collect();
    let mut count = 0;
    for a in 0..segs.len() {
        for b in a + 1..segs.len() {
            let (p1, p2, sa, ia, na) = segs[a];
            let (q1, q2, sb, ib, _) = segs[b];
            if sa == sb && (ib == (ia + 1) % na || ia == (ib + 1) % na) {
                continue;
            }
            let d1 = (p2 - p1).perp_dot(q1 - p1);
            let d2 = (p2 - p1).perp_dot(q2 - p1);
            let d3 = (q2 - q1).perp_dot(p1 - q1);
            let d4 = (q2 - q1).perp_dot(p2 - q1);
            if d1 * d2 < 0.0 && d3 * d4 < 0.0 {
                count += 1;
            }
        }
    }
    count
}

/// ∫ κ ds: more than 4π for every knot (Fáry–Milnor).
fn total_curvature(c: &Curve) -> f64 {
    quad(
        &|t| {
            let d1 = (c.1)(t);
            let d2 = d5(&|x| (c.1)(x), t, 1e-4);
            d1.cross(d2).length() / d1.length_squared()
        },
        0.0,
        TAU,
        1e-10,
    )
}

const TREFOIL_K: f64 = 0.55;

fn trefoil_curve() -> Curve {
    let k = TREFOIL_K;
    (
        Box::new(move |t: f64| k * DVec3::new(t.sin() + 2.0 * (2.0 * t).sin(), t.cos() - 2.0 * (2.0 * t).cos(), -(3.0 * t).sin())),
        Box::new(move |t: f64| k * DVec3::new(t.cos() + 4.0 * (2.0 * t).cos(), -t.sin() + 4.0 * (2.0 * t).sin(), -3.0 * (3.0 * t).cos())),
    )
}

fn trefoil(p: &P) -> Built {
    let r = p.f("r");
    let mut b = Built::new(Kind::Space);
    let c = trefoil_curve();
    let chk = tubes(&mut b, std::slice::from_ref(&c), r);
    let tc = total_curvature(&c);
    b.fact(Fact::text("Knot", "Trefoil, 3₁ — the torus knot T(2, 3)"));
    b.fact(Fact::count("Crossing number", 3));
    b.fact(Fact::count("Crossings seen from above", crossings_from_above(&chk.drawn) as i64));
    b.fact(Fact::text("Parametrization", "(sin t + 2 sin 2t, cos t − 2 cos 2t, −sin 3t) × 0.55"));
    b.fact(Fact::num("Total curvature ∫κ ds (radians)", tc));
    b.fact(Fact::count("Genus", 1));
    b.fact(Fact::count("Unknotting number", 1));
    b.fact(Fact::text("Mirror image", "Different — the trefoil is chiral"));
    tube_facts(&mut b, &chk, r);
    b.note("Total curvature is more than 4π ≈ 12.566, as it must be for every knot (Fáry–Milnor); it is computed by quadrature.");
    b
}

const FIG8K_K: f64 = 0.6;

fn figure_eight_curve() -> Curve {
    let k = FIG8K_K;
    (
        Box::new(move |t: f64| {
            let r = 2.0 + (2.0 * t).cos();
            k * DVec3::new(r * (3.0 * t).cos(), r * (3.0 * t).sin(), (4.0 * t).sin())
        }),
        Box::new(move |t: f64| {
            let r = 2.0 + (2.0 * t).cos();
            let dr = -2.0 * (2.0 * t).sin();
            k * DVec3::new(dr * (3.0 * t).cos() - 3.0 * r * (3.0 * t).sin(), dr * (3.0 * t).sin() + 3.0 * r * (3.0 * t).cos(), 4.0 * (4.0 * t).cos())
        }),
    )
}

fn figure_eight(p: &P) -> Built {
    let r = p.f("r");
    let mut b = Built::new(Kind::Space);
    let c = figure_eight_curve();
    let chk = tubes(&mut b, std::slice::from_ref(&c), r);
    let tc = total_curvature(&c);
    b.fact(Fact::text("Knot", "Figure-eight, 4₁"));
    b.fact(Fact::count("Crossing number", 4));
    b.fact(Fact::count("Crossings seen from above", crossings_from_above(&chk.drawn) as i64));
    b.fact(Fact::text("Parametrization", "((2 + cos 2t) cos 3t, (2 + cos 2t) sin 3t, sin 4t) × 0.6"));
    b.fact(Fact::num("Total curvature ∫κ ds (radians)", tc));
    b.fact(Fact::count("Genus", 1));
    b.fact(Fact::count("Unknotting number", 1));
    b.fact(Fact::text("Mirror image", "The same — the figure-eight knot is amphichiral"));
    tube_facts(&mut b, &chk, r);
    b.note("This drawing has more crossings than the knot needs; the crossing number 4 is the least over all drawings.");
    b
}

fn gcd(a: i64, b: i64) -> i64 {
    if b == 0 {
        a.abs()
    } else {
        gcd(b, a % b)
    }
}

const TK_R: f64 = 1.2;
const TK_A: f64 = 0.55;

/// Component n of the torus link T(p, q): q α − p β = 2πn on the torus.
fn torus_component(p: i64, q: i64, n: i64) -> Curve {
    let d = gcd(p, q).max(1);
    let (pp, qq) = ((p / d) as f64, (q / d) as f64);
    let shift = TAU * n as f64 / q as f64;
    (
        Box::new(move |t: f64| {
            let (al, be) = (pp * t + shift, qq * t);
            let rr = TK_R + TK_A * be.cos();
            DVec3::new(rr * al.cos(), rr * al.sin(), TK_A * be.sin())
        }),
        Box::new(move |t: f64| {
            let (al, be) = (pp * t + shift, qq * t);
            let rr = TK_R + TK_A * be.cos();
            let drr = -TK_A * qq * be.sin();
            DVec3::new(drr * al.cos() - rr * pp * al.sin(), drr * al.sin() + rr * pp * al.cos(), TK_A * qq * be.cos())
        }),
    )
}

fn torus_knot_name(p: i64, q: i64) -> String {
    let (a, b) = (p.min(q), p.max(q));
    let name = match (a, b) {
        (_, _) if a <= 1 => "the unknot",
        (2, 3) => "the trefoil, 3₁",
        (2, 5) => "the cinquefoil, 5₁",
        (2, 7) => "the septafoil, 7₁",
        (2, 9) => "9₁",
        (3, 4) => "8₁₉",
        (3, 5) => "10₁₂₄",
        _ => "",
    };
    if name.is_empty() {
        format!("T({p}, {q})")
    } else {
        format!("T({p}, {q}): {name}")
    }
}

fn torus_knot(par: &P) -> Built {
    let (p, q) = (par.i("p").max(1), par.i("q").max(1));
    let r = par.f("r");
    let d = gcd(p, q);
    let mut b = Built::new(Kind::Space);
    let strands: Vec<Curve> = (0..d).map(|n| torus_component(p, q, n)).collect();
    let chk = tubes(&mut b, &strands, r);
    b.lines.push(kit::faint((0..200).map(|i| { let a = TAU * i as f64 / 200.0; DVec3::new(TK_R * a.cos(), TK_R * a.sin(), 0.0) }).collect(), true));
    if d == 1 {
        b.fact(Fact::text("Knot", &torus_knot_name(p, q)));
        let cn = if p.min(q) <= 1 { 0 } else { (p * (q - 1)).min(q * (p - 1)) };
        b.fact(Fact::count("Crossing number", cn).exact("min(p(q − 1), q(p − 1))"));
        b.fact(Fact::count("Genus", (p - 1) * (q - 1) / 2).exact("(p − 1)(q − 1)/2"));
        b.fact(Fact::text("Same knot as", &format!("T({q}, {p}) — p and q can be swapped")));
    } else {
        let (pp, qq) = (p / d, q / d);
        b.fact(Fact::text("Link", &format!("Torus link of {d} loops, each {}", torus_knot_name(pp, qq))));
        let mut all = Vec::new();
        for i in 0..strands.len() {
            for j in i + 1..strands.len() {
                all.push(gauss_link(&strands[i], &strands[j]));
            }
        }
        let shown: Vec<String> = all.iter().map(|x| match whole(*x) { Some(n) => n.abs().to_string(), None => format!("{x:.6}") }).collect();
        let first = all.first().copied().unwrap_or(0.0);
        match (whole(first), all.iter().all(|x| (x - first).abs() < 1e-6)) {
            (Some(n), true) => b.fact(Fact::count("Linking number of each pair", n.abs()).exact("pq/d²")),
            _ => b.fact(Fact::text("Linking numbers of the pairs", &shown.join(", "))),
        };
        b.note("Linking numbers are Gauss integrals evaluated by quadrature and rounded only when within 1e-6 of a whole number.");
    }
    b.fact(Fact::text("Curve", &format!("winds {p} times round the axis and {q} times through the hole of a torus with radii {TK_R} and {TK_A}")));
    tube_facts(&mut b, &chk, r);
    b
}

const HOPF_K: f64 = 1.2;

fn hopf_curves() -> [Curve; 2] {
    let k = HOPF_K;
    [
        (Box::new(move |t: f64| k * DVec3::new(t.cos() - 0.5, t.sin(), 0.0)), Box::new(move |t: f64| k * DVec3::new(-t.sin(), t.cos(), 0.0))),
        (Box::new(move |t: f64| k * DVec3::new(0.5 + t.cos(), 0.0, t.sin())), Box::new(move |t: f64| k * DVec3::new(-t.sin(), 0.0, t.cos()))),
    ]
}

fn hopf(p: &P) -> Built {
    let r = p.f("r");
    let mut b = Built::new(Kind::Space);
    let c = hopf_curves();
    let chk = tubes(&mut b, &c, r);
    let lk = gauss_link(&c[0], &c[1]);
    b.fact(Fact::count("Loops", 2));
    match whole(lk) {
        Some(n) => b.fact(Fact::count("Linking number", n)),
        None => b.fact(Fact::num("Linking number", lk)),
    };
    b.fact(Fact::count("Crossing number", 2));
    b.fact(Fact::text("Each loop", "An unknotted round circle of radius 1.2, through the centre of the other"));
    tube_facts(&mut b, &chk, r);
    b.note(&format!("The linking number is the Gauss integral (1/4π)∮∮(a − b)·(da × db)/|a − b|³, evaluated by quadrature: {lk:.9}. Its sign depends on the directions chosen."));
    b
}

const BORR_A: f64 = 1.6;
const BORR_B: f64 = 0.8;

fn borromean_curves() -> [Curve; 3] {
    let (a, c) = (BORR_A, BORR_B);
    [
        (Box::new(move |t: f64| DVec3::new(a * t.cos(), c * t.sin(), 0.0)), Box::new(move |t: f64| DVec3::new(-a * t.sin(), c * t.cos(), 0.0))),
        (Box::new(move |t: f64| DVec3::new(0.0, a * t.cos(), c * t.sin())), Box::new(move |t: f64| DVec3::new(0.0, -a * t.sin(), c * t.cos()))),
        (Box::new(move |t: f64| DVec3::new(c * t.sin(), 0.0, a * t.cos())), Box::new(move |t: f64| DVec3::new(c * t.cos(), 0.0, -a * t.sin()))),
    ]
}

fn borromean(p: &P) -> Built {
    let r = p.f("r");
    let mut b = Built::new(Kind::Space);
    let c = borromean_curves();
    let chk = tubes(&mut b, &c, r);
    let pairs = [(0, 1), (1, 2), (0, 2)];
    let lks: Vec<f64> = pairs.iter().map(|&(i, j)| gauss_link(&c[i], &c[j])).collect();
    b.fact(Fact::count("Loops", 3));
    for ((i, j), lk) in pairs.iter().zip(&lks) {
        let label = format!("Linking number of loops {} and {}", i + 1, j + 1);
        match whole(*lk) {
            Some(n) => b.fact(Fact::count(&label, n.abs())),
            None => b.fact(Fact::num(&label, *lk)),
        };
    }
    b.fact(Fact::count("Crossing number", 6));
    b.fact(Fact::text("Linked as a whole", "Yes — every pair has linking number 0, yet the three cannot be separated (Milnor's triple linking number is ±1, a known invariant not computed here)"));
    b.fact(Fact::text("Loops", "Ellipses with semi-axes 1.6 and 0.8 in the three coordinate planes"));
    b.fact(Fact::len("Length of each ellipse", chk.lengths[0]).exact("4a·E(√3/2), a = 1.6"));
    tube_facts(&mut b, &chk, r);
    b.note("Three round circles cannot make the Borromean rings (Freedman and Skora, 1987); ellipses can.");
    b.note("Linking numbers are Gauss integrals evaluated by quadrature; each comes out 0 to within 1e-9.");
    b
}

// ---------------------------------------------------------- Seifert surface

const SF_BOX: f64 = 3.4;
const SF_K: f64 = 0.68;

/// One page of the Milnor fibration of c·z^a + w^b on the unit 3-sphere,
/// seen in space through stereographic projection from (0, i).
struct Page {
    a: u32,
    b: u32,
    c: f64,
    rot: Cx,
}

impl Page {
    fn new(a: u32, b: u32, theta: f64) -> Page {
        // c puts the knot on the Clifford torus |z| = |w| = 1/√2.
        let c = std::f64::consts::FRAC_1_SQRT_2.powi(b as i32 - a as i32);
        // Page angle 0 is the page opposite the one through the point at infinity.
        let through_inf = b as f64 * PI / 2.0;
        Page { a, b, c, rot: Cx::polar(1.0, -(through_inf + PI + theta)) }
    }
    fn f(&self, p: DVec3) -> Cx {
        let r2 = p.length_squared();
        let d = 1.0 + r2;
        let z = Cx::new(2.0 * p.x / d, 2.0 * p.y / d);
        let w = Cx::new(2.0 * p.z / d, (r2 - 1.0) / d);
        (z.powi(self.a).scale(self.c) + w.powi(self.b)) * self.rot
    }
    /// The knot (or link), component n: a α − b β = π + 2πn on the torus.
    fn knot(&self, n: u32, t: f64) -> DVec3 {
        let d = gcd(self.a as i64, self.b as i64) as f64;
        let r = std::f64::consts::FRAC_1_SQRT_2;
        let be = self.a as f64 / d * t;
        let al = self.b as f64 / d * t + (PI + TAU * n as f64) / self.a as f64;
        let (z, w) = (Cx::polar(r, al), Cx::polar(r, be));
        DVec3::new(z.re, z.im, w.re) / (1.0 - w.im)
    }
    /// The page as triangles, in its own units, and whether it reached the box.
    fn mesh(&self, h: f64) -> (TriMesh, Vec<bool>, bool) {
        let off = DVec3::new(0.000_731, 0.000_419, 0.000_293);
        let raw = march(&|q| self.f(q).im, DVec3::splat(-SF_BOX) + off, DVec3::splat(SF_BOX), h);
        let (mut m, on_cut) = clip(&raw, &|q| self.f(q).re);
        // Move the cut onto the knot itself: Gauss–Newton on (Im, Re) = 0.
        for (i, &c) in on_cut.iter().enumerate() {
            if !c {
                continue;
            }
            let mut q = m.pos[i];
            for _ in 0..6 {
                let v = self.f(q);
                let e = 1e-6;
                let gx = (self.f(q + DVec3::X * e) - self.f(q - DVec3::X * e)).scale(0.5 / e);
                let gy = (self.f(q + DVec3::Y * e) - self.f(q - DVec3::Y * e)).scale(0.5 / e);
                let gz = (self.f(q + DVec3::Z * e) - self.f(q - DVec3::Z * e)).scale(0.5 / e);
                let (gi, gr) = (DVec3::new(gx.im, gy.im, gz.im), DVec3::new(gx.re, gy.re, gz.re));
                let (a11, a12, a22) = (gi.dot(gi), gi.dot(gr), gr.dot(gr));
                let det = a11 * a22 - a12 * a12;
                if det.abs() < 1e-300 {
                    break;
                }
                let y1 = (a22 * v.im - a12 * v.re) / det;
                let y2 = (a11 * v.re - a12 * v.im) / det;
                q -= gi * y1 + gr * y2;
            }
            m.pos[i] = q;
        }
        let reach = m.pos.iter().any(|q| q.abs().max_element() > SF_BOX - 1.5 * h);
        (m, on_cut, reach)
    }
}

fn seifert(par: &P) -> Built {
    let (p, q) = (par.i("p").max(2) as u32, par.i("q").max(2) as u32);
    let theta = par.f("theta").to_radians();
    // Put an odd power on w where possible, so the page through the centre
    // and the page through infinity are different pages.
    let (a, bb) = if q % 2 == 0 && p % 2 == 1 { (q, p) } else { (p, q) };
    let page = Page::new(a, bb, theta);
    let h = 0.09;
    let (m, _, reach) = page.mesh(h);
    let d = gcd(p as i64, q as i64);
    let mu = ((p - 1) * (q - 1)) as i64;
    let mut b = Built::new(Kind::Space);
    let topo = if reach { topology(&Page::new(a, bb, 0.0).mesh(h).0.tri) } else { topology(&m.tri) };
    let mut mesh = m;
    mesh.scale(SF_K);
    b.mesh = mesh;
    b.solid = false;
    for n in 0..d as u32 {
        let pts: Vec<DVec3> = (0..720).map(|i| SF_K * page.knot(n, TAU * i as f64 / 720.0)).collect();
        b.lines.push(kit::accent(pts, true));
    }
    let genus = (2 - topo.chi() - topo.loops as i64) / 2;
    let what = if d == 1 { torus_knot_name(p as i64, q as i64) } else { format!("the torus link T({p}, {q}) of {d} loops") };
    b.fact(Fact::text("Edge", &what));
    b.fact(Fact::text("Fibration", &format!("Pages arg(c·z^{a} + w^{bb}) = θ of the unit 3-sphere in C², projected stereographically")));
    b.fact(Fact::count("Euler characteristic V − E + F", topo.chi()).exact("1 − (p − 1)(q − 1)"));
    b.fact(Fact::count("Boundary curves", topo.loops as i64).exact("gcd(p, q)"));
    b.fact(Fact::count("Genus", genus).exact(if d == 1 { "(p − 1)(q − 1)/2" } else { "(2 − χ − boundary curves)/2" }));
    b.fact(Fact::text("Orientable", &format!("{} (checked on the mesh)", yes_no(topo.orientable))));
    b.fact(Fact::count("Milnor number μ", mu).exact("(p − 1)(q − 1)"));
    b.fact(Fact::deg("Page angle θ", theta));
    if reach {
        b.note("This page runs out toward the point at infinity, so only the part inside the view is drawn; the counts above are taken on the page θ = 0; every page has the same topology.");
    }
    b.note("Every page is a Seifert surface for the same knot. As θ goes once round, the pages sweep out all of space except the knot, turning like the pages of a book whose spine is the knot.");
    b.note("The page is the zero set of Im(e^{−iθ} f) where Re(e^{−iθ} f) > 0, cut exactly along the knot; χ, the boundary and orientability are counted on its triangles.");
    b
}

// -------------------------------------------------- Alexander horned sphere

const HS_S: f64 = 1.0 / 3.0;
const HS_G: f64 = PI / 4.0;
const HS_TAU: f64 = 0.16;
const HS_KTIP: f64 = 0.25;
const HS_BETA: f64 = PI / 4.0;
/// Fraction of the window below which a horn pair is too small to see.
const HS_SCREEN: f64 = 1500.0;

/// The shape of one horn pair in units of its radius: a circle opened by a
/// gap of half-angle g, whose ends bend round hooks of radius b so the two
/// tips face each other head on. b is chosen so the next pair hangs as a
/// Hopf link, each new ring's gap at the centre of the other.
#[derive(Clone, Copy, Debug)]
struct Horn {
    b: f64,
    xt: f64,
    yt: f64,
    /// Arc length from the base to a tip.
    lh: f64,
}

fn horn() -> Horn {
    let (s, g) = (HS_S, HS_G);
    let b = (2.0 * g.sin() - s * (2.0 + g.cos())) / (2.0 * g.sin() + s * (1.0 - g.cos()));
    Horn { b, xt: g.cos() + b * (1.0 - g.cos()), yt: (1.0 - b) * g.sin(), lh: (PI - g) + b * g }
}

/// Tube radius along the pair (σ = 0 at the base, ±1 at the tips), per unit ρ.
fn hs_rad(sig: f64) -> f64 {
    let a = sig.abs().min(1.0);
    HS_TAU * (1.0 - (1.0 - HS_KTIP) * a * a * (3.0 - 2.0 * a))
}

#[derive(Clone, Copy, Debug)]
struct Clamp {
    c: DVec3,
    e1: DVec3,
    e2: DVec3,
    n: DVec3,
    rho: f64,
}

impl Clamp {
    /// Centre line in the pair's plane: point, outward normal, d/dσ direction.
    fn path(&self, sig: f64, hs: &Horn) -> (DVec2, DVec2, DVec2) {
        let arc = sig.abs().min(1.0) * hs.lh;
        let g = HS_G;
        let (p, nu, t) = if arc <= PI - g {
            let ph = PI - arc;
            let (s, c) = ph.sin_cos();
            (DVec2::new(c, s), DVec2::new(c, s), DVec2::new(s, -c))
        } else {
            let a = g - (arc - (PI - g)) / hs.b;
            let (s, c) = a.sin_cos();
            let hc = (1.0 - hs.b) * DVec2::new(g.cos(), g.sin());
            (hc + hs.b * DVec2::new(c, s), DVec2::new(c, s), DVec2::new(s, -c))
        };
        if sig >= 0.0 {
            (p, nu, t)
        } else {
            let m = |v: DVec2| DVec2::new(v.x, -v.y);
            (m(p), m(nu), -m(t))
        }
    }
    fn lift(&self, v: DVec2) -> DVec3 {
        v.x * self.e1 + v.y * self.e2
    }
    fn axis(&self, sig: f64, hs: &Horn) -> (DVec3, DVec3, DVec3) {
        let (p, nu, t) = self.path(sig, hs);
        (self.c + self.rho * self.lift(p), self.lift(nu), self.lift(t).normalize())
    }
    /// A point of the tube and its outward normal.
    fn surf(&self, sig: f64, psi: f64, hs: &Horn) -> (DVec3, DVec3) {
        let (p, nu, _) = self.axis(sig, hs);
        let out = psi.cos() * nu + psi.sin() * self.n;
        (p + self.rho * hs_rad(sig) * out, out)
    }
    /// Negative inside the tube near the base, positive outside.
    fn inside(&self, q: DVec3, hs: &Horn) -> f64 {
        let d = (q - self.c) / self.rho;
        let (x, y, h) = (d.dot(self.e1), d.dot(self.e2), d.dot(self.n));
        let rxy = (x * x + y * y).sqrt();
        let sig = (PI - y.atan2(x).abs()) / hs.lh;
        (rxy - 1.0).powi(2) + h * h - hs_rad(sig).powi(2)
    }
    /// (σ, ψ) of a point on the tube near the base.
    fn param_of(&self, q: DVec3, hs: &Horn) -> (f64, f64) {
        let d = (q - self.c) / self.rho;
        let (x, y, h) = (d.dot(self.e1), d.dot(self.e2), d.dot(self.n));
        let rxy = (x * x + y * y).sqrt();
        let sig = y.signum() * (PI - y.atan2(x).abs()) / hs.lh;
        (sig, h.atan2(rxy - 1.0))
    }
    fn child(&self, k: usize, hs: &Horn) -> Clamp {
        let sg = if k == 0 { 1.0 } else { -1.0 };
        let tip = self.c + self.rho * (hs.xt * self.e1 + sg * hs.yt * self.e2);
        let e1 = -sg * self.e2;
        // The pair is symmetric under a half-turn about e1, which swaps the
        // two children; tilting by 45° each way puts them at right angles.
        let e2 = HS_BETA.cos() * self.e1 + sg * HS_BETA.sin() * self.n;
        Clamp { c: tip + HS_S * self.rho * e1, e1, e2, n: e1.cross(e2), rho: HS_S * self.rho }
    }
    /// Distance from q to the centre line: the opened circle and its two hooks.
    fn dist(&self, q: DVec3, hs: &Horn) -> f64 {
        let d = (q - self.c) / self.rho;
        let (x, y, h) = (d.dot(self.e1), d.dot(self.e2), d.dot(self.n));
        let g = HS_G;
        let to_pt = |px: f64, py: f64| ((x - px).powi(2) + (y - py).powi(2) + h * h).sqrt();
        // A circle arc of radius r about (cx, cy), angles where `on(angle)` holds.
        let arc = |cx: f64, cy: f64, r: f64, on: &dyn Fn(f64) -> bool| -> f64 {
            let (px, py) = (x - cx, y - cy);
            if on(py.atan2(px)) {
                (((px * px + py * py).sqrt() - r).powi(2) + h * h).sqrt()
            } else {
                f64::INFINITY
            }
        };
        let hc = (1.0 - hs.b) * DVec2::new(g.cos(), g.sin());
        let main = arc(0.0, 0.0, 1.0, &|a| a.abs() >= g);
        let hook1 = arc(hc.x, hc.y, hs.b, &|a| (0.0..=g).contains(&a));
        let hook2 = arc(hc.x, -hc.y, hs.b, &|a| (-g..=0.0).contains(&a));
        let ends = to_pt(g.cos(), g.sin()).min(to_pt(g.cos(), -g.sin())).min(to_pt(hs.xt, hs.yt)).min(to_pt(hs.xt, -hs.yt));
        self.rho * main.min(hook1).min(hook2).min(ends)
    }
    /// Centre of the gap, where the next pair hangs.
    fn gap(&self, hs: &Horn) -> DVec3 {
        self.c + self.rho * hs.xt * self.e1
    }
}

struct HsNode {
    cl: Clamp,
    level: u32,
    parent: Option<usize>,
    side: usize,
}

/// Where the root pair sits, and the ball and stem it grows from.
const HS_ZC: f64 = 0.55;
const HS_BALL_Z: f64 = -1.6;
const HS_BALL_R: f64 = 0.75;
const HS_STEM_R: f64 = 0.12;
const HS_C0: DVec3 = DVec3::new(0.0, 0.0, -0.3);
const HS_R0: f64 = 2.15;
const HS_VIEW: f64 = 0.8;

fn hs_root() -> Clamp {
    Clamp { c: DVec3::new(0.0, 0.0, HS_ZC), e1: DVec3::Z, e2: DVec3::Y, n: DVec3::Z.cross(DVec3::Y), rho: 1.0 }
}

/// The point the zoom closes in on: the limit of the gaps along the chosen path.
fn hs_focus(follow: usize, hs: &Horn) -> DVec3 {
    let mut cl = hs_root();
    for level in 0..64 {
        cl = cl.child(hs_side(follow, level), hs);
    }
    cl.gap(hs)
}

fn hs_side(follow: usize, level: u32) -> usize {
    match follow {
        0 => 0,
        1 => 1,
        2 => (level % 2) as usize,
        _ => 1 - (level % 2) as usize,
    }
}

/// Sides and segments for a pair whose radius is `f` of the window.
fn hs_lod(f: f64) -> (usize, usize) {
    // About a pixel per segment at every size; a pair larger than the
    // window gets more segments so the part in view stays smooth.
    if f > 0.4 {
        (32, (160.0 * f.max(1.0)).min(480.0) as usize)
    } else if f > 0.15 {
        (24, 96)
    } else if f > 0.05 {
        (16, 56)
    } else if f > 0.015 {
        (12, 32)
    } else if f > 0.005 {
        (8, 20)
    } else {
        (6, 10)
    }
}

/// Where an incoming tube enters a pair at its base: for each angle round
/// the incoming tube, bisect along it for the point on the pair's surface.
/// The loop's vertices are shared by both tubes, so the join is watertight.
fn hs_joint(m: &mut TriMesh, incoming: &dyn Fn(f64, f64) -> DVec3, s_out: f64, s_in: f64, target: &Clamp, hs: &Horn, k: usize) -> (Vec<f64>, Vec<u32>) {
    let mut sig = Vec::with_capacity(k);
    let mut ids = Vec::with_capacity(k);
    for j in 0..k {
        let psi = TAU * j as f64 / k as f64;
        let (mut a, mut b) = (s_out, s_in);
        for _ in 0..60 {
            let mid = 0.5 * (a + b);
            if target.inside(incoming(mid, psi), hs) > 0.0 {
                a = mid;
            } else {
                b = mid;
            }
        }
        let s = 0.5 * (a + b);
        sig.push(s);
        ids.push(m.vertex(incoming(s, psi)));
    }
    (sig, ids)
}

enum HsEnd {
    Cap,
    Joint(Vec<f64>, Vec<u32>),
}

/// One horn pair as a closed tube: tips capped or joined to the next pair,
/// and at the base an opening where the previous tip comes in.
fn hs_tube(m: &mut TriMesh, cl: &Clamp, hs: &Horn, k: usize, nseg: usize, hi: &HsEnd, lo: &HsEnd, hole: Option<&[u32]>) {
    let dz = 2.0 / nseg as f64;
    let reg_end = |e: &HsEnd, sgn: f64| -> f64 {
        match e {
            HsEnd::Cap => sgn,
            HsEnd::Joint(s, _) => {
                let near = s.iter().map(|x| x.abs()).fold(f64::INFINITY, f64::min);
                sgn * (near - 0.6 * (1.0 - near) - 0.004)
            }
        }
    };
    let (s_lo, s_hi) = (reg_end(lo, -1.0), reg_end(hi, 1.0));
    let count = ((s_hi - s_lo) / dz).ceil().max(2.0) as usize;
    let mut rows: Vec<f64> = (0..=count).map(|i| s_lo + (s_hi - s_lo) * i as f64 / count as f64).collect();
    // A finer band of rows round the base, where the opening is cut.
    let sp = 0.092;
    let jp = ((75f64.to_radians() / (TAU / k as f64)).ceil() as usize).max(1);
    if hole.is_some() {
        let gap = sp + 0.4 * dz;
        rows.retain(|s| s.abs() > gap);
        rows.extend([-sp, -sp / 2.0, 0.0, sp / 2.0, sp]);
        rows.sort_by(|a, b| a.total_cmp(b));
    }
    let nr = rows.len();
    let base = m.pos.len() as u32;
    for &s in &rows {
        for j in 0..k {
            let (p, out) = cl.surf(s, TAU * j as f64 / k as f64, hs);
            m.vertex_n(p, out);
        }
    }
    let vid = |r: usize, j: usize| base + (r * k + j % k) as u32;
    let in_patch_row = |r: usize| hole.is_some() && rows[r].abs() <= sp + 1e-12 && rows[r + 1].abs() <= sp + 1e-12;
    let in_patch_col = |j: usize| j < jp || j >= k - jp;
    for r in 0..nr - 1 {
        for j in 0..k {
            if in_patch_row(r) && in_patch_col(j) {
                continue;
            }
            let (a, b, c, d) = (vid(r, j), vid(r + 1, j), vid(r + 1, j + 1), vid(r, j + 1));
            let out = m.nrm[a as usize] + m.nrm[c as usize];
            tri_out(m, a, b, c, out);
            tri_out(m, a, c, d, out);
        }
    }
    if let Some(loop_ids) = hole {
        let ra = rows.iter().position(|&s| (s + sp).abs() < 1e-12).unwrap_or(0);
        let rb = rows.iter().position(|&s| (s - sp).abs() < 1e-12).unwrap_or(nr - 1);
        let chart = |s: f64, psi: f64| DVec2::new(s * hs.lh, psi * HS_TAU);
        let col = |j: i64| ((j + k as i64) % k as i64) as usize;
        let mut ring: Vec<(u32, DVec2)> = Vec::new();
        let jpi = jp as i64;
        for j in -jpi..=jpi {
            ring.push((vid(ra, col(j)), chart(rows[ra], TAU * j as f64 / k as f64)));
        }
        for r in ra + 1..=rb {
            ring.push((vid(r, col(jpi)), chart(rows[r], TAU * jpi as f64 / k as f64)));
        }
        for j in (-jpi..jpi).rev() {
            ring.push((vid(rb, col(j)), chart(rows[rb], TAU * j as f64 / k as f64)));
        }
        for r in (ra + 1..rb).rev() {
            ring.push((vid(r, col(-jpi)), chart(rows[r], -TAU * jpi as f64 / k as f64)));
        }
        let holes: Vec<(u32, DVec2)> = loop_ids
            .iter()
            .map(|&i| {
                let (s, psi) = cl.param_of(m.pos[i as usize], hs);
                (i, chart(s, psi))
            })
            .collect();
        let outer: Vec<DVec2> = ring.iter().map(|x| x.1).collect();
        let inner: Vec<DVec2> = holes.iter().map(|x| x.1).collect();
        let all: Vec<u32> = ring.iter().chain(holes.iter()).map(|x| x.0).collect();
        // Face the patch by its orientation in the chart: a long triangle can
        // cut deep into the tube, where its own normal says little.
        let (p0, out0) = cl.surf(0.0, 0.0, hs);
        let ds = cl.surf(1e-4, 0.0, hs).0 - p0;
        let dp = cl.surf(0.0, 1e-4, hs).0 - p0;
        let sense = ds.cross(dp).dot(out0).signum();
        let flat: Vec<DVec2> = outer.iter().chain(inner.iter()).copied().collect();
        for t in kit::earcut(&outer, &[inner.clone()]).chunks_exact(3) {
            let (ia, ib, ic) = (t[0] as usize, t[1] as usize, t[2] as usize);
            let area = (flat[ib] - flat[ia]).perp_dot(flat[ic] - flat[ia]);
            if area * sense >= 0.0 {
                m.tri(all[ia], all[ib], all[ic]);
            } else {
                m.tri(all[ia], all[ic], all[ib]);
            }
        }
    }
    // Ends: a rounded cap, or a few rows that run into the joint loop.
    for (end, r_last, sgn) in [(hi, nr - 1, 1.0), (lo, 0usize, -1.0)] {
        let s_edge = rows[r_last];
        match end {
            HsEnd::Joint(sig, ids) => {
                let steps = if k <= 8 { 2 } else { 3 };
                let mut prev: Vec<u32> = (0..k).map(|j| vid(r_last, j)).collect();
                for st in 1..=steps {
                    let cur: Vec<u32> = if st == steps {
                        ids.clone()
                    } else {
                        (0..k)
                            .map(|j| {
                                let s = s_edge + (sig[j] - s_edge) * st as f64 / steps as f64;
                                let (p, out) = cl.surf(s, TAU * j as f64 / k as f64, hs);
                                m.vertex_n(p, out)
                            })
                            .collect()
                    };
                    for j in 0..k {
                        let (a, b, c, d) = (prev[j], cur[j], cur[(j + 1) % k], prev[(j + 1) % k]);
                        let (_, out) = cl.surf(sgn * 0.99, TAU * (j as f64 + 0.5) / k as f64, hs);
                        tri_out(m, a, b, c, out);
                        tri_out(m, a, c, d, out);
                    }
                    prev = cur;
                }
            }
            HsEnd::Cap => {
                let (tip, nu, tan) = cl.axis(sgn, hs);
                let out_t = sgn * tan;
                let rr = cl.rho * hs_rad(1.0);
                let steps = if k <= 8 { 2 } else { 4 };
                let mut prev: Vec<u32> = (0..k).map(|j| vid(r_last, j)).collect();
                for st in 1..steps {
                    let al = PI / 2.0 * st as f64 / steps as f64;
                    let cur: Vec<u32> = (0..k)
                        .map(|j| {
                            let ps = TAU * j as f64 / k as f64;
                            let dir = al.cos() * (ps.cos() * nu + ps.sin() * cl.n) + al.sin() * out_t;
                            m.vertex_n(tip + rr * dir, dir)
                        })
                        .collect();
                    for j in 0..k {
                        let (a, b, c, d) = (prev[j], cur[j], cur[(j + 1) % k], prev[(j + 1) % k]);
                        let out = m.nrm[a as usize] + m.nrm[c as usize];
                        tri_out(m, a, b, c, out);
                        tri_out(m, a, c, d, out);
                    }
                    prev = cur;
                }
                let pole = m.vertex_n(tip + rr * out_t, out_t);
                for j in 0..k {
                    tri_out(m, prev[j], prev[(j + 1) % k], pole, out_t);
                }
            }
        }
    }
}

fn horned_sphere(p: &P) -> Built {
    let zoom = p.f("zoom").max(1.0);
    let follow = p.u("follow");
    let hs = horn();
    let focus = hs_focus(follow, &hs);
    let ctr = focus + (HS_C0 - focus) / zoom;
    let rw = HS_R0 / zoom;
    let min_rho = rw / HS_SCREEN;

    // Grow the tree of pairs that reach into the window and are big enough to see.
    let mut nodes: Vec<HsNode> = Vec::new();
    let mut stack: Vec<(Clamp, u32, Option<usize>, usize)> = vec![(hs_root(), 0, None, 0)];
    while let Some((cl, level, parent, side)) = stack.pop() {
        if cl.rho < min_rho || (cl.c - ctr).length() > rw + 2.0 * cl.rho {
            continue;
        }
        // Drawn when its tube reaches into the window.
        let drawn = cl.dist(ctr, &hs) - HS_TAU * cl.rho <= rw;
        let me = if drawn {
            nodes.push(HsNode { cl, level, parent, side });
            Some(nodes.len() - 1)
        } else {
            None
        };
        for k in 0..2 {
            stack.push((cl.child(k, &hs), level + 1, me, k));
        }
    }
    let stem_drawn = (DVec3::new(0.0, 0.0, -1.4) - ctr).length() <= rw + 1.0;
    let root_drawn = nodes.first().map_or(false, |n| n.level == 0);

    let mut m = TriMesh::new();
    let lod = |cl: &Clamp| hs_lod(cl.rho / rw);
    // Joints first, so both sides can share the loop.
    let mut ends: Vec<[HsEnd; 2]> = nodes.iter().map(|_| [HsEnd::Cap, HsEnd::Cap]).collect();
    let mut holes: Vec<Option<Vec<u32>>> = nodes.iter().map(|_| None).collect();
    for i in 0..nodes.len() {
        let Some(pi) = nodes[i].parent else { continue };
        let (par, side, ch) = (nodes[pi].cl, nodes[i].side, nodes[i].cl);
        let (kp, _) = lod(&par);
        let sg = if side == 0 { 1.0 } else { -1.0 };
        let incoming = |s: f64, psi: f64| par.surf(sg * s, psi, &hs).0;
        let (sig, ids) = hs_joint(&mut m, &incoming, 0.88, 1.0, &ch, &hs, kp);
        let sig: Vec<f64> = sig.iter().map(|s| sg * s).collect();
        holes[i] = Some(ids.clone());
        ends[pi][side] = HsEnd::Joint(sig, ids);
    }
    // The stem from the ball up into the root pair.
    let ks = 24;
    let z_bot = HS_BALL_Z + (HS_BALL_R * HS_BALL_R - HS_STEM_R * HS_STEM_R).sqrt();
    let z_top = HS_ZC - 1.0;
    let stem = |s: f64, psi: f64| DVec3::new(HS_STEM_R * psi.cos(), HS_STEM_R * psi.sin(), z_bot + s * (z_top - z_bot));
    let mut stem_joint = None;
    if stem_drawn && root_drawn {
        let (sig, ids) = hs_joint(&mut m, &stem, 0.2, 1.0, &nodes[0].cl, &hs, ks);
        holes[0] = Some(ids.clone());
        stem_joint = Some((sig, ids));
    }
    for i in 0..nodes.len() {
        let (k, nseg) = lod(&nodes[i].cl);
        let [hi, lo] = std::mem::replace(&mut ends[i], [HsEnd::Cap, HsEnd::Cap]);
        hs_tube(&mut m, &nodes[i].cl, &hs, k, nseg, &hi, &lo, holes[i].as_deref());
    }
    if stem_drawn {
        // Ball: rings from the stem's foot down to the south pole.
        let th0 = (HS_STEM_R / HS_BALL_R).asin();
        let nb = 28;
        let mut prev: Vec<u32> = Vec::new();
        let centre = DVec3::new(0.0, 0.0, HS_BALL_Z);
        for r in 0..nb {
            let th = th0 + (PI - th0) * r as f64 / nb as f64;
            let cur: Vec<u32> = (0..ks)
                .map(|j| {
                    let ps = TAU * j as f64 / ks as f64;
                    let d = DVec3::new(th.sin() * ps.cos(), th.sin() * ps.sin(), th.cos());
                    m.vertex_n(centre + HS_BALL_R * d, d)
                })
                .collect();
            if !prev.is_empty() {
                for j in 0..ks {
                    let (a, b, c, d) = (prev[j], cur[j], cur[(j + 1) % ks], prev[(j + 1) % ks]);
                    let out = m.pos[a as usize] - centre;
                    tri_out(&mut m, a, b, c, out);
                    tri_out(&mut m, a, c, d, out);
                }
            } else {
                // The stem starts on this ring.
                let rows = 6;
                let s_end = match &stem_joint {
                    Some((sig, _)) => sig.iter().fold(f64::INFINITY, |x, y| x.min(*y)) - 0.05,
                    None => 1.0,
                };
                let mut sp = cur.clone();
                for st in 1..=rows {
                    let s = s_end * st as f64 / rows as f64;
                    let nx: Vec<u32> = (0..ks)
                        .map(|j| {
                            let ps = TAU * j as f64 / ks as f64;
                            m.vertex_n(stem(s, ps), DVec3::new(ps.cos(), ps.sin(), 0.0))
                        })
                        .collect();
                    hs_band(&mut m, &sp, &nx, |p| DVec3::new(p.x, p.y, 0.0));
                    sp = nx;
                }
                match &stem_joint {
                    Some((sig, ids)) => {
                        let steps = 3;
                        for st in 1..=steps {
                            let nx: Vec<u32> = if st == steps {
                                ids.clone()
                            } else {
                                (0..ks)
                                    .map(|j| {
                                        let ps = TAU * j as f64 / ks as f64;
                                        let s = s_end + (sig[j] - s_end) * st as f64 / steps as f64;
                                        m.vertex_n(stem(s, ps), DVec3::new(ps.cos(), ps.sin(), 0.0))
                                    })
                                    .collect()
                            };
                            hs_band(&mut m, &sp, &nx, |p| DVec3::new(p.x, p.y, 0.0));
                            sp = nx;
                        }
                    }
                    None => {
                        let top = m.vertex_n(DVec3::new(0.0, 0.0, z_top), DVec3::Z);
                        for j in 0..ks {
                            tri_out(&mut m, sp[j], sp[(j + 1) % ks], top, DVec3::Z);
                        }
                    }
                }
            }
            prev = cur;
        }
        let pole = m.vertex_n(centre - DVec3::Z * HS_BALL_R, -DVec3::Z);
        for j in 0..ks {
            tri_out(&mut m, prev[j], prev[(j + 1) % ks], pole, -DVec3::Z);
        }
    }

    let topo = topology(&m.tri);
    // Into the window's own coordinates: q = (p − c) × zoom × scale.
    let k = zoom * HS_VIEW;
    for q in &mut m.pos {
        *q = (*q - ctr) * k;
    }
    let mut b = Built::new(Kind::Space);
    b.mesh = m;
    b.solid = topo.boundary_edges == 0 && topo.oriented;
    if root_drawn {
        // A loop round one horn of the first pair: it cannot be shrunk outside the sphere.
        let cl = nodes[0].cl;
        let (c, nu, _) = cl.axis(0.3, &hs);
        let rr = 2.2 * cl.rho * hs_rad(0.3);
        b.lines.push(kit::accent((0..96).map(|j| { let a = TAU * j as f64 / 96.0; (c + rr * (a.cos() * nu + a.sin() * cl.n) - ctr) * k }).collect(), true));
    }
    let w = HS_R0 * HS_VIEW;
    b.frame_box = Some((DVec3::splat(-w), DVec3::splat(w)));
    let (lo, hi) = nodes.iter().fold((u32::MAX, 0), |(a, c), n| (a.min(n.level), c.max(n.level)));
    let path = match follow {
        0 => "left, left, left …",
        1 => "right, right, right …",
        2 => "left, right, left …",
        _ => "right, left, right …",
    };
    b.fact(Fact::num("Zoom", zoom));
    b.fact(Fact::text("Generations drawn", &if nodes.is_empty() { "none".to_string() } else { format!("{lo} to {hi}") }));
    b.fact(Fact::count("Horn pairs drawn", nodes.len() as i64));
    b.fact(Fact::text("Generations", "Infinitely many — drawn to the screen's resolution at every zoom"));
    b.fact(Fact::num("Scale per generation", HS_S).exact("1/3"));
    b.fact(Fact::deg("Turn per generation", PI / 2.0));
    b.fact(Fact::text("Horns at generation n", "2ⁿ⁺¹, in 2ⁿ linked pairs"));
    let chis: Vec<i64> = topo.parts.clone();
    let spheres = chis.iter().all(|&c| c == 2);
    if chis.is_empty() {
        b.fact(Fact::text("Euler characteristic V − E + F", "nothing in view"));
    } else if chis.len() == 1 {
        b.fact(Fact::count("Euler characteristic V − E + F", chis[0]));
    } else {
        b.fact(Fact::text("Euler characteristic V − E + F", &format!("{} for each of the {} pieces in view", chis.first().copied().unwrap_or(0), chis.len())));
    }
    b.fact(Fact::text("Surface", if spheres && topo.boundary_edges == 0 { "A topological sphere: χ = 2, closed, no open edges (checked on the mesh)" } else { "A topological sphere" }));
    b.fact(Fact::text("Outside", "Not simply connected: a loop around the base of a horn pair cannot be shrunk without crossing the sphere"));
    b.fact(Fact::text("Inside", "An open ball, like the inside of an ordinary sphere"));
    b.fact(Fact::text("Following", path));
    b.note("Each new pair is a third the size of the last and turned a quarter-turn, hooked through the other like two linked clamps that never touch.");
    b.note("Every drawn generation is the exact stage-n geometry. Zooming re-centres on the followed point and rescales by q = (p − c) × zoom, so the numbers never run out of precision; pairs smaller than 1/1500 of the window are left out.");
    if root_drawn {
        b.note("The amber loop goes round one horn of the first pair. In the limit the horns are linked forever, so it can never be slipped off.");
    }
    b
}

/// A band of quads between two rings of equal size.
fn hs_band(m: &mut TriMesh, a: &[u32], b: &[u32], out_at: impl Fn(DVec3) -> DVec3) {
    let k = a.len();
    for j in 0..k {
        let (p, q, r, s) = (a[j], b[j], b[(j + 1) % k], a[(j + 1) % k]);
        let out = out_at(m.pos[p as usize]);
        tri_out(m, p, q, r, out);
        tri_out(m, p, r, s, out);
    }
}

// --------------------------------------------------------------------- tests

#[cfg(test)]
mod tests {
    use super::*;

    fn build(id: &str, set: &[(&str, f64)]) -> Built {
        let all = specs();
        let s = all.iter().find(|s| s.id == id).unwrap();
        (s.build)(&P::with(s, set))
    }

    fn fact<'a>(b: &'a Built, label: &str) -> &'a Fact {
        b.facts.iter().find(|f| f.label == label).unwrap_or_else(|| panic!("no fact {label}"))
    }

    #[test]
    fn topology_tells_torus_from_mobius() {
        let (_, torus) = glued_sheet(24, 12, &|a, b| DVec3::new(a, b, 0.0), &|i, j| (i % 24, j % 12));
        let t = topology(&torus);
        assert_eq!(t.chi(), 0);
        assert!(t.orientable && t.boundary_edges == 0);
        let (_, mob) = glued_sheet(24, 6, &|a, b| DVec3::new(a, b, 0.0), &|i, j| if i == 24 { (0, 6 - j) } else { (i, j) });
        let t = topology(&mob);
        assert_eq!(t.chi(), 0);
        assert!(!t.orientable);
        assert_eq!(t.loops, 1);
    }

    #[test]
    fn mobius_counts_and_measures() {
        let b = build("mobius-strip", &[]);
        assert_eq!(fact(&b, "Euler characteristic V − E + F").value, Some(0.0));
        assert_eq!(fact(&b, "Edges (boundary curves)").value, Some(1.0));
        assert!(fact(&b, "Orientable").text.as_ref().unwrap().starts_with("No"));
        // Quadrature against a fine mesh of the exact surface.
        let a = fact(&b, "Surface area").value.unwrap();
        assert!((a - b.mesh.area()).abs() / a < 2e-3, "{a} vs {}", b.mesh.area());
        assert_eq!(fact(&b, "Linking number of edge and centre line").value, Some(1.0));
        // The normal comes back reversed.
        let (f0, f1) = (b.frames.first().unwrap(), b.frames.last().unwrap());
        assert!(((f0.rot * DVec3::Z) + (f1.rot * DVec3::Z)).length() < 1e-9);
        let even = build("mobius-strip", &[("twists", 2.0)]);
        assert!(fact(&even, "Orientable").text.as_ref().unwrap().starts_with("Yes"));
        assert_eq!(fact(&even, "Edges (boundary curves)").value, Some(2.0));
        assert_eq!(fact(&even, "Linking number of the two edges").value, Some(1.0));
        let three = build("mobius-strip", &[("twists", 3.0)]);
        assert_eq!(fact(&three, "Linking number of edge and centre line").value, Some(3.0));
    }

    #[test]
    fn thick_mobius_is_a_closed_solid_with_the_quadrature_volume() {
        let b = build("mobius-strip", &[("thickness", 0.2)]);
        assert!(b.solid);
        let mut m = b.mesh.clone();
        m.weld(1e-9);
        assert_eq!(m.boundary_edges(), 0);
        let t = topology(&m.tri);
        assert_eq!(t.chi(), 0);
        assert!(t.orientable && t.oriented);
        let v = fact(&b, "Volume of the solid band").value.unwrap();
        assert!(m.volume() > 0.0);
        assert!((v - m.volume()).abs() / v < 3e-3, "{v} vs {}", m.volume());
        let s = fact(&b, "Surface area of the solid band").value.unwrap();
        assert!((s - m.area()).abs() / s < 3e-3, "{s} vs {}", m.area());
    }

    #[test]
    fn klein_bottles_are_one_sided_and_pass_through_themselves() {
        for form in [0.0, 1.0] {
            let b = build("klein-bottle", &[("form", form)]);
            assert_eq!(fact(&b, "Euler characteristic V − E + F").value, Some(0.0));
            assert!(fact(&b, "Orientable").text.as_ref().unwrap().starts_with("No"));
            assert_eq!(fact(&b, "Boundary curves").value, Some(0.0));
            let a = fact(&b, "Surface area").value.unwrap();
            assert!((a - b.mesh.area()).abs() / a < 5e-3, "{a} vs {}", b.mesh.area());
            let seam = &b.lines.iter().find(|l| l.tone == super::super::Tone::Accent).unwrap().pts;
            assert!(seam.len() > 100);
        }
        // The bottle's seam: two different parameter points, one place.
        let seam = bottle_seam(64);
        assert_eq!(seam.len(), 65);
        for (v1, x) in &seam {
            assert!((bottle(x.x, *v1) - bottle(x.y, x.z)).length() < 1e-12);
            assert!((x.x - x.y).abs() > 1.5);
        }
        assert!((seam[0].1 - seam[64].1).length() < 1e-9, "the seam closes");
        let len = fact(&build("klein-bottle", &[]), "Self-intersection curve length").value.unwrap();
        let poly: f64 = seam.windows(2).map(|w| (bottle(w[0].1.x, w[0].0) - bottle(w[1].1.x, w[1].0)).length()).sum();
        assert!((len - poly).abs() / len < 2e-3, "{len} vs {poly}");
    }

    #[test]
    fn projective_planes() {
        for id in ["boys-surface", "roman-surface", "cross-cap"] {
            let b = build(id, &[]);
            assert_eq!(fact(&b, "Euler characteristic V − E + F").value, Some(1.0), "{id}");
            assert!(fact(&b, "Orientable").text.as_ref().unwrap().starts_with("No"), "{id}");
            assert_eq!(fact(&b, "Boundary curves").value, Some(0.0), "{id}");
            let a = fact(&b, "Surface area").value.unwrap();
            assert!((a - b.mesh.area()).abs() / a < 5e-3, "{id}: {a} vs {}", b.mesh.area());
        }
        // Boy: the three roots land on the triple point, and each loop closes there.
        for w in boy_triple_roots() {
            let near = Cx::new(w.re + 1e-9, w.im);
            assert!(boy_raw(near).length() < 1e-6);
        }
        let roots = boy_triple_roots();
        let petal = boy_petal(roots[0], roots[1]);
        assert!(petal.len() > 50);
        let far = petal.iter().map(|p| p.length()).fold(0.0, f64::max);
        assert!(far > 0.5);
        // Each point of the loop is a double point of the exact map.
        // Cross-cap: (x, 0, z) and (x, 0, −z) meet on the segment.
        for s in [0.1, 0.4, 0.9f64] {
            let p1 = DVec3::new(s.sqrt(), 0.0, (1.0 - s).sqrt());
            let p2 = DVec3::new(s.sqrt(), 0.0, -(1.0 - s).sqrt());
            assert!((cross_map(p1) - cross_map(p2)).length() < 1e-12);
            assert!((cross_map(p1) - DVec3::new(0.0, 0.0, CROSS_K * s)).length() < 1e-12);
        }
        // Roman: (0, y, z) and (0, z, y) meet on the x axis.
        let (y, z) = (0.6f64, 0.8f64);
        assert!((roman_map(DVec3::new(0.0, y, z)) - roman_map(DVec3::new(0.0, z, y))).length() < 1e-12);
    }

    #[test]
    fn double_torus_has_genus_two_and_matching_measures() {
        let b = build("double-torus", &[]);
        assert_eq!(fact(&b, "Euler characteristic V − E + F").value, Some(-2.0));
        assert_eq!(fact(&b, "Genus (holes)").value, Some(2.0));
        assert!(b.solid);
        let t = topology(&b.mesh.tri);
        assert_eq!(t.boundary_edges, 0);
        assert!(t.oriented);
        let v = fact(&b, "Volume").value.unwrap();
        let a = fact(&b, "Surface area").value.unwrap();
        // A much finer mesh of the same equation agrees with the quadrature.
        let eps = 0.15;
        let mut fine = march(&|q| dt_f(q, eps), DVec3::new(-1.15, -0.68, -0.2) + DVec3::splat(1.1e-4), DVec3::new(1.15, 0.68, 0.2), 0.006);
        fine.scale(DT_K);
        assert!((v - fine.volume()).abs() / v < 2e-3, "{v} vs {}", fine.volume());
        assert!((a - fine.area()).abs() / a < 2e-3, "{a} vs {}", fine.area());
        assert!((v - b.mesh.volume()).abs() / v < 2e-2, "{v} vs {}", b.mesh.volume());
    }

    #[test]
    fn knots_and_links() {
        let t = build("trefoil-knot", &[]);
        assert_eq!(fact(&t, "Crossings seen from above").value, Some(3.0));
        assert!(fact(&t, "Total curvature ∫κ ds (radians)").value.unwrap() > 4.0 * PI);
        assert!(fact(&t, "Tube volume").value.is_some());
        let mut m = t.mesh.clone();
        m.weld(1e-9);
        assert_eq!(m.boundary_edges(), 0);
        let len = fact(&t, "Length of the core curve").value.unwrap();
        let c = trefoil_curve();
        let poly: f64 = (0..4000).map(|i| ((c.0)(TAU * (i + 1) as f64 / 4000.0) - (c.0)(TAU * i as f64 / 4000.0)).length()).sum();
        assert!((len - poly).abs() < 1e-4);
        let f8 = build("figure-eight-knot", &[]);
        assert!(fact(&f8, "Tube volume").value.is_some());
        let h = build("hopf-link", &[]);
        assert_eq!(fact(&h, "Linking number").value.map(f64::abs), Some(1.0));
        let br = build("borromean-rings", &[]);
        for (i, j) in [(1, 2), (2, 3), (1, 3)] {
            assert_eq!(fact(&br, &format!("Linking number of loops {i} and {j}")).value, Some(0.0));
        }
        let tl = build("torus-knot", &[("p", 2.0), ("q", 4.0)]);
        assert_eq!(fact(&tl, "Linking number of each pair").value, Some(2.0));
        let tk = build("torus-knot", &[]);
        assert_eq!(fact(&tk, "Crossing number").value, Some(3.0));
        assert!(fact(&tk, "Tube volume").value.is_some());
    }

    #[test]
    fn seifert_pages_have_the_right_genus() {
        for (p, q) in [(2, 3), (2, 5), (3, 4), (2, 2), (3, 3), (3, 5)] {
            let b = build("seifert-surface", &[("p", p as f64), ("q", q as f64)]);
            let chi = fact(&b, "Euler characteristic V − E + F").value.unwrap();
            assert_eq!(chi, 1.0 - ((p - 1) * (q - 1)) as f64, "T({p}, {q})");
            assert_eq!(fact(&b, "Boundary curves").value, Some(gcd(p, q) as f64), "T({p}, {q})");
            assert!(fact(&b, "Orientable").text.as_ref().unwrap().starts_with("Yes"));
        }
        let b = build("seifert-surface", &[]);
        assert_eq!(fact(&b, "Genus").value, Some(1.0));
    }

    #[test]
    fn horned_sphere_is_a_closed_sphere_at_every_zoom() {
        for follow in 0..4 {
            for zoom in [1.0, 37.0, 1e3, 2.5e4, 1e6] {
                let b = build("alexander-horned-sphere", &[("zoom", zoom), ("follow", follow as f64)]);
                let t = topology(&b.mesh.tri);
                assert_eq!(t.boundary_edges, 0, "zoom {zoom} follow {follow}");
                assert!(t.manifold && t.oriented, "zoom {zoom} follow {follow}");
                assert!(t.parts.iter().all(|&c| c == 2), "zoom {zoom}: {:?}", t.parts);
                assert!(b.mesh.tri.len() < 300_000, "{}", b.mesh.tri.len());
                assert!(b.solid);
                assert!(b.mesh.volume() > 0.0);
            }
        }
    }

    #[test]
    fn horn_pairs_link_and_never_touch() {
        let hs = horn();
        let root = hs_root();
        // The two children are linked once.
        let ring = |cl: &Clamp| -> Curve {
            let cl = *cl;
            (Box::new(move |t: f64| cl.c + cl.rho * (t.cos() * cl.e1 + t.sin() * cl.e2)), Box::new(move |t: f64| cl.rho * (-t.sin() * cl.e1 + t.cos() * cl.e2)))
        };
        let (a, c) = (root.child(0, &hs), root.child(1, &hs));
        assert_eq!(whole(gauss_link(&ring(&a), &ring(&c))).map(i64::abs), Some(1));
        // Four generations of tubes keep apart except where a tip enters its child.
        let mut all = vec![(root, None::<usize>, 0usize)];
        let mut i = 0;
        while i < all.len() {
            let (cl, _, _) = all[i];
            if cl.rho > HS_S.powi(4) - 1e-12 {
                for k in 0..2 {
                    all.push((cl.child(k, &hs), Some(i), k));
                }
            }
            i += 1;
        }
        let pts: Vec<Vec<(DVec3, f64, f64)>> = all.iter().map(|(cl, _, _)| (0..=200).map(|j| { let s = -1.0 + 2.0 * j as f64 / 200.0; (cl.axis(s, &hs).0, cl.rho * hs_rad(s), s) }).collect()).collect();
        for x in 0..all.len() {
            for y in x + 1..all.len() {
                let child_of = all[y].1 == Some(x);
                for &(p, rp, sp) in &pts[x] {
                    for &(q, rq, sq) in &pts[y] {
                        if child_of && sq.abs() < 0.2 && (sp - if all[y].2 == 0 { 1.0 } else { -1.0 }).abs() < 0.15 {
                            continue;
                        }
                        assert!((p - q).length() > rp + rq, "pairs {x} and {y} touch");
                    }
                }
            }
        }
    }

    #[test]
    #[ignore]
    fn timings() {
        for s in specs() {
            let t = std::time::Instant::now();
            let (b, _) = super::super::build(s.id, &serde_json::json!({})).unwrap();
            println!("{:28} {:7.1} ms  {:6} tris", s.id, t.elapsed().as_secs_f64() * 1e3, b.mesh.tri.len());
        }
    }
}
