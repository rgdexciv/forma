//! Polyhedra: basic solids, prisms and their kin, the Platonic, Archimedean,
//! Catalan and Kepler–Poinsot solids, and cells from foams and tissue.
//!
//! Every solid is built from exact coordinates (closed forms, or the real
//! root of the defining cubic for the two snubs), so measures computed from
//! the geometry are exact up to floating point. Where a closed form is known
//! it is attached to the fact, and the tests check that the two agree. Star
//! polyhedra are cut into the convex cells of their face planes, each cell
//! labelled with its winding number, to find the solid you actually see.

use super::kit::{faint, newell, plane_basis, polygon_name, Polyhedron, TriMesh};
use super::{Built, Fact, Kind, Param, Spec, P};
use glam::{DMat3, DQuat, DVec3};
use std::collections::HashMap;
use std::f64::consts::{FRAC_PI_2, PI, SQRT_2, TAU};

const S2: f64 = SQRT_2;
const S3: f64 = 1.732_050_807_568_877_2;
const S5: f64 = 2.236_067_977_499_789_7;
const S6: f64 = 2.449_489_742_783_178;
const PHI: f64 = 1.618_033_988_749_894_8;

const BASIC: &str = "Basic solids";
const PRISMS: &str = "Prisms and related solids";
const PLATONIC: &str = "Platonic solids";
const ARCH: &str = "Archimedean solids";
const CATALAN: &str = "Catalan solids";
const KEPLER: &str = "Kepler–Poinsot solids";
const OTHER: &str = "Other polyhedra";

const TD: &str = "Tetrahedral, Td (order 24)";
const OH: &str = "Octahedral, Oh (order 48)";
const IH: &str = "Icosahedral, Ih (order 120)";

// ------------------------------------------------------------------ measures

/// A measure as a multiple of a power of the edge, with its closed form.
#[derive(Clone, Copy, Debug)]
struct M {
    c: f64,
    s: &'static str,
}

fn m(c: f64, s: &'static str) -> M {
    M { c, s }
}

/// "5√11/3" and "a²" give "5√11/3 · a²"; a bare "1" drops out and a sum
/// gets brackets, "(6 + 8√3) · a²".
fn times(s: &str, unit: &str) -> String {
    let mut depth = 0;
    let mut sum = false;
    for (i, ch) in s.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => depth -= 1,
            '+' | '−' if depth == 0 && i > 0 => sum = true,
            _ => {}
        }
    }
    match s {
        "" => String::new(),
        "1" => unit.to_string(),
        _ if sum => format!("({s}) · {unit}"),
        _ => format!("{s} · {unit}"),
    }
}

fn with_exact(f: Fact, s: &str) -> Fact {
    if s.is_empty() {
        f
    } else {
        f.exact(s)
    }
}

fn flen(label: &str, k: M, a: f64) -> Fact {
    with_exact(Fact::len(label, k.c * a), &times(k.s, "a"))
}

fn farea(label: &str, k: M, a: f64) -> Fact {
    with_exact(Fact::area(label, k.c * a * a), &times(k.s, "a²"))
}

fn fvol(label: &str, k: M, a: f64) -> Fact {
    with_exact(Fact::vol(label, k.c * a * a * a), &times(k.s, "a³"))
}

/// An angle given by its cosine.
fn fcos(label: &str, k: M) -> Fact {
    let f = Fact::deg(label, k.c.clamp(-1.0, 1.0).acos());
    match k.s {
        "" => f,
        "0" => f.exact("π/2"),
        s => f.exact(&format!("arccos({s})")),
    }
}

fn word(k: usize) -> &'static str {
    match k {
        3 => "triangle",
        4 => "square",
        5 => "pentagon",
        6 => "hexagon",
        8 => "octagon",
        10 => "decagon",
        _ => "polygon",
    }
}

// --------------------------------------------------------------- coordinates

fn uniq(pts: Vec<DVec3>) -> Vec<DVec3> {
    let mut out: Vec<DVec3> = Vec::with_capacity(pts.len());
    for p in pts {
        if !out.iter().any(|q| (*q - p).length() < 1e-9) {
            out.push(p);
        }
    }
    out
}

/// Every choice of signs.
fn signs(v: [f64; 3]) -> Vec<DVec3> {
    let pts = (0..8u32).map(|s| {
        let g = |i: u32| if (s >> i) & 1 == 1 { -1.0 } else { 1.0 };
        DVec3::new(v[0] * g(0), v[1] * g(1), v[2] * g(2))
    });
    uniq(pts.collect())
}

/// Signs with an even number of minus signs.
fn even_minus(v: [f64; 3]) -> Vec<DVec3> {
    let pts = (0..8u32).filter(|s| s.count_ones() % 2 == 0).map(|s| {
        let g = |i: u32| if (s >> i) & 1 == 1 { -1.0 } else { 1.0 };
        DVec3::new(v[0] * g(0), v[1] * g(1), v[2] * g(2))
    });
    uniq(pts.collect())
}

fn cyclic(v: [f64; 3]) -> [[f64; 3]; 3] {
    [[v[0], v[1], v[2]], [v[1], v[2], v[0]], [v[2], v[0], v[1]]]
}

fn perms(v: [f64; 3]) -> [[f64; 3]; 6] {
    let c = cyclic(v);
    [c[0], c[1], c[2], [v[0], v[2], v[1]], [v[2], v[1], v[0]], [v[1], v[0], v[2]]]
}

/// Even (cyclic) permutations, all signs.
fn cyc_signs(v: [f64; 3]) -> Vec<DVec3> {
    uniq(cyclic(v).into_iter().flat_map(signs).collect())
}

/// All permutations, all signs.
fn perm_signs(v: [f64; 3]) -> Vec<DVec3> {
    uniq(perms(v).into_iter().flat_map(signs).collect())
}

/// The tribonacci constant: the real root of t³ = t² + t + 1.
fn tribonacci() -> f64 {
    let mut t: f64 = 1.84;
    for _ in 0..8 {
        t -= (t * t * t - t * t - t - 1.0) / (3.0 * t * t - 2.0 * t - 1.0);
    }
    t
}

/// The real root of ξ³ = 2ξ + φ, which fixes the snub dodecahedron.
fn snub_xi() -> f64 {
    let mut x: f64 = 1.7155;
    for _ in 0..8 {
        x -= (x * x * x - 2.0 * x - PHI) / (3.0 * x * x - 2.0);
    }
    x
}

/// The 60 rotations of the icosahedron with corners at (0, ±1, ±φ) and its cyclic shifts.
fn rot_icosahedral() -> Vec<DMat3> {
    let (f, g) = (PHI, 1.0 / PHI);
    // A fifth of a turn about (0, 1, φ), and a third of a turn about (1, 1, 1).
    let m1 = DMat3::from_cols(DVec3::new(g, -f, 1.0) * 0.5, DVec3::new(f, 1.0, g) * 0.5, DVec3::new(-1.0, g, f) * 0.5).transpose();
    let m2 = DMat3::from_cols(DVec3::Y, DVec3::Z, DVec3::X).transpose();
    let mut group = vec![DMat3::IDENTITY];
    let mut i = 0;
    while i < group.len() {
        for gen in [m1, m2] {
            let x = gen * group[i];
            if !group.iter().any(|y| x.abs_diff_eq(*y, 1e-9)) {
                group.push(x);
            }
        }
        i += 1;
    }
    group
}

fn snub_cube_pts(left: bool) -> Vec<DVec3> {
    let t = tribonacci();
    let v = [if left { -1.0 } else { 1.0 }, 1.0 / t, t];
    let mut out = Vec::new();
    // The 24 rotations of the cube: signed permutations of determinant +1.
    for (p, parity) in [([0, 1, 2], 1.0), ([1, 2, 0], 1.0), ([2, 0, 1], 1.0), ([0, 2, 1], -1.0), ([2, 1, 0], -1.0), ([1, 0, 2], -1.0)] {
        for s in 0..8u32 {
            let g = |i: u32| if (s >> i) & 1 == 1 { -1.0 } else { 1.0 };
            if parity * g(0) * g(1) * g(2) > 0.0 {
                out.push(DVec3::new(g(0) * v[p[0]], g(1) * v[p[1]], g(2) * v[p[2]]));
            }
        }
    }
    out
}

fn snub_dodecahedron_pts(left: bool) -> Vec<DVec3> {
    let xi = snub_xi();
    // x = ξ² − 2 is the real root of x³ + 2x² = φ².
    let x = xi * xi - 2.0;
    let f = PHI;
    let p = DVec3::new(f * f * (1.0 - x), -f * f * f + f * x + 2.0 * f * x * x, x);
    let p = if left { DVec3::new(-p.x, p.y, p.z) } else { p };
    rot_icosahedral().iter().map(|r| *r * p).collect()
}

// ------------------------------------------------------------ polyhedra kit

fn centroid(pts: &[DVec3]) -> DVec3 {
    pts.iter().copied().sum::<DVec3>() / pts.len().max(1) as f64
}

fn unit_normal(pts: &[DVec3]) -> DVec3 {
    newell(pts).0.normalize_or_zero()
}

fn face_normal(p: &Polyhedron, f: usize) -> DVec3 {
    unit_normal(&p.face_points(f))
}

fn turn(p: &mut Polyhedron, q: DQuat) {
    for v in &mut p.verts {
        *v = q * *v;
    }
}

/// Turn the solid so face `f` lies flat underneath.
fn rest_on(p: &mut Polyhedron, f: usize) {
    let q = DQuat::from_rotation_arc(face_normal(p, f), -DVec3::Z);
    turn(p, q);
}

fn rest_on_largest(p: &mut Polyhedron) {
    let mut best = 0;
    for f in 0..p.faces.len() {
        if p.faces[f].len() > p.faces[best].len() {
            best = f;
        }
    }
    rest_on(p, best);
}

fn shift(p: &mut Polyhedron, d: DVec3) {
    for v in &mut p.verts {
        *v += d;
    }
}

/// Points in angular order about their centre, counter-clockwise seen from +n.
fn order_ccw(pts: &[DVec3], mut idx: Vec<usize>, n: DVec3) -> Vec<usize> {
    let c = idx.iter().map(|&i| pts[i]).sum::<DVec3>() / idx.len() as f64;
    let (u, v) = plane_basis(n);
    let ang = |i: usize| {
        let d = pts[i] - c;
        d.dot(v).atan2(d.dot(u))
    };
    idx.sort_by(|&a, &b| ang(a).total_cmp(&ang(b)));
    idx
}

/// Keep only the vertices the faces use, renumbered.
fn compact(pts: &[DVec3], faces: Vec<Vec<usize>>) -> Polyhedron {
    let mut map = vec![usize::MAX; pts.len()];
    let mut verts = Vec::new();
    let mut out = Vec::with_capacity(faces.len());
    for f in faces {
        let mut g = Vec::with_capacity(f.len());
        for i in f {
            if map[i] == usize::MAX {
                map[i] = verts.len();
                verts.push(pts[i]);
            }
            g.push(map[i]);
        }
        out.push(g);
    }
    Polyhedron::new(verts, out)
}

/// Convex hull of points that are all its corners, coplanar faces merged.
fn hull(pts: &[DVec3]) -> Polyhedron {
    let n = pts.len();
    let scale = pts.iter().map(|p| p.length()).fold(0.0_f64, f64::max).max(1e-300);
    let eps = 1e-9 * scale;
    let mut planes: Vec<(DVec3, f64)> = Vec::new();
    let mut faces = Vec::new();
    for i in 0..n {
        for j in i + 1..n {
            for k in j + 1..n {
                let c = (pts[j] - pts[i]).cross(pts[k] - pts[i]);
                let len = c.length();
                if len < eps * scale {
                    continue;
                }
                let nu = c / len;
                let d = nu.dot(pts[i]);
                let (mut pos, mut neg) = (false, false);
                for q in pts {
                    let s = nu.dot(*q) - d;
                    if s > eps {
                        pos = true;
                    } else if s < -eps {
                        neg = true;
                    }
                    if pos && neg {
                        break;
                    }
                }
                if pos && neg {
                    continue;
                }
                let (nu, d) = if pos { (-nu, -d) } else { (nu, d) };
                if planes.iter().any(|(q, e)| (*q - nu).length() < 1e-7 && (e - d).abs() < 1e-7 * scale) {
                    continue;
                }
                planes.push((nu, d));
                let on: Vec<usize> = (0..n).filter(|&q| (nu.dot(pts[q]) - d).abs() <= eps).collect();
                faces.push(order_ccw(pts, on, nu));
            }
        }
    }
    compact(pts, faces)
}

/// Polar reciprocal about the sphere of radius `rho` at the origin.
fn polar(p: &Polyhedron, rho: f64) -> Polyhedron {
    let poles: Vec<DVec3> = (0..p.faces.len())
        .map(|f| {
            let pts = p.face_points(f);
            let n = unit_normal(&pts);
            n * (rho * rho / n.dot(centroid(&pts)))
        })
        .collect();
    hull(&poles)
}

fn edge_faces(p: &Polyhedron) -> HashMap<[usize; 2], Vec<usize>> {
    let mut map: HashMap<[usize; 2], Vec<usize>> = HashMap::new();
    for (fi, f) in p.faces.iter().enumerate() {
        for k in 0..f.len() {
            let (a, b) = (f[k], f[(k + 1) % f.len()]);
            map.entry([a.min(b), a.max(b)]).or_default().push(fi);
        }
    }
    map
}

/// Interior dihedral angle at every edge, with the side counts of its two faces.
fn dihedral_list(p: &Polyhedron) -> Vec<((usize, usize), f64)> {
    let mut ef: Vec<([usize; 2], Vec<usize>)> = edge_faces(p).into_iter().collect();
    ef.sort_by_key(|(e, _)| *e);
    let mut out = Vec::new();
    for (_, fs) in ef {
        if fs.len() != 2 {
            continue;
        }
        let ang = PI - face_normal(p, fs[0]).dot(face_normal(p, fs[1])).clamp(-1.0, 1.0).acos();
        let (k, l) = (p.faces[fs[0]].len(), p.faces[fs[1]].len());
        out.push(((k.min(l), k.max(l)), ang));
    }
    out
}

/// Distinct dihedral angles, labelled by the names of the two faces.
fn dihedral_named(p: &Polyhedron, name: impl Fn(usize) -> String) -> Vec<(String, f64)> {
    let mut ef: Vec<([usize; 2], Vec<usize>)> = edge_faces(p).into_iter().collect();
    ef.sort_by_key(|(e, _)| *e);
    let mut out: Vec<(String, f64)> = Vec::new();
    for (_, fs) in ef {
        if fs.len() != 2 {
            continue;
        }
        let ang = PI - face_normal(p, fs[0]).dot(face_normal(p, fs[1])).clamp(-1.0, 1.0).acos();
        let (x, y) = (name(fs[0]), name(fs[1]));
        let label = if x <= y { format!("{x}–{y}") } else { format!("{y}–{x}") };
        if !out.iter().any(|(l, a)| *l == label && (a - ang).abs() < 1e-9) {
            out.push((label, ang));
        }
    }
    out
}

/// Names faces "top" and "base" when they lie flat, otherwise by their kind.
fn role(p: &Polyhedron, f: usize) -> String {
    let z = face_normal(p, f).z;
    if z > 1.0 - 1e-9 {
        "top".into()
    } else if z < -1.0 + 1e-9 {
        "base".into()
    } else {
        word(p.faces[f].len()).into()
    }
}

/// One dihedral angle per pair of face kinds.
fn dihedral_kinds(p: &Polyhedron) -> Vec<((usize, usize), f64)> {
    let mut out: Vec<((usize, usize), f64)> = Vec::new();
    for (k, a) in dihedral_list(p) {
        if !out.iter().any(|(q, _)| *q == k) {
            out.push((k, a));
        }
    }
    out.sort_by(|x, y| x.0.cmp(&y.0));
    out
}

fn mean_midradius(p: &Polyhedron) -> f64 {
    let e = p.edges();
    e.iter().map(|&[i, j]| ((p.verts[i] + p.verts[j]) * 0.5).length()).sum::<f64>() / e.len() as f64
}

fn solid_built(p: &Polyhedron) -> Built {
    let mut b = Built::new(Kind::Space);
    p.mesh(&mut b.mesh);
    p.edge_lines(&mut b.lines);
    b.solid = true;
    b
}

fn counts(p: &Polyhedron, kinds: &str) -> Vec<Fact> {
    vec![
        Fact::count("Vertices", p.verts.len() as i64),
        Fact::count("Edges", p.edges().len() as i64),
        Fact::count("Faces", p.faces.len() as i64),
        Fact::count("Euler characteristic V − E + F", p.euler()),
        Fact::text("Faces by kind", kinds),
    ]
}

/// "2 pentagons, 5 squares" from the faces themselves.
fn kinds_text(p: &Polyhedron) -> String {
    let parts: Vec<String> = p.face_counts().iter().rev().map(|(s, c)| format!("{c} {}", polygon_name(*s, *c != 1))).collect();
    parts.join(", ")
}

// --------------------------------------------------------------- convex cells

/// A face of a convex cell, counter-clockwise from outside, with the id of
/// the plane it lies in (−1 for the starting box).
#[derive(Clone, Debug)]
struct CFace {
    pts: Vec<DVec3>,
    id: i32,
}

#[derive(Clone, Debug)]
struct Cell {
    faces: Vec<CFace>,
}

fn cut(p: DVec3, q: DVec3, sp: f64, sq: f64) -> DVec3 {
    // Always from the end below the plane, so both faces on an edge get the same point.
    let (a, b, sa, sb) = if sp < sq { (p, q, sp, sq) } else { (q, p, sq, sp) };
    a + (b - a) * (sa / (sa - sb))
}

fn uniq_tol(pts: Vec<DVec3>, tol: f64) -> Vec<DVec3> {
    let mut out: Vec<DVec3> = Vec::with_capacity(pts.len());
    for p in pts {
        if !out.iter().any(|q| (*q - p).length() <= tol) {
            out.push(p);
        }
    }
    out
}

impl Cell {
    fn cube(c: DVec3, h: f64) -> Cell {
        const Q: [[[f64; 3]; 4]; 6] = [
            [[1., -1., -1.], [1., 1., -1.], [1., 1., 1.], [1., -1., 1.]],
            [[-1., -1., -1.], [-1., -1., 1.], [-1., 1., 1.], [-1., 1., -1.]],
            [[-1., 1., -1.], [-1., 1., 1.], [1., 1., 1.], [1., 1., -1.]],
            [[-1., -1., -1.], [1., -1., -1.], [1., -1., 1.], [-1., -1., 1.]],
            [[-1., -1., 1.], [1., -1., 1.], [1., 1., 1.], [-1., 1., 1.]],
            [[-1., -1., -1.], [-1., 1., -1.], [1., 1., -1.], [1., -1., -1.]],
        ];
        Cell { faces: Q.iter().map(|f| CFace { pts: f.iter().map(|p| c + DVec3::from_array(*p) * h).collect(), id: -1 }).collect() }
    }

    /// The part with n·x ≤ d; the new face carries `id`. `None` when nothing
    /// of positive volume is left.
    fn clip(&self, n: DVec3, d: f64, id: i32, eps: f64) -> Option<Cell> {
        let (mut above, mut below) = (false, false);
        for f in &self.faces {
            for p in &f.pts {
                let s = n.dot(*p) - d;
                if s > eps {
                    above = true;
                } else if s < -eps {
                    below = true;
                }
            }
        }
        if !above {
            return Some(self.clone());
        }
        if !below {
            return None;
        }
        let mut faces = Vec::with_capacity(self.faces.len() + 1);
        let mut cap: Vec<DVec3> = Vec::new();
        for f in &self.faces {
            let k = f.pts.len();
            let s: Vec<f64> = f.pts.iter().map(|p| n.dot(*p) - d).collect();
            let mut pts: Vec<DVec3> = Vec::with_capacity(k + 2);
            for i in 0..k {
                let j = (i + 1) % k;
                if s[i] <= eps {
                    pts.push(f.pts[i]);
                    if s[i] >= -eps {
                        cap.push(f.pts[i]);
                    }
                }
                if (s[i] < -eps && s[j] > eps) || (s[i] > eps && s[j] < -eps) {
                    let x = cut(f.pts[i], f.pts[j], s[i], s[j]);
                    pts.push(x);
                    cap.push(x);
                }
            }
            if pts.len() >= 3 {
                faces.push(CFace { pts, id: f.id });
            }
        }
        let mut cap = uniq_tol(cap, eps * 10.0);
        if cap.len() >= 3 {
            let c = centroid(&cap);
            let (u, v) = plane_basis(n);
            let ang = |p: &DVec3| (*p - c).dot(v).atan2((*p - c).dot(u));
            cap.sort_by(|a, b| ang(a).total_cmp(&ang(b)));
            faces.push(CFace { pts: cap, id });
        }
        (faces.len() >= 4).then_some(Cell { faces })
    }

    fn volume(&self) -> f64 {
        let mut v = 0.0;
        for f in &self.faces {
            for i in 1..f.pts.len() - 1 {
                v += f.pts[0].dot(f.pts[i].cross(f.pts[i + 1]));
            }
        }
        v / 6.0
    }

    /// A point strictly inside: the mean of the corners.
    fn inner(&self) -> DVec3 {
        let (mut s, mut n) = (DVec3::ZERO, 0.0);
        for f in &self.faces {
            for p in &f.pts {
                s += *p;
                n += 1.0;
            }
        }
        s / n
    }

    fn reach(&self, from: DVec3) -> f64 {
        self.faces.iter().flat_map(|f| f.pts.iter()).map(|p| (*p - from).length()).fold(0.0, f64::max)
    }
}

/// A cell as a polyhedron: shared corners merged, corners in the middle of an edge dropped.
fn cell_poly(c: &Cell, tol: f64) -> Polyhedron {
    let mut verts: Vec<DVec3> = Vec::new();
    let mut faces: Vec<Vec<usize>> = Vec::new();
    for f in &c.faces {
        let mut l: Vec<usize> = Vec::new();
        for p in &f.pts {
            let i = match verts.iter().position(|q| (*q - *p).length() < tol) {
                Some(i) => i,
                None => {
                    verts.push(*p);
                    verts.len() - 1
                }
            };
            if l.last() != Some(&i) {
                l.push(i);
            }
        }
        while l.len() > 1 && l.first() == l.last() {
            l.pop();
        }
        if l.len() >= 3 {
            faces.push(l);
        }
    }
    let mut deg = vec![0usize; verts.len()];
    for f in &faces {
        for &i in f {
            deg[i] += 1;
        }
    }
    for f in &mut faces {
        f.retain(|&i| deg[i] >= 3);
    }
    faces.retain(|f| f.len() >= 3);
    compact(&verts, faces)
}

/// The Voronoi cell of `seed` among `pts`, by cutting a box with bisector planes.
fn voronoi(seed: DVec3, pts: &[DVec3], half: f64) -> Polyhedron {
    let mut others: Vec<DVec3> = pts.iter().copied().filter(|q| (*q - seed).length() > 1e-9).collect();
    others.sort_by(|a, b| (*a - seed).length().total_cmp(&(*b - seed).length()));
    let mut cell = Cell::cube(seed, half);
    for (i, q) in others.iter().enumerate() {
        let dv = *q - seed;
        let dist = dv.length();
        if dist > 2.0 * cell.reach(seed) + 1e-9 {
            break;
        }
        let n = dv / dist;
        if let Some(c) = cell.clip(n, n.dot((*q + seed) * 0.5), i as i32, 1e-12) {
            cell = c;
        }
    }
    cell_poly(&cell, 1e-9)
}

// ------------------------------------------------------------- star solids

/// Signed solid angle of the triangle a b c seen from the origin.
fn solid_angle(a: DVec3, b: DVec3, c: DVec3) -> f64 {
    let (la, lb, lc) = (a.length(), b.length(), c.length());
    let num = a.dot(b.cross(c));
    let den = la * lb * lc + a.dot(b) * lc + a.dot(c) * lb + b.dot(c) * la;
    2.0 * num.atan2(den)
}

/// Generalized winding number of the oriented (possibly star) faces about `x`.
fn winding(p: &Polyhedron, centers: &[DVec3], x: DVec3) -> f64 {
    let mut w = 0.0;
    for (f, face) in p.faces.iter().enumerate() {
        let c = centers[f] - x;
        for k in 0..face.len() {
            w += solid_angle(c, p.verts[face[k]] - x, p.verts[face[(k + 1) % face.len()]] - x);
        }
    }
    w / (4.0 * PI)
}

/// What a star polyhedron looks like as a solid.
struct Seen {
    /// Faces between cells with nonzero winding and cells with zero winding,
    /// counter-clockwise from outside, corners snapped together.
    polys: Vec<Vec<DVec3>>,
    ids: Vec<i32>,
    vol: f64,
    weighted: f64,
    cells: usize,
    kept: usize,
    windings: Vec<i64>,
}

/// Merge points closer than `tol` onto one representative.
fn snap(pts: &mut [DVec3], tol: f64) {
    let cell = tol * 4.0;
    let key = |p: DVec3| ((p.x / cell).floor() as i64, (p.y / cell).floor() as i64, (p.z / cell).floor() as i64);
    let mut grid: HashMap<(i64, i64, i64), Vec<DVec3>> = HashMap::new();
    for p in pts.iter_mut() {
        let k = key(*p);
        let mut found = None;
        'look: for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    if let Some(list) = grid.get(&(k.0 + dx, k.1 + dy, k.2 + dz)) {
                        if let Some(q) = list.iter().find(|q| (**q - *p).length() <= tol) {
                            found = Some(*q);
                            break 'look;
                        }
                    }
                }
            }
        }
        match found {
            Some(q) => *p = q,
            None => grid.entry(k).or_default().push(*p),
        }
    }
}

fn seen(star: &Polyhedron) -> Seen {
    let r = star.verts.iter().map(|v| v.length()).fold(0.0, f64::max);
    let eps = 1e-9 * r;
    let planes: Vec<(DVec3, f64)> = (0..star.faces.len())
        .map(|f| {
            let pts = star.face_points(f);
            let n = unit_normal(&pts);
            (n, n.dot(pts[0]))
        })
        .collect();
    let centers: Vec<DVec3> = (0..star.faces.len()).map(|f| centroid(&star.face_points(f))).collect();
    // Every face plane cuts every cell it crosses: the cells of the arrangement.
    let mut cells = vec![Cell::cube(DVec3::ZERO, 1.05 * r)];
    for (i, &(n, d)) in planes.iter().enumerate() {
        let mut next = Vec::with_capacity(cells.len() * 2);
        for c in &cells {
            next.extend(c.clip(n, d, i as i32, eps));
            next.extend(c.clip(-n, -d, i as i32, eps));
        }
        cells = next;
    }
    let wind: Vec<i64> = cells.iter().map(|c| winding(star, &centers, c.inner()).round() as i64).collect();
    let mut out = Seen { polys: Vec::new(), ids: Vec::new(), vol: 0.0, weighted: 0.0, cells: cells.len(), kept: 0, windings: Vec::new() };
    let delta = 1e-7 * r;
    for (c, &w) in cells.iter().zip(&wind) {
        if !out.windings.contains(&w) {
            out.windings.push(w);
        }
        let v = c.volume();
        out.weighted += w as f64 * v;
        if w == 0 {
            continue;
        }
        out.vol += v;
        out.kept += 1;
        for f in &c.faces {
            let n = unit_normal(&f.pts);
            if n == DVec3::ZERO {
                continue;
            }
            // Just across this face: is the neighbour empty?
            if winding(star, &centers, centroid(&f.pts) + n * delta).round() as i64 == 0 {
                out.polys.push(f.pts.clone());
                out.ids.push(f.id);
            }
        }
    }
    out.windings.sort();
    let mut flat: Vec<DVec3> = out.polys.iter().flatten().copied().collect();
    snap(&mut flat, 1e-7 * r);
    let mut k = 0;
    for poly in &mut out.polys {
        for p in poly.iter_mut() {
            *p = flat[k];
            k += 1;
        }
        poly.dedup();
        while poly.len() > 1 && poly.first() == poly.last() {
            poly.pop();
        }
    }
    out
}

fn on_segment(p: DVec3, s: DVec3, t: DVec3, tol: f64) -> bool {
    let d = t - s;
    let u = (p - s).dot(d) / d.length_squared();
    (-1e-9..=1.0 + 1e-9).contains(&u) && (s + d * u - p).length() <= tol
}

/// Creases of the visible surface that are not star edges.
fn creases(sn: &Seen, star: &Polyhedron, tol: f64) -> Vec<[DVec3; 2]> {
    type K = (u64, u64, u64);
    let key = |p: DVec3| (p.x.to_bits(), p.y.to_bits(), p.z.to_bits());
    let mut map: HashMap<(K, K), (DVec3, DVec3, Vec<i32>)> = HashMap::new();
    for (poly, &id) in sn.polys.iter().zip(&sn.ids) {
        for k in 0..poly.len() {
            let (p, q) = (poly[k], poly[(k + 1) % poly.len()]);
            let (kp, kq) = (key(p), key(q));
            let e = if kp < kq { (kp, kq) } else { (kq, kp) };
            map.entry(e).or_insert((p, q, Vec::new())).2.push(id);
        }
    }
    let star_edges: Vec<(DVec3, DVec3)> = star.edges().iter().map(|&[i, j]| (star.verts[i], star.verts[j])).collect();
    let mut out: Vec<(K, K, [DVec3; 2])> = Vec::new();
    for (e, (p, q, ids)) in map {
        if ids.len() == 2 && ids[0] != ids[1] && !star_edges.iter().any(|(s, t)| on_segment(p, *s, *t, tol) && on_segment(q, *s, *t, tol)) {
            out.push((e.0, e.1, [p, q]));
        }
    }
    out.sort_by(|a, b| (a.0, a.1).cmp(&(b.0, b.1)));
    out.into_iter().map(|x| x.2).collect()
}

// ---------------------------------------------------------------- the specs

fn sp(id: &'static str, name: &'static str, family: &'static str, also: &'static [&'static str], aka: &'static [&'static str], about: &'static str, params: Vec<Param>, build: fn(&P) -> Built) -> Spec {
    Spec { id, name, family, also, aka, about, kind: Kind::Space, params, build }
}

fn edge(v: f64) -> Param {
    Param::num("a", "Edge length", 0.1, 10.0, 0.01, v)
}

fn len(key: &'static str, name: &'static str, v: f64) -> Param {
    Param::num(key, name, 0.1, 10.0, 0.01, v)
}

pub fn specs() -> Vec<Spec> {
    let mut v = Vec::new();
    for (k, d) in PLATS.iter().enumerate() {
        v.push(sp(d.id, d.name, d.family, d.also, d.aka, d.about, vec![edge(d.a)], PLAT_BUILD[k]));
    }
    v.extend([
        sp("cuboid", "Cuboid", BASIC, &[PRISMS], &["rectangular prism", "box", "rectangular cuboid", "rectangular parallelepiped"],
            "A box: six rectangular faces meeting at right angles, opposite faces equal and parallel.",
            vec![len("l", "Length", 2.4), len("w", "Width", 1.6), len("h", "Height", 1.2)], cuboid),
        sp("pyramid", "Pyramid", BASIC, &[PRISMS], &["regular pyramid", "polygonal pyramid"],
            "A regular polygon joined to a point above its centre by triangles. With a square base and every edge equal the triangles are equilateral.",
            vec![Param::int("n", "Sides of the base", 3, 20, 4), len("a", "Base edge", 2.0), len("h", "Height", SQRT_2)], pyramid),
        sp("triangular-prism", "Triangular prism", BASIC, &[PRISMS], &["trigonal prism"],
            "Two equal triangles joined by three rectangles. With square sides it is a uniform polyhedron.",
            vec![edge(2.0), len("h", "Height", 2.0)], triangular_prism),
        sp("prism", "Prism", PRISMS, &[], &["uniform prism", "n-gonal prism", "polygonal prism"],
            "Two equal regular polygons in parallel planes joined by a band of rectangles. With square sides it is a uniform polyhedron.",
            vec![Param::int("n", "Sides", 3, 24, 8), edge(1.0), len("h", "Height", 1.5)], prism),
        sp("pentagonal-prism", "Pentagonal prism", PRISMS, &[], &[],
            "Two regular pentagons joined by five rectangles; with square sides it is uniform.",
            vec![edge(1.4), len("h", "Height", 1.4)], pentagonal_prism),
        sp("hexagonal-prism", "Hexagonal prism", PRISMS, &[], &[],
            "Two regular hexagons joined by six rectangles; with square sides it is uniform. Pencils and basalt columns take this shape.",
            vec![edge(1.2), len("h", "Height", 1.2)], hexagonal_prism),
        sp("antiprism", "Antiprism", PRISMS, &[], &["uniform antiprism", "n-gonal antiprism"],
            "Two equal regular polygons, one turned half a side against the other, joined by a band of equilateral triangles. The triangular antiprism is the octahedron.",
            vec![Param::int("n", "Sides", 3, 24, 5), edge(1.6)], antiprism),
        sp("parallelepiped", "Parallelepiped", PRISMS, &[], &[],
            "Six parallelograms, opposite ones equal and parallel: the solid spanned by three edge vectors. Its volume is the absolute value of their triple product.",
            vec![len("a", "Edge a", 2.0), len("b", "Edge b", 1.6), len("c", "Edge c", 1.4),
                Param::num("alpha", "Angle α between b and c (°)", 30.0, 150.0, 0.5, 70.0),
                Param::num("beta", "Angle β between a and c (°)", 30.0, 150.0, 0.5, 80.0),
                Param::num("gamma", "Angle γ between a and b (°)", 30.0, 150.0, 0.5, 65.0)], parallelepiped),
        sp("rhombohedron", "Rhombohedron", PRISMS, &[], &["rhombic hexahedron", "trigonal trapezohedron"],
            "A parallelepiped whose six faces are equal rhombi, all three angles at one corner equal. At 90° it is a cube; calcite splits into rhombohedra.",
            vec![edge(1.8), Param::num("angle", "Face angle at the apex (°)", 20.0, 115.0, 0.5, 60.0)], rhombohedron),
        sp("frustum", "Frustum", PRISMS, &[], &["truncated pyramid", "frustum of a pyramid", "conical frustum", "frustum of a cone"],
            "What is left of a pyramid or a cone when the top is cut off by a plane parallel to the base. Its volume is h/3 · (A₁ + A₂ + √(A₁A₂)).",
            vec![Param::int("n", "Sides", 3, 24, 4), Param::toggle("round", "Round (a cone)", false), len("r1", "Bottom radius", 1.4), len("r2", "Top radius", 0.7), len("h", "Height", 1.5)], frustum),
        sp("wedge", "Wedge", PRISMS, &[], &[],
            "A rectangular base and a ridge parallel to one side of it, joined by two trapezoids and two triangles: five faces, nine edges, six vertices.",
            vec![len("a", "Base length", 2.4), len("b", "Base width", 1.6), len("c", "Ridge length", 1.2), len("h", "Height", 1.2)], wedge),
        sp("bipyramid", "Bipyramid", PRISMS, &[], &["dipyramid", "double pyramid"],
            "Two pyramids joined base to base: 2n triangles. The square bipyramid with every edge equal is the octahedron.",
            vec![Param::int("n", "Sides of the middle polygon", 3, 20, 5), edge(1.4), len("h", "Height of each apex", 1.2)], bipyramid),
        sp("trapezohedron", "Trapezohedron", PRISMS, &[], &["antidipyramid", "deltohedron"],
            "The dual of the antiprism: 2n kites meeting along a zigzag around the middle. Each kite is flat. The ten-sided die is the pentagonal trapezohedron.",
            vec![Param::int("n", "Sides", 3, 12, 5), len("h", "Height", 3.0)], trapezohedron),
        sp("cupola", "Cupola", PRISMS, &[], &[],
            "An n-gon above a 2n-gon, joined by alternating squares and triangles. With every edge equal these are the Johnson solids J3, J4 and J5.",
            vec![Param::choice("kind", "Kind", &["Triangular", "Square", "Pentagonal"], 2), edge(1.2)], cupola),
        sp("rotunda", "Rotunda", PRISMS, &[], &[],
            "A pentagon above a decagon, joined by ten triangles and five pentagons: half of an icosidodecahedron (Johnson solid J6).",
            vec![edge(1.0)], rotunda),
        sp("prismatoid", "Prismatoid", PRISMS, &[], &[],
            "Any polyhedron whose corners all lie in two parallel planes. Its volume is h/6 · (A₁ + 4M + A₂), where M is the area of the cross-section halfway up.",
            vec![Param::int("n1", "Sides below", 3, 12, 4), Param::int("n2", "Sides above", 3, 12, 3), len("r1", "Radius below", 1.4), len("r2", "Radius above", 0.9), len("h", "Height", 1.5),
                Param::num("twist", "Turn of the top (°)", 0.0, 120.0, 0.5, 0.0)], prismatoid),
    ]);
    for (k, d) in ARCHS.iter().enumerate() {
        let mut params = vec![edge(d.a)];
        if d.snub {
            params.push(Param::choice("hand", "Hand", &["Left", "Right"], 0));
        }
        v.push(sp(d.id, d.name, ARCH, &[], d.aka, d.about, params, ARCH_BUILD[k]));
    }
    for (k, d) in CATS.iter().enumerate() {
        let mut params = vec![len("a", "Shortest edge", d.a)];
        if ARCHS[d.arch].snub {
            params.push(Param::choice("hand", "Hand", &["Left", "Right"], 0));
        }
        v.push(sp(d.id, d.name, CATALAN, &[], d.aka, d.about, params, CAT_BUILD[k]));
    }
    for (k, d) in KPS.iter().enumerate() {
        v.push(sp(d.id, d.name, KEPLER, &[], d.aka, d.about, vec![edge(d.a)], KP_BUILD[k]));
    }
    v.extend([
        sp("scutoid", "Scutoid", OTHER, &[], &[],
            "A solid between two parallel planes with a pentagon on one and a hexagon on the other; one side edge forks in a Y, adding a triangle. Cells in curved skin take this shape. Here it is the Voronoi cell of one seed among seven, cut by the two planes, so every face is flat.",
            vec![len("r", "Radius of the pentagon", 1.0), len("h", "Height", 2.0), Param::num("y", "Height of the Y corner (share of h)", 0.1, 0.9, 0.01, 0.5),
                Param::num("cut", "Length of the new edge (share of a side)", 0.15, 0.85, 0.01, 0.45)], scutoid),
        sp("kelvin-cell", "Kelvin cell", OTHER, &[], &["Kelvin's tetrakaidecahedron", "Kelvin foam", "Kelvin structure", "body-centred cubic Voronoi cell"],
            "The Voronoi cell of the body-centred cubic lattice: a truncated octahedron, 6 squares and 8 hexagons. Kelvin proposed (1887) this packing, with slightly curved hexagons, as the foam of equal cells with least wall area.",
            vec![edge(1.0), Param::choice("show", "Show", &["One cell", "Eight cells"], 0), Param::num("gap", "Spread", 0.0, 0.5, 0.01, 0.0)], kelvin),
        sp("weaire-phelan-structure", "Weaire–Phelan structure", OTHER, &[], &["Weaire-Phelan foam", "Weaire–Phelan foam", "A15 Voronoi tessellation"],
            "Weaire and Phelan's foam (1993): two kinds of equal-volume cell, a pentagonal dodecahedron and a 14-faced cell, 8 to a cube in the A15 arrangement, with less wall area than Kelvin's foam. Shown flat-faced: the Voronoi cells of the A15 lattice.",
            vec![len("l", "Cube edge", 2.0), Param::choice("show", "Show", &["Eight cells of one cube", "Dodecahedral cell", "14-faced cell"], 0), Param::num("gap", "Spread", 0.0, 0.5, 0.01, 0.0)], weaire_phelan),
    ]);
    v
}

// ------------------------------------------------------- basic and prisms

/// Corners of a regular n-gon of circumradius r in the plane z,
/// counter-clockwise from above, one edge facing −y before `turn`.
fn ring(n: usize, r: f64, z: f64, turn: f64) -> Vec<DVec3> {
    let ph = -FRAC_PI_2 + PI / n as f64 + turn;
    (0..n)
        .map(|i| {
            let t = ph + TAU * i as f64 / n as f64;
            DVec3::new(r * t.cos(), r * t.sin(), z)
        })
        .collect()
}

fn circumradius_of(n: usize, a: f64) -> f64 {
    a / (2.0 * (PI / n as f64).sin())
}

fn apothem_of(n: usize, a: f64) -> f64 {
    a / (2.0 * (PI / n as f64).tan())
}

fn ngon_area(n: usize, a: f64) -> f64 {
    n as f64 * a * a / (4.0 * (PI / n as f64).tan())
}

/// Area of the regular n-gon with edge a, as on paper.
fn ngon_area_text(n: usize) -> String {
    match n {
        3 => "√3/4 · a²".into(),
        4 => "a²".into(),
        5 => "√(25 + 10√5)/4 · a²".into(),
        6 => "3√3/2 · a²".into(),
        8 => "2(1 + √2) · a²".into(),
        10 => "5√(5 + 2√5)/2 · a²".into(),
        12 => "3(2 + √3) · a²".into(),
        _ => format!("{n}a²/(4 tan(π/{n}))"),
    }
}

/// Two rings joined side by side: a prism or frustum.
fn banded(bottom: Vec<DVec3>, top: Vec<DVec3>) -> Polyhedron {
    let n = bottom.len();
    let mut verts = bottom;
    verts.extend(top);
    let mut faces = vec![(0..n).rev().collect::<Vec<_>>(), (n..2 * n).collect()];
    for i in 0..n {
        faces.push(vec![i, (i + 1) % n, n + (i + 1) % n, n + i]);
    }
    Polyhedron::new(verts, faces)
}

fn prism_built(n: usize, a: f64, h: f64) -> Built {
    let r = circumradius_of(n, a);
    let poly = banded(ring(n, r, -h / 2.0, 0.0), ring(n, r, h / 2.0, 0.0));
    let mut b = solid_built(&poly);
    let square = (h - a).abs() < 1e-9 * a;
    let kinds = format!("2 {}, {n} {}", polygon_name(n, true), if square { "squares" } else { "rectangles" });
    b.facts = counts(&poly, &kinds);
    let base = ngon_area(n, a);
    let bt = ngon_area_text(n);
    b.fact(Fact::area("Base area", base).exact(&bt));
    b.fact(Fact::area("Side area", n as f64 * a * h).exact(&format!("{n}ah")));
    b.fact(Fact::area("Surface area", 2.0 * base + n as f64 * a * h).exact(&format!("2 · {bt} + {n}ah")));
    b.fact(Fact::vol("Volume", base * h).exact(&format!("{bt} · h")));
    b.fact(Fact::len("Circumradius", (r * r + h * h / 4.0).sqrt()).exact(&format!("√(R² + h²/4), R = a/(2 sin(π/{n}))")));
    b.fact(Fact::deg("Dihedral angle, base–side", FRAC_PI_2).exact("π/2"));
    b.fact(Fact::deg("Dihedral angle, side–side", PI * (n as f64 - 2.0) / n as f64).exact(&format!("{}π/{n}", n - 2)));
    b.fact(Fact::text("Symmetry", &format!("D{n}h (order {})", 4 * n)));
    b.fact(Fact::text("Dual", &format!("{n}-gonal bipyramid")));
    b
}

fn triangular_prism(p: &P) -> Built {
    prism_built(3, p.f("a"), p.f("h"))
}

fn prism(p: &P) -> Built {
    prism_built(p.u("n"), p.f("a"), p.f("h"))
}

fn pentagonal_prism(p: &P) -> Built {
    prism_built(5, p.f("a"), p.f("h"))
}

fn hexagonal_prism(p: &P) -> Built {
    prism_built(6, p.f("a"), p.f("h"))
}

/// The box on three edge vectors, centred at the origin.
fn spanned(ea: DVec3, eb: DVec3, ec: DVec3) -> Polyhedron {
    let c = (ea + eb + ec) * 0.5;
    let verts: Vec<DVec3> = (0..8).map(|i| ea * (i & 1) as f64 + eb * ((i >> 1) & 1) as f64 + ec * ((i >> 2) & 1) as f64 - c).collect();
    let faces = vec![vec![0, 2, 3, 1], vec![4, 5, 7, 6], vec![0, 1, 5, 4], vec![2, 6, 7, 3], vec![0, 4, 6, 2], vec![1, 3, 7, 5]];
    Polyhedron::new(verts, faces)
}

fn cuboid(p: &P) -> Built {
    let (l, w, h) = (p.f("l"), p.f("w"), p.f("h"));
    let poly = spanned(DVec3::X * l, DVec3::Y * w, DVec3::Z * h);
    let mut b = solid_built(&poly);
    b.facts = counts(&poly, "6 rectangles");
    b.fact(Fact::vol("Volume", l * w * h).exact("lwh"));
    b.fact(Fact::area("Surface area", 2.0 * (l * w + l * h + w * h)).exact("2(lw + lh + wh)"));
    b.fact(Fact::len("Space diagonal", (l * l + w * w + h * h).sqrt()).exact("√(l² + w² + h²)"));
    b.fact(Fact::deg("Dihedral angle", FRAC_PI_2).exact("π/2"));
    b.fact(Fact::text("Symmetry", "D2h (order 8) when the three edges differ"));
    b
}

/// The three edge vectors of a parallelepiped with face angles α (b, c), β (a, c), γ (a, b).
fn spanning_vectors(a: f64, b: f64, c: f64, al: f64, be: f64, ga: f64) -> (DVec3, DVec3, DVec3) {
    let (ca, cb, cg, sg) = (al.cos(), be.cos(), ga.cos(), ga.sin());
    let cy = (ca - cb * cg) / sg;
    let cz = (1.0 - cb * cb - cy * cy).max(0.0).sqrt();
    (DVec3::new(a, 0.0, 0.0), DVec3::new(b * cg, b * sg, 0.0), DVec3::new(c * cb, c * cy, c * cz))
}

fn gram(al: f64, be: f64, ga: f64) -> f64 {
    let (ca, cb, cg) = (al.cos(), be.cos(), ga.cos());
    1.0 + 2.0 * ca * cb * cg - ca * ca - cb * cb - cg * cg
}

fn parallelepiped(p: &P) -> Built {
    let (a, bb, c) = (p.f("a"), p.f("b"), p.f("c"));
    let mut ang = [p.f("alpha").to_radians(), p.f("beta").to_radians(), p.f("gamma").to_radians()];
    let mut moved = false;
    // Three angles meet at a corner only when the Gram determinant is positive;
    // otherwise move them toward 90° until it is.
    if gram(ang[0], ang[1], ang[2]) < 0.02 {
        let (mut lo, mut hi) = (0.0, 1.0);
        let at = |s: f64| ang.map(|x| FRAC_PI_2 + s * (x - FRAC_PI_2));
        for _ in 0..60 {
            let s = 0.5 * (lo + hi);
            let t = at(s);
            if gram(t[0], t[1], t[2]) >= 0.02 {
                lo = s;
            } else {
                hi = s;
            }
        }
        ang = at(lo);
        moved = true;
    }
    let [al, be, ga] = ang;
    let (ea, eb, ec) = spanning_vectors(a, bb, c, al, be, ga);
    let poly = spanned(ea, eb, ec);
    let mut b = solid_built(&poly);
    b.facts = counts(&poly, "6 parallelograms");
    let w = gram(al, be, ga).sqrt();
    b.fact(Fact::vol("Volume", a * bb * c * w).exact("abc · √(1 + 2 cos α cos β cos γ − cos²α − cos²β − cos²γ)"));
    b.fact(Fact::area("Surface area", 2.0 * (a * bb * ga.sin() + bb * c * al.sin() + a * c * be.sin())).exact("2(ab sin γ + bc sin α + ca sin β)"));
    for (name, d) in [("Diagonal a + b + c", ea + eb + ec), ("Diagonal a + b − c", ea + eb - ec), ("Diagonal a − b + c", ea - eb + ec), ("Diagonal −a + b + c", eb + ec - ea)] {
        b.fact(Fact::len(name, d.length()).exact("√(|a|² + |b|² + |c|² ± 2(…))"));
    }
    b.fact(Fact::text("Symmetry", "Ci, a centre of inversion (order 2)"));
    if moved {
        b.fact(Fact::deg("Angle α used", al));
        b.fact(Fact::deg("Angle β used", be));
        b.fact(Fact::deg("Angle γ used", ga));
        b.note("Those three angles cannot meet at a corner (each must be less than the sum of the other two, and all three less than 360°); they were moved toward 90° until they can.");
    }
    b
}

fn rhombohedron(p: &P) -> Built {
    let a = p.f("a");
    let t = p.f("angle").to_radians();
    let (ea, eb, ec) = spanning_vectors(a, a, a, t, t, t);
    let poly = spanned(ea, eb, ec);
    let mut b = solid_built(&poly);
    b.facts = counts(&poly, "6 equal rhombi");
    let c = t.cos();
    b.fact(Fact::vol("Volume", a * a * a * (1.0 - c) * (1.0 + 2.0 * c).sqrt()).exact("(1 − cos θ)√(1 + 2 cos θ) · a³"));
    b.fact(Fact::area("Surface area", 6.0 * a * a * t.sin()).exact("6 sin θ · a²"));
    b.fact(Fact::len("Diagonal along the 3-fold axis", (ea + eb + ec).length()).exact("√(3 + 6 cos θ) · a"));
    b.fact(Fact::len("Other diagonals", (ea + eb - ec).length()).exact("√(3 − 2 cos θ) · a"));
    b.fact(Fact::len("Face diagonal through the apex", 2.0 * a * (t / 2.0).cos()).exact("2 cos(θ/2) · a"));
    b.fact(Fact::len("Other face diagonal", 2.0 * a * (t / 2.0).sin()).exact("2 sin(θ/2) · a"));
    let psi = (c / (1.0 + c)).acos();
    b.fact(Fact::deg("Dihedral angle at the edges from an apex", psi).exact("arccos(cos θ / (1 + cos θ))"));
    b.fact(Fact::deg("Dihedral angle at the other edges", PI - psi).exact("π − arccos(cos θ / (1 + cos θ))"));
    b.fact(Fact::text("Symmetry", "D3d (order 12); a cube at θ = 90°"));
    b
}

fn pyramid(p: &P) -> Built {
    let (n, a, h) = (p.u("n"), p.f("a"), p.f("h"));
    let r = circumradius_of(n, a);
    let ap = apothem_of(n, a);
    let mut verts = ring(n, r, -h / 2.0, 0.0);
    verts.push(DVec3::new(0.0, 0.0, h / 2.0));
    let mut faces = vec![(0..n).rev().collect::<Vec<_>>()];
    for i in 0..n {
        faces.push(vec![i, (i + 1) % n, n]);
    }
    let poly = Polyhedron::new(verts, faces);
    let mut b = solid_built(&poly);
    b.facts = counts(&poly, &format!("1 {}, {n} triangles", polygon_name(n, false)));
    let base = ngon_area(n, a);
    let slant = (ap * ap + h * h).sqrt();
    let side = (r * r + h * h).sqrt();
    b.fact(Fact::area("Base area", base).exact(&ngon_area_text(n)));
    b.fact(Fact::len("Slant height", slant).exact("√(ρ² + h²), ρ = apothem of the base"));
    b.fact(Fact::len("Side edge", side).exact("√(R² + h²), R = circumradius of the base"));
    b.fact(Fact::area("Side area", n as f64 * a * slant / 2.0).exact("n · a · slant / 2"));
    b.fact(Fact::area("Surface area", base + n as f64 * a * slant / 2.0).exact("base + side area"));
    b.fact(Fact::vol("Volume", base * h / 3.0).exact("base area · h / 3"));
    b.fact(Fact::deg("Dihedral angle, base–side", h.atan2(ap)).exact("arctan(h/ρ)"));
    // Faces 1 and 2 are neighbouring sides.
    b.fact(Fact::deg("Dihedral angle, side–side", PI - face_normal(&poly, 1).dot(face_normal(&poly, 2)).clamp(-1.0, 1.0).acos()));
    b.fact(Fact::deg("Angle at the apex of each side", 2.0 * (a / 2.0).atan2(slant)).exact("2 arctan(a / (2 · slant))"));
    b.fact(Fact::text("Symmetry", &format!("C{n}v (order {})", 2 * n)));
    b.fact(Fact::text("Dual", "a pyramid of the same kind (pyramids are self-dual)"));
    if (side - a).abs() < 1e-9 * a {
        b.note("Every edge is equal, so the sides are equilateral triangles.");
    }
    b
}

fn bipyramid(p: &P) -> Built {
    let (n, a, h) = (p.u("n"), p.f("a"), p.f("h"));
    let r = circumradius_of(n, a);
    let ap = apothem_of(n, a);
    let mut verts = ring(n, r, 0.0, 0.0);
    verts.push(DVec3::new(0.0, 0.0, h));
    verts.push(DVec3::new(0.0, 0.0, -h));
    let mut faces = Vec::new();
    for i in 0..n {
        faces.push(vec![i, (i + 1) % n, n]);
        faces.push(vec![(i + 1) % n, i, n + 1]);
    }
    let poly = Polyhedron::new(verts, faces);
    let mut b = solid_built(&poly);
    b.facts = counts(&poly, &format!("{} triangles", 2 * n));
    let slant = (ap * ap + h * h).sqrt();
    b.fact(Fact::len("Edge to an apex", (r * r + h * h).sqrt()).exact("√(R² + h²)"));
    b.fact(Fact::area("Surface area", n as f64 * a * slant).exact("n · a · √(ρ² + h²)"));
    b.fact(Fact::vol("Volume", 2.0 * ngon_area(n, a) * h / 3.0).exact(&format!("2/3 · {} · h", ngon_area_text(n))));
    b.fact(Fact::deg("Dihedral angle at the middle", 2.0 * h.atan2(ap)).exact("2 arctan(h/ρ)"));
    // Faces 0 and 2 are neighbours around the upper apex.
    b.fact(Fact::deg("Dihedral angle at an apex edge", PI - face_normal(&poly, 0).dot(face_normal(&poly, 2)).clamp(-1.0, 1.0).acos()));
    b.fact(Fact::text("Symmetry", &format!("D{n}h (order {})", 4 * n)));
    b.fact(Fact::text("Dual", &format!("{n}-gonal prism")));
    b
}

fn antiprism_height(n: usize, a: f64) -> f64 {
    a * (1.0 - 1.0 / (4.0 * (PI / (2.0 * n as f64)).cos().powi(2))).sqrt()
}

fn antiprism_poly(n: usize, a: f64) -> Polyhedron {
    let r = circumradius_of(n, a);
    let h = antiprism_height(n, a);
    let mut verts = ring(n, r, -h / 2.0, 0.0);
    verts.extend(ring(n, r, h / 2.0, PI / n as f64));
    let mut faces = vec![(0..n).rev().collect::<Vec<_>>(), (n..2 * n).collect()];
    for i in 0..n {
        let j = (i + 1) % n;
        faces.push(vec![i, j, n + i]);
        faces.push(vec![n + i, j, n + j]);
    }
    Polyhedron::new(verts, faces)
}

fn antiprism(p: &P) -> Built {
    let (n, a) = (p.u("n"), p.f("a"));
    let poly = antiprism_poly(n, a);
    let mut b = solid_built(&poly);
    b.facts = counts(&poly, &format!("2 {}, {} equilateral triangles", polygon_name(n, true), 2 * n));
    let nf = n as f64;
    let c = (PI / (2.0 * nf)).cos();
    let vol = nf * (4.0 * c * c - 1.0).sqrt() * (3.0 * PI / (2.0 * nf)).sin() / (12.0 * (PI / nf).sin().powi(2));
    let area = nf / 2.0 * (1.0 / (PI / nf).tan() + S3);
    b.fact(Fact::len("Height", antiprism_height(n, a)).exact(&format!("√(1 − 1/(4 cos²(π/{}))) · a", 2 * n)));
    b.fact(Fact::area("Surface area", area * a * a).exact(&format!("{n}/2 · (cot(π/{n}) + √3) · a²")));
    b.fact(Fact::vol("Volume", vol * a * a * a).exact(&format!("{n}√(4 cos²(π/{}) − 1) sin(3π/{}) / (12 sin²(π/{n})) · a³", 2 * n, 2 * n)));
    let r = circumradius_of(n, a);
    let h = antiprism_height(n, a);
    b.fact(Fact::len("Circumradius", (r * r + h * h / 4.0).sqrt()).exact("√(R² + h²/4)"));
    let name = |f: usize| if role(&poly, f) == "triangle" { "triangle".to_string() } else { "base".to_string() };
    for (label, ang) in dihedral_named(&poly, name) {
        b.fact(Fact::deg(&format!("Dihedral angle, {label}"), ang));
    }
    b.fact(Fact::text("Symmetry", &format!("D{n}d (order {})", 4 * n)));
    b.fact(Fact::text("Dual", &format!("{n}-gonal trapezohedron")));
    b
}

/// The n-gonal trapezohedron as the polar dual of the uniform antiprism, apex to apex height 2.
fn trapezohedron_poly(n: usize) -> Polyhedron {
    let anti = antiprism_poly(n, 1.0);
    let rr = anti.verts.iter().map(|v| v.length()).fold(0.0, f64::max);
    let mut t = polar(&anti, rr);
    let top = t.verts.iter().map(|v| v.z.abs()).fold(0.0, f64::max);
    t.scale(1.0 / top);
    t
}

fn trapezohedron(p: &P) -> Built {
    let (n, h) = (p.u("n"), p.f("h"));
    let mut poly = trapezohedron_poly(n);
    poly.scale(h / 2.0);
    let mut b = solid_built(&poly);
    b.facts = counts(&poly, &format!("{} kites", 2 * n));
    let (lo, hi) = poly.edge_range();
    b.fact(Fact::len("Short edge", lo));
    b.fact(Fact::len("Long edge", hi));
    // Kite angles from the first face: at the apex, the two sides, the far corner.
    let f = &poly.faces[0];
    let pts = poly.face_points(0);
    let apex_k = (0..f.len()).max_by(|&i, &j| pts[i].z.abs().total_cmp(&pts[j].z.abs())).unwrap_or(0);
    let angle_at = |k: usize| {
        let (a, c, d) = (pts[(k + f.len() - 1) % f.len()], pts[k], pts[(k + 1) % f.len()]);
        (a - c).angle_between(d - c)
    };
    b.fact(Fact::deg("Kite angle at an apex", angle_at(apex_k)));
    b.fact(Fact::deg("Kite angles at the sides", angle_at((apex_k + 1) % 4)));
    b.fact(Fact::deg("Kite angle at the middle", angle_at((apex_k + 2) % 4)));
    let ar = circumradius_of(n, 1.0);
    let ah = antiprism_height(n, 1.0);
    let rr = ar * ar + ah * ah / 4.0;
    b.fact(Fact::deg("Dihedral angle (every edge)", (-1.0 + 1.0 / (2.0 * rr)).acos()).exact("arccos(−1 + a²/(2R²)), a and R the edge and circumradius of the uniform antiprism"));
    b.fact(Fact::area("Surface area", poly.area()));
    b.fact(Fact::vol("Volume", poly.volume()));
    b.fact(Fact::text("Symmetry", &format!("D{n}d (order {})", 4 * n)));
    b.fact(Fact::text("Dual", &format!("{n}-gonal antiprism")));
    b.note("Built as the polar reciprocal of the uniform antiprism, so every kite is exactly flat; area and volume come from those exact corners.");
    b
}

fn cupola_poly(n: usize, a: f64) -> Polyhedron {
    let h = a * (1.0 - 1.0 / (4.0 * (PI / n as f64).sin().powi(2))).sqrt();
    let mut pts = ring(n, circumradius_of(n, a), h / 2.0, 0.0);
    pts.extend(ring(2 * n, circumradius_of(2 * n, a), -h / 2.0, PI / n as f64));
    hull(&pts)
}

fn cupola(p: &P) -> Built {
    let k = p.u("kind").min(2);
    let n = k + 3;
    let a = p.f("a");
    let poly = cupola_poly(n, a);
    let mut b = solid_built(&poly);
    let (kinds, area, vol, height, j) = match n {
        3 => ("4 triangles, 3 squares, 1 hexagon", m(3.0 + 2.5 * S3, "3 + 5√3/2"), m(5.0 * S2 / 6.0, "5√2/6"), m(S6 / 3.0, "√6/3"), "J3"),
        4 => ("4 triangles, 5 squares, 1 octagon", m(7.0 + 2.0 * S2 + S3, "7 + 2√2 + √3"), m(1.0 + 2.0 * S2 / 3.0, "1 + 2√2/3"), m(S2 / 2.0, "√2/2"), "J4"),
        _ => ("5 triangles, 5 squares, 1 pentagon, 1 decagon", m((20.0 + 5.0 * S3 + (725.0 + 310.0 * S5).sqrt()) / 4.0, "(20 + 5√3 + √(725 + 310√5))/4"), m((5.0 + 4.0 * S5) / 6.0, "(5 + 4√5)/6"), m(((5.0 - S5) / 10.0).sqrt(), "√((5 − √5)/10)"), "J5"),
    };
    b.facts = counts(&poly, kinds);
    b.fact(flen("Height", height, a));
    b.fact(farea("Surface area", area, a));
    b.fact(fvol("Volume", vol, a));
    for (label, ang) in dihedral_named(&poly, |f| role(&poly, f)) {
        b.fact(Fact::deg(&format!("Dihedral angle, {label}"), ang));
    }
    b.fact(Fact::text("Symmetry", &format!("C{n}v (order {})", 2 * n)));
    b.fact(Fact::text("Johnson solid", j));
    b
}

fn rotunda_poly(a: f64) -> Polyhedron {
    let mut ido = arch_poly(7, false);
    let f = (0..ido.faces.len()).find(|&f| ido.faces[f].len() == 5).unwrap_or(0);
    let q = DQuat::from_rotation_arc(face_normal(&ido, f), DVec3::Z);
    turn(&mut ido, q);
    let pts: Vec<DVec3> = ido.verts.iter().filter(|v| v.z > -1e-9).map(|v| DVec3::new(v.x, v.y, if v.z.abs() < 1e-9 { 0.0 } else { v.z })).collect();
    let mut poly = hull(&pts);
    poly.scale(a);
    let top = poly.verts.iter().map(|v| v.z).fold(0.0, f64::max);
    shift(&mut poly, DVec3::new(0.0, 0.0, -top / 2.0));
    poly
}

fn rotunda(p: &P) -> Built {
    let a = p.f("a");
    let poly = rotunda_poly(a);
    let mut b = solid_built(&poly);
    b.facts = counts(&poly, "10 triangles, 6 pentagons, 1 decagon");
    b.fact(flen("Height", m(((5.0 + 2.0 * S5) / 5.0).sqrt(), "√((5 + 2√5)/5)"), a));
    b.fact(farea("Surface area", m((5.0 * S3 + (650.0 + 290.0 * S5).sqrt()) / 2.0, "(5√3 + √(650 + 290√5))/2"), a));
    b.fact(fvol("Volume", m((45.0 + 17.0 * S5) / 12.0, "(45 + 17√5)/12"), a));
    for (label, ang) in dihedral_named(&poly, |f| role(&poly, f)) {
        b.fact(Fact::deg(&format!("Dihedral angle, {label}"), ang));
    }
    b.fact(Fact::text("Symmetry", "C5v (order 10)"));
    b.fact(Fact::text("Johnson solid", "J6, the pentagonal rotunda"));
    b
}

/// Area of the cross-section halfway up a solid whose corners lie in two planes.
fn mid_section(poly: &Polyhedron) -> f64 {
    let mut pts: Vec<DVec3> = Vec::new();
    for [i, j] in poly.edges() {
        let (p, q) = (poly.verts[i], poly.verts[j]);
        if (p.z < 0.0) != (q.z < 0.0) {
            pts.push((p + q) * 0.5);
        }
    }
    let idx = order_ccw(&pts, (0..pts.len()).collect(), DVec3::Z);
    let ring: Vec<DVec3> = idx.into_iter().map(|i| pts[i]).collect();
    newell(&ring).1
}

fn prismatoid(p: &P) -> Built {
    let (n1, n2, r1, r2, h) = (p.u("n1"), p.u("n2"), p.f("r1"), p.f("r2"), p.f("h"));
    let tw = p.f("twist").to_radians();
    let mut pts = ring(n1, r1, -h / 2.0, 0.0);
    pts.extend(ring(n2, r2, h / 2.0, tw));
    let poly = hull(&pts);
    let mut b = solid_built(&poly);
    b.facts = counts(&poly, &kinds_text(&poly));
    let a1 = 0.5 * n1 as f64 * r1 * r1 * (TAU / n1 as f64).sin();
    let a2 = 0.5 * n2 as f64 * r2 * r2 * (TAU / n2 as f64).sin();
    let mid = mid_section(&poly);
    b.fact(Fact::area("Area below, A₁", a1).exact("n₁/2 · r₁² · sin(2π/n₁)"));
    b.fact(Fact::area("Area above, A₂", a2).exact("n₂/2 · r₂² · sin(2π/n₂)"));
    b.fact(Fact::area("Area halfway up, M", mid));
    b.fact(Fact::vol("Volume", h / 6.0 * (a1 + 4.0 * mid + a2)).exact("h/6 · (A₁ + 4M + A₂)"));
    b.fact(Fact::area("Surface area", poly.area()));
    b.note("The prismatoid formula is exact because the area of a cross-section is a quadratic in the height, so Simpson's rule has no error; the volume by the divergence theorem agrees.");
    b
}

fn frustum(p: &P) -> Built {
    let (n, r1, r2, h) = (p.u("n"), p.f("r1"), p.f("r2"), p.f("h"));
    if p.b("round") {
        return round_frustum(r1, r2, h);
    }
    let poly = banded(ring(n, r1, -h / 2.0, 0.0), ring(n, r2, h / 2.0, 0.0));
    let mut b = solid_built(&poly);
    b.facts = counts(&poly, &format!("2 {}, {n} trapezoids", polygon_name(n, true)));
    let s = (PI / n as f64).sin();
    let (e1, e2) = (2.0 * r1 * s, 2.0 * r2 * s);
    let (a1, a2) = (ngon_area(n, e1), ngon_area(n, e2));
    let (p1, p2) = (apothem_of(n, e1), apothem_of(n, e2));
    let slant = (h * h + (p1 - p2).powi(2)).sqrt();
    b.fact(Fact::area("Bottom area, A₁", a1).exact("n/2 · r₁² · sin(2π/n)"));
    b.fact(Fact::area("Top area, A₂", a2).exact("n/2 · r₂² · sin(2π/n)"));
    b.fact(Fact::vol("Volume", h / 3.0 * (a1 + a2 + (a1 * a2).sqrt())).exact("h/3 · (A₁ + A₂ + √(A₁A₂))"));
    b.fact(Fact::area("Side area", n as f64 * (e1 + e2) / 2.0 * slant).exact("n · (a₁ + a₂)/2 · √(h² + (ρ₁ − ρ₂)²)"));
    b.fact(Fact::area("Surface area", a1 + a2 + n as f64 * (e1 + e2) / 2.0 * slant));
    b.fact(Fact::len("Side edge", (h * h + (r1 - r2).powi(2)).sqrt()).exact("√(h² + (r₁ − r₂)²)"));
    b.fact(Fact::deg("Dihedral angle, bottom–side", h.atan2(p1 - p2)).exact("arctan(h/(ρ₁ − ρ₂))"));
    b.fact(Fact::text("Symmetry", &format!("C{n}v (order {})", 2 * n)));
    b
}

fn round_frustum(r1: f64, r2: f64, h: f64) -> Built {
    let mut b = Built::new(Kind::Space);
    let seg = 128;
    let circle = |r: f64, z: f64| -> Vec<DVec3> { (0..seg).map(|i| DVec3::new(r * (TAU * i as f64 / seg as f64).cos(), r * (TAU * i as f64 / seg as f64).sin(), z)).collect() };
    let (bot, top) = (circle(r1, -h / 2.0), circle(r2, h / 2.0));
    let mut rev = bot.clone();
    rev.reverse();
    b.mesh.face(&rev);
    b.mesh.face(&top);
    for i in 0..seg {
        let t = TAU * i as f64 / seg as f64;
        let nrm = DVec3::new(t.cos() * h, t.sin() * h, r1 - r2);
        let lo = b.mesh.vertex_n(bot[i], nrm);
        let hi = b.mesh.vertex_n(top[i], nrm);
        let _ = (lo, hi);
    }
    let base = b.mesh.pos.len() as u32 - 2 * seg as u32;
    for i in 0..seg as u32 {
        let j = (i + 1) % seg as u32;
        b.mesh.quad(base + 2 * i, base + 2 * j, base + 2 * j + 1, base + 2 * i + 1);
    }
    b.lines.push(super::kit::ink(bot, true));
    b.lines.push(super::kit::ink(top, true));
    b.solid = true;
    let slant = (h * h + (r1 - r2).powi(2)).sqrt();
    b.fact(Fact::text("Faces", "2 discs and a curved side"));
    b.fact(Fact::area("Bottom area, A₁", PI * r1 * r1).exact("πr₁²"));
    b.fact(Fact::area("Top area, A₂", PI * r2 * r2).exact("πr₂²"));
    b.fact(Fact::vol("Volume", PI * h / 3.0 * (r1 * r1 + r1 * r2 + r2 * r2)).exact("πh/3 · (r₁² + r₁r₂ + r₂²) = h/3 · (A₁ + A₂ + √(A₁A₂))"));
    b.fact(Fact::len("Slant height", slant).exact("√(h² + (r₁ − r₂)²)"));
    b.fact(Fact::area("Side area", PI * (r1 + r2) * slant).exact("π(r₁ + r₂) · √(h² + (r₁ − r₂)²)"));
    b.fact(Fact::area("Surface area", PI * (r1 * r1 + r2 * r2 + (r1 + r2) * slant)).exact("π(r₁² + r₂² + (r₁ + r₂)s)"));
    b.fact(Fact::deg("Angle of the side to the base", h.atan2(r1 - r2)).exact("arctan(h/(r₁ − r₂))"));
    b.note("The drawing uses 128 flat strips; every measure is the exact value for the true cone.");
    b
}

fn wedge(p: &P) -> Built {
    let (a, w, c, h) = (p.f("a"), p.f("b"), p.f("c"), p.f("h"));
    let verts = vec![
        DVec3::new(-a / 2.0, -w / 2.0, -h / 2.0),
        DVec3::new(a / 2.0, -w / 2.0, -h / 2.0),
        DVec3::new(a / 2.0, w / 2.0, -h / 2.0),
        DVec3::new(-a / 2.0, w / 2.0, -h / 2.0),
        DVec3::new(-c / 2.0, 0.0, h / 2.0),
        DVec3::new(c / 2.0, 0.0, h / 2.0),
    ];
    let faces = vec![vec![0, 3, 2, 1], vec![0, 1, 5, 4], vec![2, 3, 4, 5], vec![3, 0, 4], vec![1, 2, 5]];
    let poly = Polyhedron::new(verts, faces);
    let mut b = solid_built(&poly);
    b.facts = counts(&poly, "1 rectangle, 2 trapezoids, 2 triangles");
    b.fact(Fact::vol("Volume", w * h * (2.0 * a + c) / 6.0).exact("bh(2a + c)/6"));
    let area = a * w + (a + c) * (h * h + w * w / 4.0).sqrt() + w * (h * h + (a - c).powi(2) / 4.0).sqrt();
    b.fact(Fact::area("Surface area", area).exact("ab + (a + c)√(h² + b²/4) + b√(h² + (a − c)²/4)"));
    let name = |f: usize| ["base", "trapezoid", "trapezoid", "triangle", "triangle"][f].to_string();
    for (label, ang) in dihedral_named(&poly, name) {
        b.fact(Fact::deg(&format!("Dihedral angle, {label}"), ang));
    }
    if (a - c).abs() < 1e-9 {
        b.note("With the ridge as long as the base the trapezoids are rectangles: a triangular prism lying on its side.");
    }
    b
}

// ---------------------------------------------------------------- Platonic

struct Plat {
    id: &'static str,
    name: &'static str,
    family: &'static str,
    also: &'static [&'static str],
    aka: &'static [&'static str],
    about: &'static str,
    a: f64,
    kinds: &'static str,
    schlafli: &'static str,
    vfig: &'static str,
    sym: &'static str,
    dual: &'static str,
}

const PLATS: [Plat; 5] = [
    Plat { id: "tetrahedron", name: "Tetrahedron", family: PLATONIC, also: &[], aka: &["regular tetrahedron"],
        about: "Four equilateral triangles, three at each corner: the simplest Platonic solid. It is its own dual.",
        a: 2.4, kinds: "4 equilateral triangles", schlafli: "{3, 3}", vfig: "triangle", sym: TD, dual: "Tetrahedron (self-dual)" },
    Plat { id: "cube", name: "Cube", family: BASIC, also: &[PLATONIC], aka: &["hexahedron", "regular hexahedron"],
        about: "Six squares, three at each corner. It is the only Platonic solid that fills space by itself.",
        a: 2.0, kinds: "6 squares", schlafli: "{4, 3}", vfig: "triangle", sym: OH, dual: "Octahedron" },
    Plat { id: "octahedron", name: "Octahedron", family: PLATONIC, also: &[], aka: &["regular octahedron"],
        about: "Eight equilateral triangles, four at each corner. It is the dual of the cube.",
        a: 2.0, kinds: "8 equilateral triangles", schlafli: "{3, 4}", vfig: "square", sym: OH, dual: "Cube" },
    Plat { id: "dodecahedron", name: "Dodecahedron", family: PLATONIC, also: &[], aka: &["regular dodecahedron"],
        about: "Twelve regular pentagons, three at each corner. It is the dual of the icosahedron.",
        a: 1.1, kinds: "12 regular pentagons", schlafli: "{5, 3}", vfig: "triangle", sym: IH, dual: "Icosahedron" },
    Plat { id: "icosahedron", name: "Icosahedron", family: PLATONIC, also: &[], aka: &["regular icosahedron"],
        about: "Twenty equilateral triangles, five at each corner. It is the dual of the dodecahedron.",
        a: 1.6, kinds: "20 equilateral triangles", schlafli: "{3, 5}", vfig: "pentagon", sym: IH, dual: "Dodecahedron" },
];

const PLAT_BUILD: [fn(&P) -> Built; 5] = [platonic::<0>, platonic::<1>, platonic::<2>, platonic::<3>, platonic::<4>];

fn plat_points(k: usize) -> Vec<DVec3> {
    match k {
        0 => even_minus([1.0, 1.0, 1.0]),
        1 => signs([1.0, 1.0, 1.0]),
        2 => perm_signs([1.0, 0.0, 0.0]),
        3 => uniq(signs([1.0, 1.0, 1.0]).into_iter().chain(cyc_signs([0.0, 1.0 / PHI, PHI])).collect()),
        _ => cyc_signs([0.0, 1.0, PHI]),
    }
}

/// Surface area, volume, circumradius, midradius, inradius and the cosine of the dihedral angle, for edge 1.
fn plat_measures(k: usize) -> [M; 6] {
    match k {
        0 => [m(S3, "√3"), m(S2 / 12.0, "√2/12"), m(S6 / 4.0, "√6/4"), m(S2 / 4.0, "√2/4"), m(S6 / 12.0, "√6/12"), m(1.0 / 3.0, "1/3")],
        1 => [m(6.0, "6"), m(1.0, "1"), m(S3 / 2.0, "√3/2"), m(S2 / 2.0, "√2/2"), m(0.5, "1/2"), m(0.0, "0")],
        2 => [m(2.0 * S3, "2√3"), m(S2 / 3.0, "√2/3"), m(S2 / 2.0, "√2/2"), m(0.5, "1/2"), m(S6 / 6.0, "√6/6"), m(-1.0 / 3.0, "−1/3")],
        3 => [
            m(3.0 * (25.0 + 10.0 * S5).sqrt(), "3√(25 + 10√5)"),
            m((15.0 + 7.0 * S5) / 4.0, "(15 + 7√5)/4"),
            m(S3 * (1.0 + S5) / 4.0, "√3(1 + √5)/4"),
            m((3.0 + S5) / 4.0, "(3 + √5)/4"),
            m((250.0 + 110.0 * S5).sqrt() / 20.0, "√(250 + 110√5)/20"),
            m(-S5 / 5.0, "−√5/5"),
        ],
        _ => [
            m(5.0 * S3, "5√3"),
            m(5.0 * (3.0 + S5) / 12.0, "5(3 + √5)/12"),
            m((10.0 + 2.0 * S5).sqrt() / 4.0, "√(10 + 2√5)/4"),
            m((1.0 + S5) / 4.0, "(1 + √5)/4"),
            m(S3 * (3.0 + S5) / 12.0, "√3(3 + √5)/12"),
            m(-S5 / 3.0, "−√5/3"),
        ],
    }
}

fn plat_poly(k: usize) -> Polyhedron {
    let mut p = hull(&plat_points(k));
    let e = p.edge_range().0;
    p.scale(1.0 / e);
    p
}

fn platonic<const K: usize>(p: &P) -> Built {
    let d = &PLATS[K];
    let a = p.f("a");
    let mut poly = plat_poly(K);
    poly.scale(a);
    rest_on(&mut poly, 0);
    let [area, vol, circ, mid, inr, dih] = plat_measures(K);
    let mut b = solid_built(&poly);
    b.facts = counts(&poly, d.kinds);
    b.fact(Fact::text("Schläfli symbol", d.schlafli));
    b.fact(Fact::text("Vertex figure", d.vfig));
    b.fact(farea("Surface area", area, a));
    b.fact(fvol("Volume", vol, a));
    b.fact(flen("Circumradius", circ, a));
    b.fact(flen("Midradius", mid, a));
    b.fact(flen("Inradius", inr, a));
    b.fact(fcos("Dihedral angle", dih));
    if K == 1 {
        b.fact(flen("Face diagonal", m(S2, "√2"), a));
        b.fact(flen("Space diagonal", m(S3, "√3"), a));
    }
    b.fact(Fact::text("Symmetry", d.sym));
    b.fact(Fact::text("Dual", d.dual));
    b
}

// ------------------------------------------------------------- Archimedean

struct Arch {
    id: &'static str,
    name: &'static str,
    aka: &'static [&'static str],
    about: &'static str,
    config: &'static str,
    kinds: &'static str,
    sym: &'static str,
    dual: &'static str,
    a: f64,
    snub: bool,
}

const ARCHS: [Arch; 13] = [
    Arch { id: "truncated-tetrahedron", name: "Truncated tetrahedron", aka: &[],
        about: "A tetrahedron with its corners cut off so that every face is regular: 4 triangles and 4 hexagons, a triangle and two hexagons at each corner.",
        config: "3.6.6", kinds: "4 triangles, 4 hexagons", sym: TD, dual: "Triakis tetrahedron", a: 1.3, snub: false },
    Arch { id: "cuboctahedron", name: "Cuboctahedron", aka: &[],
        about: "8 triangles and 6 squares, alternating around every corner. Its 12 corners are the midpoints of a cube's edges.",
        config: "3.4.3.4", kinds: "8 triangles, 6 squares", sym: OH, dual: "Rhombic dodecahedron", a: 1.5, snub: false },
    Arch { id: "truncated-cube", name: "Truncated cube", aka: &["truncated hexahedron"],
        about: "A cube with its corners cut off until the faces are regular octagons: 8 triangles and 6 octagons.",
        config: "3.8.8", kinds: "8 triangles, 6 octagons", sym: OH, dual: "Triakis octahedron", a: 0.85, snub: false },
    Arch { id: "truncated-octahedron", name: "Truncated octahedron", aka: &[],
        about: "An octahedron with its corners cut off: 6 squares and 8 hexagons. It fills space by itself, as the Voronoi cell of the body-centred cubic lattice.",
        config: "4.6.6", kinds: "6 squares, 8 hexagons", sym: OH, dual: "Tetrakis hexahedron", a: 0.95, snub: false },
    Arch { id: "rhombicuboctahedron", name: "Rhombicuboctahedron", aka: &["small rhombicuboctahedron", "expanded cube"],
        about: "8 triangles and 18 squares, a triangle and three squares at each corner: a cube with its faces pushed apart and the gaps filled.",
        config: "3.4.4.4", kinds: "8 triangles, 18 squares", sym: OH, dual: "Deltoidal icositetrahedron", a: 1.05, snub: false },
    Arch { id: "truncated-cuboctahedron", name: "Truncated cuboctahedron", aka: &["great rhombicuboctahedron"],
        about: "12 squares, 8 hexagons and 6 octagons, one of each at every corner: 48 corners in all.",
        config: "4.6.8", kinds: "12 squares, 8 hexagons, 6 octagons", sym: OH, dual: "Disdyakis dodecahedron", a: 0.65, snub: false },
    Arch { id: "snub-cube", name: "Snub cube", aka: &["snub cuboctahedron"],
        about: "32 triangles and 6 squares, four triangles and a square at each corner. It is chiral: it comes in two mirror-image forms. Its coordinates use the tribonacci constant.",
        config: "3.3.3.3.4", kinds: "32 triangles, 6 squares", sym: "Chiral octahedral, O (order 24)", dual: "Pentagonal icositetrahedron", a: 1.1, snub: true },
    Arch { id: "icosidodecahedron", name: "Icosidodecahedron", aka: &[],
        about: "20 triangles and 12 pentagons, alternating around every corner. Its 30 corners are the midpoints of an icosahedron's edges.",
        config: "3.5.3.5", kinds: "20 triangles, 12 pentagons", sym: IH, dual: "Rhombic triacontahedron", a: 0.95, snub: false },
    Arch { id: "truncated-dodecahedron", name: "Truncated dodecahedron", aka: &[],
        about: "A dodecahedron with its corners cut off until the faces are regular decagons: 20 triangles and 12 decagons.",
        config: "3.10.10", kinds: "20 triangles, 12 decagons", sym: IH, dual: "Triakis icosahedron", a: 0.5, snub: false },
    Arch { id: "truncated-icosahedron", name: "Truncated icosahedron", aka: &["soccer ball", "football", "buckyball"],
        about: "An icosahedron with its corners cut off: 12 pentagons and 20 hexagons. It is the pattern of the classic soccer ball and the shape of the C60 molecule.",
        config: "5.6.6", kinds: "12 pentagons, 20 hexagons", sym: IH, dual: "Pentakis dodecahedron", a: 0.6, snub: false },
    Arch { id: "rhombicosidodecahedron", name: "Rhombicosidodecahedron", aka: &["small rhombicosidodecahedron", "expanded dodecahedron"],
        about: "20 triangles, 30 squares and 12 pentagons, in the order triangle, square, pentagon, square around each corner.",
        config: "3.4.5.4", kinds: "20 triangles, 30 squares, 12 pentagons", sym: IH, dual: "Deltoidal hexecontahedron", a: 0.7, snub: false },
    Arch { id: "truncated-icosidodecahedron", name: "Truncated icosidodecahedron", aka: &["great rhombicosidodecahedron"],
        about: "30 squares, 20 hexagons and 12 decagons, one of each at every corner. With 120 corners it has the most of any Archimedean solid.",
        config: "4.6.10", kinds: "30 squares, 20 hexagons, 12 decagons", sym: IH, dual: "Disdyakis triacontahedron", a: 0.4, snub: false },
    Arch { id: "snub-dodecahedron", name: "Snub dodecahedron", aka: &["snub icosidodecahedron"],
        about: "80 triangles and 12 pentagons, four triangles and a pentagon at each corner. It is chiral, and its coordinates come from the real root of a cubic equation.",
        config: "3.3.3.3.5", kinds: "80 triangles, 12 pentagons", sym: "Chiral icosahedral, I (order 60)", dual: "Pentagonal hexecontahedron", a: 0.7, snub: true },
];

const ARCH_BUILD: [fn(&P) -> Built; 13] = [
    archimedean::<0>, archimedean::<1>, archimedean::<2>, archimedean::<3>, archimedean::<4>, archimedean::<5>, archimedean::<6>,
    archimedean::<7>, archimedean::<8>, archimedean::<9>, archimedean::<10>, archimedean::<11>, archimedean::<12>,
];

fn arch_points(k: usize, left: bool) -> Vec<DVec3> {
    let p = PHI;
    let join = |sets: &[Vec<DVec3>]| uniq(sets.concat());
    match k {
        0 => uniq(perms([3.0, 1.0, 1.0]).into_iter().flat_map(even_minus).collect()),
        1 => perm_signs([1.0, 1.0, 0.0]),
        2 => perm_signs([S2 - 1.0, 1.0, 1.0]),
        3 => perm_signs([0.0, 1.0, 2.0]),
        4 => perm_signs([1.0, 1.0, 1.0 + S2]),
        5 => perm_signs([1.0, 1.0 + S2, 1.0 + 2.0 * S2]),
        6 => snub_cube_pts(left),
        7 => join(&[perm_signs([0.0, 0.0, p]), cyc_signs([0.5, p / 2.0, p * p / 2.0])]),
        8 => join(&[cyc_signs([0.0, 1.0 / p, 2.0 + p]), cyc_signs([1.0 / p, p, 2.0 * p]), cyc_signs([p, 2.0, p * p])]),
        9 => join(&[cyc_signs([0.0, 1.0, 3.0 * p]), cyc_signs([1.0, 2.0 + p, 2.0 * p]), cyc_signs([p, 2.0, p * p * p])]),
        10 => join(&[cyc_signs([1.0, 1.0, p * p * p]), cyc_signs([p * p, p, 2.0 * p]), cyc_signs([2.0 + p, 0.0, p * p])]),
        11 => join(&[
            cyc_signs([1.0 / p, 1.0 / p, 3.0 + p]),
            cyc_signs([2.0 / p, p, 1.0 + 2.0 * p]),
            cyc_signs([1.0 / p, p * p, 3.0 * p - 1.0]),
            cyc_signs([2.0 * p - 1.0, 2.0, 2.0 + p]),
            cyc_signs([p, 3.0, 2.0 * p]),
        ]),
        _ => snub_dodecahedron_pts(left),
    }
}

/// The Archimedean solid with unit edges, centred at the origin.
fn arch_poly(k: usize, left: bool) -> Polyhedron {
    let mut p = hull(&arch_points(k, left));
    let e = p.edge_range().0;
    p.scale(1.0 / e);
    p
}

struct ArchM {
    area: M,
    vol: M,
    circ: M,
    mid: M,
    /// Cosine of the dihedral angle for each pair of face kinds; empty for the snubs.
    dih: Vec<((usize, usize), M)>,
}

fn arch_measures(k: usize) -> ArchM {
    let r = f64::sqrt;
    let c35 = m(-r((5.0 + 2.0 * S5) / 15.0), "−√((5 + 2√5)/15)");
    let c34i = m(-(S3 + r(15.0)) / 6.0, "−(√3 + √15)/6");
    let c45i = m(-r((5.0 + S5) / 10.0), "−√((5 + √5)/10)");
    let c3 = m(-S3 / 3.0, "−√3/3");
    let c6 = m(-S6 / 3.0, "−√6/3");
    let c2 = m(-S2 / 2.0, "−√2/2");
    match k {
        0 => ArchM { area: m(7.0 * S3, "7√3"), vol: m(23.0 * S2 / 12.0, "23√2/12"), circ: m(r(22.0) / 4.0, "√22/4"), mid: m(3.0 * S2 / 4.0, "3√2/4"),
            dih: vec![((3, 6), m(-1.0 / 3.0, "−1/3")), ((6, 6), m(1.0 / 3.0, "1/3"))] },
        1 => ArchM { area: m(6.0 + 2.0 * S3, "6 + 2√3"), vol: m(5.0 * S2 / 3.0, "5√2/3"), circ: m(1.0, "1"), mid: m(S3 / 2.0, "√3/2"), dih: vec![((3, 4), c3)] },
        2 => ArchM { area: m(2.0 * (6.0 + 6.0 * S2 + S3), "2(6 + 6√2 + √3)"), vol: m((21.0 + 14.0 * S2) / 3.0, "(21 + 14√2)/3"), circ: m(r(7.0 + 4.0 * S2) / 2.0, "√(7 + 4√2)/2"),
            mid: m((2.0 + S2) / 2.0, "(2 + √2)/2"), dih: vec![((3, 8), c3), ((8, 8), m(0.0, "0"))] },
        3 => ArchM { area: m(6.0 + 12.0 * S3, "6 + 12√3"), vol: m(8.0 * S2, "8√2"), circ: m(r(10.0) / 2.0, "√10/2"), mid: m(1.5, "3/2"),
            dih: vec![((4, 6), c3), ((6, 6), m(-1.0 / 3.0, "−1/3"))] },
        4 => ArchM { area: m(18.0 + 2.0 * S3, "18 + 2√3"), vol: m((12.0 + 10.0 * S2) / 3.0, "(12 + 10√2)/3"), circ: m(r(5.0 + 2.0 * S2) / 2.0, "√(5 + 2√2)/2"),
            mid: m(r(4.0 + 2.0 * S2) / 2.0, "√(4 + 2√2)/2"), dih: vec![((3, 4), c6), ((4, 4), c2)] },
        5 => ArchM { area: m(12.0 * (2.0 + S2 + S3), "12(2 + √2 + √3)"), vol: m(22.0 + 14.0 * S2, "22 + 14√2"), circ: m(r(13.0 + 6.0 * S2) / 2.0, "√(13 + 6√2)/2"),
            mid: m(r(12.0 + 6.0 * S2) / 2.0, "√(12 + 6√2)/2"), dih: vec![((4, 6), c6), ((4, 8), c2), ((6, 8), c3)] },
        6 => {
            let t = tribonacci();
            ArchM { area: m(6.0 + 8.0 * S3, "6 + 8√3"), vol: m((3.0 * r(t - 1.0) + 4.0 * r(t + 1.0)) / (3.0 * r(2.0 - t)), "(3√(t − 1) + 4√(t + 1))/(3√(2 − t))"),
                circ: m(r((3.0 - t) / (2.0 - t)) / 2.0, "√((3 − t)/(2 − t))/2"), mid: m(1.0 / (2.0 * r(2.0 - t)), "1/(2√(2 − t))"), dih: vec![] }
        }
        7 => ArchM { area: m(5.0 * S3 + 3.0 * r(25.0 + 10.0 * S5), "5√3 + 3√(25 + 10√5)"), vol: m((45.0 + 17.0 * S5) / 6.0, "(45 + 17√5)/6"), circ: m(PHI, "(1 + √5)/2"),
            mid: m(r(5.0 + 2.0 * S5) / 2.0, "√(5 + 2√5)/2"), dih: vec![((3, 5), c35)] },
        8 => ArchM { area: m(5.0 * (S3 + 6.0 * r(5.0 + 2.0 * S5)), "5(√3 + 6√(5 + 2√5))"), vol: m(5.0 * (99.0 + 47.0 * S5) / 12.0, "5(99 + 47√5)/12"),
            circ: m(r(74.0 + 30.0 * S5) / 4.0, "√(74 + 30√5)/4"), mid: m((5.0 + 3.0 * S5) / 4.0, "(5 + 3√5)/4"), dih: vec![((3, 10), c35), ((10, 10), m(-S5 / 5.0, "−√5/5"))] },
        9 => ArchM { area: m(30.0 * S3 + 3.0 * r(25.0 + 10.0 * S5), "30√3 + 3√(25 + 10√5)"), vol: m((125.0 + 43.0 * S5) / 4.0, "(125 + 43√5)/4"),
            circ: m(r(58.0 + 18.0 * S5) / 4.0, "√(58 + 18√5)/4"), mid: m(3.0 * (1.0 + S5) / 4.0, "3(1 + √5)/4"), dih: vec![((5, 6), c35), ((6, 6), m(-S5 / 3.0, "−√5/3"))] },
        10 => ArchM { area: m(30.0 + 5.0 * S3 + 3.0 * r(25.0 + 10.0 * S5), "30 + 5√3 + 3√(25 + 10√5)"), vol: m((60.0 + 29.0 * S5) / 3.0, "(60 + 29√5)/3"),
            circ: m(r(11.0 + 4.0 * S5) / 2.0, "√(11 + 4√5)/2"), mid: m(r(10.0 + 4.0 * S5) / 2.0, "√(10 + 4√5)/2"), dih: vec![((3, 4), c34i), ((4, 5), c45i)] },
        11 => ArchM { area: m(30.0 * (1.0 + S3 + r(5.0 + 2.0 * S5)), "30(1 + √3 + √(5 + 2√5))"), vol: m(95.0 + 50.0 * S5, "95 + 50√5"),
            circ: m(r(31.0 + 12.0 * S5) / 2.0, "√(31 + 12√5)/2"), mid: m(r(30.0 + 12.0 * S5) / 2.0, "√(30 + 12√5)/2"), dih: vec![((4, 6), c34i), ((4, 10), c45i), ((6, 10), c35)] },
        _ => {
            let x = snub_xi();
            let f = PHI;
            let vol = (12.0 * x * x * (3.0 * f + 1.0) - x * (36.0 * f + 7.0) - (53.0 * f + 6.0)) / (6.0 * (3.0 - x * x).powf(1.5));
            ArchM { area: m(20.0 * S3 + 3.0 * r(25.0 + 10.0 * S5), "20√3 + 3√(25 + 10√5)"), vol: m(vol, "(12ξ²(3φ + 1) − ξ(36φ + 7) − (53φ + 6))/(6√(3 − ξ²)³)"),
                circ: m(r((4.0 - x * x) / (3.0 - x * x)) / 2.0, "√((4 − ξ²)/(3 − ξ²))/2"), mid: m(1.0 / (2.0 * r(3.0 - x * x)), "1/(2√(3 − ξ²))"), dih: vec![] }
        }
    }
}

fn snub_root_fact(k: usize) -> Fact {
    if k == 6 {
        Fact::num("Tribonacci constant t", tribonacci()).exact("real root of t³ = t² + t + 1")
    } else {
        Fact::num("ξ", snub_xi()).exact("real root of ξ³ = 2ξ + φ")
    }
}

fn archimedean<const K: usize>(p: &P) -> Built {
    let d = &ARCHS[K];
    let a = p.f("a");
    let left = d.snub && p.u("hand") == 0;
    let mut poly = arch_poly(K, left);
    poly.scale(a);
    rest_on_largest(&mut poly);
    let ms = arch_measures(K);
    let mut b = solid_built(&poly);
    b.facts = counts(&poly, d.kinds);
    b.fact(Fact::text("Vertex configuration", d.config));
    b.fact(farea("Surface area", ms.area, a));
    b.fact(fvol("Volume", ms.vol, a));
    b.fact(flen("Circumradius", ms.circ, a));
    b.fact(flen("Midradius", ms.mid, a));
    if ms.dih.is_empty() {
        for ((x, y), ang) in dihedral_kinds(&poly) {
            b.fact(Fact::deg(&format!("Dihedral angle, {}–{}", word(x), word(y)), ang));
        }
    } else {
        for ((x, y), c) in &ms.dih {
            b.fact(fcos(&format!("Dihedral angle, {}–{}", word(*x), word(*y)), *c));
        }
    }
    b.fact(Fact::text("Symmetry", d.sym));
    b.fact(Fact::text("Dual", d.dual));
    if d.snub {
        b.fact(snub_root_fact(K));
        b.note("The dihedral angles are computed from the exact corners, which come from the root above.");
    }
    b
}

// ---------------------------------------------------------------- Catalan

struct CatD {
    id: &'static str,
    name: &'static str,
    aka: &'static [&'static str],
    about: &'static str,
    kinds: &'static str,
    face: &'static str,
    sym: &'static str,
    dual: &'static str,
    a: f64,
    arch: usize,
}

const CATS: [CatD; 13] = [
    CatD { id: "triakis-tetrahedron", name: "Triakis tetrahedron", aka: &["kistetrahedron"],
        about: "The dual of the truncated tetrahedron: a tetrahedron with a low triangular pyramid on each face, 12 isosceles triangles in all.",
        kinds: "12 isosceles triangles", face: "isosceles triangle", sym: TD, dual: "Truncated tetrahedron", a: 1.45, arch: 0 },
    CatD { id: "rhombic-dodecahedron", name: "Rhombic dodecahedron", aka: &[],
        about: "The dual of the cuboctahedron: 12 equal rhombi. It fills space by itself, as the Voronoi cell of the face-centred cubic lattice, and garnet crystals take its shape.",
        kinds: "12 rhombi", face: "rhombus whose diagonals are in the ratio √2 : 1", sym: OH, dual: "Cuboctahedron", a: 1.3, arch: 1 },
    CatD { id: "triakis-octahedron", name: "Triakis octahedron", aka: &["kisoctahedron"],
        about: "The dual of the truncated cube: an octahedron with a low triangular pyramid on each face.",
        kinds: "24 isosceles triangles", face: "isosceles triangle", sym: OH, dual: "Truncated cube", a: 1.25, arch: 2 },
    CatD { id: "tetrakis-hexahedron", name: "Tetrakis hexahedron", aka: &["kiscube"],
        about: "The dual of the truncated octahedron: a cube with a low square pyramid on each face.",
        kinds: "24 isosceles triangles", face: "isosceles triangle", sym: OH, dual: "Truncated octahedron", a: 1.3, arch: 3 },
    CatD { id: "deltoidal-icositetrahedron", name: "Deltoidal icositetrahedron", aka: &["trapezoidal icositetrahedron", "strombic icositetrahedron"],
        about: "The dual of the rhombicuboctahedron: 24 kites. Garnet and leucite crystals often take this shape.",
        kinds: "24 kites", face: "kite", sym: OH, dual: "Rhombicuboctahedron", a: 0.9, arch: 4 },
    CatD { id: "disdyakis-dodecahedron", name: "Disdyakis dodecahedron", aka: &["hexakis octahedron"],
        about: "The dual of the truncated cuboctahedron: 48 scalene triangles, one for each symmetry of the cube.",
        kinds: "48 scalene triangles", face: "scalene triangle", sym: OH, dual: "Truncated cuboctahedron", a: 0.8, arch: 5 },
    CatD { id: "pentagonal-icositetrahedron", name: "Pentagonal icositetrahedron", aka: &[],
        about: "The dual of the snub cube: 24 equal pentagons, each with three short edges and two long ones. Like the snub cube it is chiral.",
        kinds: "24 pentagons", face: "pentagon with three short and two long edges", sym: "Chiral octahedral, O (order 24)", dual: "Snub cube", a: 0.65, arch: 6 },
    CatD { id: "rhombic-triacontahedron", name: "Rhombic triacontahedron", aka: &[],
        about: "The dual of the icosidodecahedron: 30 golden rhombi, whose diagonals are in the golden ratio.",
        kinds: "30 golden rhombi", face: "rhombus whose diagonals are in the ratio φ : 1", sym: IH, dual: "Icosidodecahedron", a: 0.9, arch: 7 },
    CatD { id: "triakis-icosahedron", name: "Triakis icosahedron", aka: &["kisicosahedron"],
        about: "The dual of the truncated dodecahedron: an icosahedron with a low triangular pyramid on each face.",
        kinds: "60 isosceles triangles", face: "isosceles triangle", sym: IH, dual: "Truncated dodecahedron", a: 0.9, arch: 8 },
    CatD { id: "pentakis-dodecahedron", name: "Pentakis dodecahedron", aka: &["kisdodecahedron"],
        about: "The dual of the truncated icosahedron: a dodecahedron with a low pentagonal pyramid on each face.",
        kinds: "60 isosceles triangles", face: "isosceles triangle", sym: IH, dual: "Truncated icosahedron", a: 0.95, arch: 9 },
    CatD { id: "deltoidal-hexecontahedron", name: "Deltoidal hexecontahedron", aka: &["trapezoidal hexecontahedron", "strombic hexecontahedron"],
        about: "The dual of the rhombicosidodecahedron: 60 kites.",
        kinds: "60 kites", face: "kite", sym: IH, dual: "Rhombicosidodecahedron", a: 0.55, arch: 10 },
    CatD { id: "disdyakis-triacontahedron", name: "Disdyakis triacontahedron", aka: &["hexakis icosahedron"],
        about: "The dual of the truncated icosidodecahedron: 120 scalene triangles, one for each symmetry of the icosahedron.",
        kinds: "120 scalene triangles", face: "scalene triangle", sym: IH, dual: "Truncated icosidodecahedron", a: 0.5, arch: 11 },
    CatD { id: "pentagonal-hexecontahedron", name: "Pentagonal hexecontahedron", aka: &[],
        about: "The dual of the snub dodecahedron: 60 equal pentagons, each with three short edges and two long ones. Like the snub dodecahedron it is chiral.",
        kinds: "60 pentagons", face: "pentagon with three short and two long edges", sym: "Chiral icosahedral, I (order 60)", dual: "Snub dodecahedron", a: 0.4, arch: 12 },
];

const CAT_BUILD: [fn(&P) -> Built; 13] = [
    catalan::<0>, catalan::<1>, catalan::<2>, catalan::<3>, catalan::<4>, catalan::<5>, catalan::<6>,
    catalan::<7>, catalan::<8>, catalan::<9>, catalan::<10>, catalan::<11>, catalan::<12>,
];

/// Closed forms for a Catalan solid with shortest edge 1. Angles and
/// dihedral are cosines; `angles` and `dist` are keyed by the number of
/// faces at a corner, `edges` by the pair of corner kinds.
struct Cat {
    area: M,
    vol: M,
    inr: M,
    mid: M,
    dih: M,
    angles: Vec<(usize, M)>,
    edges: Vec<((usize, usize), M)>,
    dist: Vec<(usize, M)>,
}

fn cat_measures(arch: usize) -> Option<Cat> {
    let r = f64::sqrt;
    Some(match arch {
        0 => Cat {
            area: m(5.0 * r(11.0) / 3.0, "5√11/3"), vol: m(25.0 * S2 / 36.0, "25√2/36"), inr: m(5.0 * r(22.0) / 44.0, "5√22/44"), mid: m(5.0 * S2 / 12.0, "5√2/12"),
            dih: m(-7.0 / 11.0, "−7/11"),
            angles: vec![(3, m(-7.0 / 18.0, "−7/18")), (6, m(5.0 / 6.0, "5/6"))],
            edges: vec![((3, 6), m(1.0, "1")), ((6, 6), m(5.0 / 3.0, "5/3"))],
            dist: vec![(3, m(S6 / 4.0, "√6/4")), (6, m(5.0 * S6 / 12.0, "5√6/12"))],
        },
        1 => Cat {
            area: m(8.0 * S2, "8√2"), vol: m(16.0 * S3 / 9.0, "16√3/9"), inr: m(S6 / 3.0, "√6/3"), mid: m(2.0 * S2 / 3.0, "2√2/3"),
            dih: m(-0.5, "−1/2"),
            angles: vec![(3, m(-1.0 / 3.0, "−1/3")), (4, m(1.0 / 3.0, "1/3"))],
            edges: vec![((3, 4), m(1.0, "1"))],
            dist: vec![(3, m(1.0, "1")), (4, m(2.0 * S3 / 3.0, "2√3/3"))],
        },
        2 => Cat {
            area: m(3.0 * r(7.0 + 4.0 * S2), "3√(7 + 4√2)"), vol: m((3.0 + 2.0 * S2) / 2.0, "(3 + 2√2)/2"), inr: m(r(391.0 + 272.0 * S2) / 34.0, "√(391 + 272√2)/34"),
            mid: m((2.0 + S2) / 4.0, "(2 + √2)/4"), dih: m(-(3.0 + 8.0 * S2) / 17.0, "−(3 + 8√2)/17"),
            angles: vec![(3, m((1.0 - 2.0 * S2) / 4.0, "(1 − 2√2)/4")), (8, m((2.0 + S2) / 4.0, "(2 + √2)/4"))],
            edges: vec![((3, 8), m(1.0, "1")), ((8, 8), m((2.0 + S2) / 2.0, "(2 + √2)/2"))],
            dist: vec![(3, m(S3 / 2.0, "√3/2")), (8, m((1.0 + S2) / 2.0, "(1 + √2)/2"))],
        },
        3 => Cat {
            area: m(16.0 * S5 / 3.0, "16√5/3"), vol: m(32.0 / 9.0, "32/9"), inr: m(2.0 * S5 / 5.0, "2√5/5"), mid: m(2.0 * S2 / 3.0, "2√2/3"),
            dih: m(-0.8, "−4/5"),
            angles: vec![(4, m(1.0 / 9.0, "1/9")), (6, m(2.0 / 3.0, "2/3"))],
            edges: vec![((4, 6), m(1.0, "1")), ((6, 6), m(4.0 / 3.0, "4/3"))],
            dist: vec![(4, m(1.0, "1")), (6, m(2.0 * S3 / 3.0, "2√3/3"))],
        },
        4 => Cat {
            area: m(6.0 * r(29.0 - 2.0 * S2), "6√(29 − 2√2)"), vol: m(r(122.0 + 71.0 * S2), "√(122 + 71√2)"), inr: m(r(1326.0 + 799.0 * S2) / 34.0, "√(1326 + 799√2)/34"),
            mid: m((2.0 + 3.0 * S2) / 4.0, "(2 + 3√2)/4"), dih: m(-(7.0 + 4.0 * S2) / 17.0, "−(7 + 4√2)/17"),
            angles: vec![(3, m(-(2.0 + S2) / 8.0, "−(2 + √2)/8")), (4, m((2.0 - S2) / 4.0, "(2 − √2)/4"))],
            edges: vec![((3, 4), m(1.0, "1")), ((4, 4), m((4.0 - S2) / 2.0, "(4 − √2)/2"))],
            dist: vec![(3, m(r(6.0 + 3.0 * S2) / 2.0, "√(6 + 3√2)/2")), (4, m(r(10.0 + S2) / 2.0, "√(10 + √2)/2"))],
        },
        5 => Cat {
            area: m(6.0 * r(783.0 + 436.0 * S2) / 7.0, "6√(783 + 436√2)/7"), vol: m(r(6582.0 + 4539.0 * S2) / 7.0, "√(6582 + 4539√2)/7"),
            inr: m(r(48306.0 + 27645.0 * S2) / 194.0, "√(48306 + 27645√2)/194"), mid: m((2.0 + 3.0 * S2) / 4.0, "(2 + 3√2)/4"), dih: m(-(71.0 + 12.0 * S2) / 97.0, "−(71 + 12√2)/97"),
            angles: vec![(4, m((2.0 - S2) / 12.0, "(2 − √2)/12")), (6, m((6.0 - S2) / 8.0, "(6 − √2)/8")), (8, m((1.0 + 6.0 * S2) / 12.0, "(1 + 6√2)/12"))],
            edges: vec![((4, 6), m(1.0, "1")), ((4, 8), m((6.0 + 9.0 * S2) / 14.0, "(6 + 9√2)/14")), ((6, 8), m((10.0 + S2) / 7.0, "(10 + √2)/7"))],
            dist: vec![(4, m(r(6.0 + 3.0 * S2) / 2.0, "√(6 + 3√2)/2")), (6, m(r(10.0 + S2) / 2.0, "√(10 + √2)/2")), (8, m(r(366.0 + 213.0 * S2) / 14.0, "√(366 + 213√2)/14"))],
        },
        7 => Cat {
            area: m(12.0 * S5, "12√5"), vol: m(4.0 * r(5.0 + 2.0 * S5), "4√(5 + 2√5)"), inr: m(r(25.0 + 10.0 * S5) / 5.0, "√(25 + 10√5)/5"), mid: m((5.0 + S5) / 5.0, "(5 + √5)/5"),
            dih: m(-(1.0 + S5) / 4.0, "−(1 + √5)/4"),
            angles: vec![(3, m(-S5 / 5.0, "−√5/5")), (5, m(S5 / 5.0, "√5/5"))],
            edges: vec![((3, 5), m(1.0, "1"))],
            dist: vec![(3, m(r(150.0 + 30.0 * S5) / 10.0, "√(150 + 30√5)/10")), (5, m(PHI, "(1 + √5)/2"))],
        },
        8 => Cat {
            area: m(3.0 * r(346.0 - 18.0 * S5) / 2.0, "3√(346 − 18√5)/2"), vol: m((19.0 + 13.0 * S5) / 4.0, "(19 + 13√5)/4"), inr: m(r(58194.0 + 24278.0 * S5) / 244.0, "√(58194 + 24278√5)/244"),
            mid: m((5.0 + 4.0 * S5) / 10.0, "(5 + 4√5)/10"), dih: m(-(24.0 + 15.0 * S5) / 61.0, "−(24 + 15√5)/61"),
            angles: vec![(3, m(-(3.0 + 3.0 * S5) / 20.0, "−(3 + 3√5)/20")), (10, m((15.0 + S5) / 20.0, "(15 + √5)/20"))],
            edges: vec![((3, 10), m(1.0, "1")), ((10, 10), m((15.0 + S5) / 10.0, "(15 + √5)/10"))],
            dist: vec![(3, m(r(18.0 + 6.0 * S5) / 4.0, "√(18 + 6√5)/4")), (10, m(r(650.0 + 190.0 * S5) / 20.0, "√(650 + 190√5)/20"))],
        },
        9 => Cat {
            area: m(5.0 * r(842.0 + 126.0 * S5) / 6.0, "5√(842 + 126√5)/6"), vol: m((205.0 + 125.0 * S5) / 36.0, "(205 + 125√5)/36"), inr: m(r(51993.0 + 21146.0 * S5) / 218.0, "√(51993 + 21146√5)/218"),
            mid: m((11.0 + 3.0 * S5) / 12.0, "(11 + 3√5)/12"), dih: m(-(80.0 + 9.0 * S5) / 109.0, "−(80 + 9√5)/109"),
            angles: vec![(5, m((9.0 * S5 - 7.0) / 36.0, "(9√5 − 7)/36")), (6, m((9.0 - S5) / 12.0, "(9 − √5)/12"))],
            edges: vec![((5, 6), m(1.0, "1")), ((6, 6), m((9.0 - S5) / 6.0, "(9 − √5)/6"))],
            dist: vec![(5, m(r(5.0 + 2.0 * S5) / 2.0, "√(5 + 2√5)/2")), (6, m(r(63.0 + 12.0 * S5) / 6.0, "√(63 + 12√5)/6"))],
        },
        10 => Cat {
            area: m(r(4370.0 + 1850.0 * S5), "√(4370 + 1850√5)"), vol: m(r(29530.0 + 13204.0 * S5) / 3.0, "√(29530 + 13204√5)/3"),
            inr: m(r(585275.0 + 260145.0 * S5) / 410.0, "√(585275 + 260145√5)/410"), mid: m((25.0 + 13.0 * S5) / 20.0, "(25 + 13√5)/20"), dih: m(-(19.0 + 8.0 * S5) / 41.0, "−(19 + 8√5)/41"),
            angles: vec![(3, m(-(5.0 + 2.0 * S5) / 20.0, "−(5 + 2√5)/20")), (4, m((5.0 - 2.0 * S5) / 10.0, "(5 − 2√5)/10")), (5, m((9.0 * S5 - 5.0) / 40.0, "(9√5 − 5)/40"))],
            edges: vec![((3, 4), m(1.0, "1")), ((4, 5), m((7.0 + S5) / 6.0, "(7 + √5)/6"))],
            dist: vec![(3, m(r(375.0 + 165.0 * S5) / 10.0, "√(375 + 165√5)/10")), (4, m(r(425.0 + 155.0 * S5) / 10.0, "√(425 + 155√5)/10")), (5, m(r(147.0 + 65.0 * S5) / 6.0, "√(147 + 65√5)/6"))],
        },
        11 => Cat {
            area: m(3.0 * r(12570.0 + 5410.0 * S5) / 5.0, "3√(12570 + 5410√5)/5"), vol: m(r(88590.0 + 39612.0 * S5) / 5.0, "√(88590 + 39612√5)/5"),
            inr: m(r(20948925.0 + 9286935.0 * S5) / 2410.0, "√(20948925 + 9286935√5)/2410"), mid: m((25.0 + 13.0 * S5) / 20.0, "(25 + 13√5)/20"), dih: m(-(179.0 + 24.0 * S5) / 241.0, "−(179 + 24√5)/241"),
            angles: vec![(4, m((5.0 - 2.0 * S5) / 30.0, "(5 − 2√5)/30")), (6, m((15.0 - 2.0 * S5) / 20.0, "(15 − 2√5)/20")), (10, m((9.0 + 5.0 * S5) / 24.0, "(9 + 5√5)/24"))],
            edges: vec![((4, 6), m(1.0, "1")), ((4, 10), m((9.0 + 3.0 * S5) / 10.0, "(9 + 3√5)/10")), ((6, 10), m((7.0 + S5) / 5.0, "(7 + √5)/5"))],
            dist: vec![(4, m(r(375.0 + 165.0 * S5) / 10.0, "√(375 + 165√5)/10")), (6, m(r(425.0 + 155.0 * S5) / 10.0, "√(425 + 155√5)/10")), (10, m(r(441.0 + 195.0 * S5) / 10.0, "√(441 + 195√5)/10"))],
        },
        _ => return None,
    })
}

/// Face angles (cosines) and dihedral of the two snub duals, in the defining root.
fn snub_dual_closed(arch: usize) -> (Vec<(usize, M)>, M) {
    if arch == 6 {
        let t = tribonacci();
        (vec![(3, m((1.0 - t) / 2.0, "(1 − t)/2")), (4, m(2.0 - t, "2 − t"))], m(-1.0 / (t * t - 2.0), "−1/(t² − 2)"))
    } else {
        let x = snub_xi();
        (vec![(3, m(1.0 - x * x / 2.0, "1 − ξ²/2")), (5, m(PHI * PHI * (PHI - x * x / 2.0), "φ²(φ − ξ²/2)"))], m((x * x - 2.0) / (x * x - 4.0), "(ξ² − 2)/(ξ² − 4)"))
    }
}

/// The Catalan solid as the polar reciprocal of its Archimedean dual about their common midsphere, shortest edge 1.
fn cat_poly(k: usize, left: bool) -> Polyhedron {
    let arch = arch_poly(CATS[k].arch, left);
    let mut c = polar(&arch, mean_midradius(&arch));
    let e = c.edge_range().0;
    c.scale(1.0 / e);
    c
}

/// Number of faces at each corner.
fn degrees(p: &Polyhedron) -> Vec<usize> {
    let mut d = vec![0; p.verts.len()];
    for f in &p.faces {
        for &i in f {
            d[i] += 1;
        }
    }
    d
}

fn catalan<const K: usize>(p: &P) -> Built {
    let d = &CATS[K];
    let a = p.f("a");
    let snub = ARCHS[d.arch].snub;
    let left = snub && p.u("hand") == 0;
    let mut poly = cat_poly(K, left);
    poly.scale(a);
    rest_on(&mut poly, 0);
    let mut b = solid_built(&poly);
    b.facts = counts(&poly, d.kinds);
    b.fact(Fact::text("Face", d.face));
    match cat_measures(d.arch) {
        Some(c) => {
            for (k, cos) in &c.angles {
                b.fact(fcos(&format!("Face angle at the {k}-face corners"), *cos));
            }
            b.fact(fcos("Dihedral angle (every edge)", c.dih));
            for ((x, y), l) in &c.edges {
                let label = if c.edges.len() == 1 { "Edge length".to_string() } else { format!("Edge from a {x}-face to a {y}-face corner") };
                b.fact(flen(&label, *l, a));
            }
            for (k, r) in &c.dist {
                b.fact(flen(&format!("Centre to a {k}-face corner"), *r, a));
            }
            b.fact(flen("Inradius", c.inr, a));
            b.fact(flen("Midradius", c.mid, a));
            b.fact(farea("Surface area", c.area, a));
            b.fact(fvol("Volume", c.vol, a));
        }
        None => {
            let (angles, dih) = snub_dual_closed(d.arch);
            for (k, cos) in &angles {
                b.fact(fcos(&format!("Face angle at the {k}-face corners"), *cos));
            }
            b.fact(fcos("Dihedral angle (every edge)", dih));
            let (lo, hi) = poly.edge_range();
            b.fact(Fact::len("Short edge", lo));
            b.fact(Fact::len("Long edge", hi));
            let deg = degrees(&poly);
            for k in [3, if d.arch == 6 { 4 } else { 5 }] {
                if let Some(i) = (0..deg.len()).find(|&i| deg[i] == k) {
                    b.fact(Fact::len(&format!("Centre to a {k}-face corner"), poly.verts[i].length()));
                }
            }
            b.fact(Fact::len("Inradius", face_normal(&poly, 0).dot(poly.verts[poly.faces[0][0]])));
            b.fact(Fact::len("Midradius", mean_midradius(&poly)));
            b.fact(Fact::area("Surface area", poly.area()));
            b.fact(Fact::vol("Volume", poly.volume()));
            b.fact(snub_root_fact(d.arch));
            b.note("Lengths, area and volume are computed from the exact corners, which come from the root above.");
        }
    }
    b.fact(Fact::text("Symmetry", d.sym));
    b.fact(Fact::text("Dual", d.dual));
    b
}

// ---------------------------------------------------------- Kepler–Poinsot

struct Kp {
    id: &'static str,
    name: &'static str,
    aka: &'static [&'static str],
    about: &'static str,
    kinds: &'static str,
    schlafli: &'static str,
    density: i64,
    vfig: &'static str,
    dual: &'static str,
    a: f64,
}

const KPS: [Kp; 4] = [
    Kp { id: "small-stellated-dodecahedron", name: "Small stellated dodecahedron", aka: &[],
        about: "Twelve pentagrams, five at each corner: the first stellation of the dodecahedron. Its faces pass through one another; the solid you see is a dodecahedron with a five-sided spike on every face.",
        kinds: "12 pentagrams", schlafli: "{5/2, 5}", density: 3, vfig: "pentagon", dual: "Great dodecahedron", a: 2.7 },
    Kp { id: "great-dodecahedron", name: "Great dodecahedron", aka: &[],
        about: "Twelve regular pentagons, five at each corner, passing through one another. The solid you see is an icosahedron with a three-sided pit in every face.",
        kinds: "12 pentagons", schlafli: "{5, 5/2}", density: 3, vfig: "pentagram", dual: "Small stellated dodecahedron", a: 1.6 },
    Kp { id: "great-stellated-dodecahedron", name: "Great stellated dodecahedron", aka: &[],
        about: "Twelve pentagrams, three at each corner: the last stellation of the dodecahedron. The solid you see is an icosahedron with a three-sided spike on every face.",
        kinds: "12 pentagrams", schlafli: "{5/2, 3}", density: 7, vfig: "triangle", dual: "Great icosahedron", a: 3.0 },
    Kp { id: "great-icosahedron", name: "Great icosahedron", aka: &[],
        about: "Twenty equilateral triangles, five at each corner, passing through one another. Its corners are those of an icosahedron.",
        kinds: "20 equilateral triangles", schlafli: "{3, 5/2}", density: 7, vfig: "pentagram", dual: "Great stellated dodecahedron", a: 2.6 },
];

const KP_BUILD: [fn(&P) -> Built; 4] = [kepler::<0>, kepler::<1>, kepler::<2>, kepler::<3>];

/// Indices of the points on the `rank`-th highest level along `n`.
fn level(v: &[DVec3], n: DVec3, rank: usize) -> Vec<usize> {
    let mut lv: Vec<f64> = Vec::new();
    for p in v {
        let x = p.dot(n);
        if !lv.iter().any(|y| (x - y).abs() < 1e-9) {
            lv.push(x);
        }
    }
    lv.sort_by(|a, b| b.total_cmp(a));
    let t = lv[rank];
    (0..v.len()).filter(|&i| (v[i].dot(n) - t).abs() < 1e-9).collect()
}

/// The star polyhedron with its faces oriented outward, star order for
/// pentagrams, and a 5-fold axis to stand it on.
fn kp_star(k: usize) -> (Polyhedron, DVec3) {
    let pentagram = |o: Vec<usize>| vec![o[0], o[2], o[4], o[1], o[3]];
    match k {
        0 | 1 => {
            let v = cyc_signs([0.0, 1.0, PHI]);
            let mut faces = Vec::new();
            for (i, u) in v.iter().enumerate() {
                let nb: Vec<usize> = (0..v.len()).filter(|&j| j != i && ((v[j] - *u).length() - 2.0).abs() < 1e-9).collect();
                let o = order_ccw(&v, nb, u.normalize());
                faces.push(if k == 0 { pentagram(o) } else { o });
            }
            (Polyhedron::new(v, faces), DVec3::new(0.0, 1.0, PHI))
        }
        2 => {
            let v = plat_points(3);
            let faces = cyc_signs([0.0, PHI, 1.0]).into_iter().map(|n| pentagram(order_ccw(&v, level(&v, n, 1), n.normalize()))).collect();
            (Polyhedron::new(v, faces), DVec3::new(0.0, PHI, 1.0))
        }
        _ => {
            let v = cyc_signs([0.0, 1.0, PHI]);
            let normals = uniq(signs([1.0, 1.0, 1.0]).into_iter().chain(cyc_signs([0.0, PHI, 1.0 / PHI])).collect());
            let faces = normals.into_iter().map(|n| order_ccw(&v, level(&v, n, 1), n.normalize())).collect();
            (Polyhedron::new(v, faces), DVec3::new(0.0, 1.0, PHI))
        }
    }
}

/// The star solid with edge 1, standing on a 5-fold axis.
fn kp_poly(k: usize) -> Polyhedron {
    let (mut star, axis) = kp_star(k);
    let f = &star.faces[0];
    let e = (star.verts[f[0]] - star.verts[f[1]]).length();
    star.scale(1.0 / e);
    turn(&mut star, DQuat::from_rotation_arc(axis.normalize(), DVec3::Z));
    star
}

/// Closed forms for edge 1: circumradius, midradius, inradius, cosine of the
/// dihedral angle, density-weighted volume, visible volume, visible surface
/// area, and the total area of the star faces (each region once).
fn kp_measures(k: usize) -> [M; 8] {
    let r = f64::sqrt;
    match k {
        0 => [
            m(r(10.0 - 2.0 * S5) / 4.0, "√(10 − 2√5)/4"),
            m((S5 - 1.0) / 4.0, "(√5 − 1)/4"),
            m(r(50.0 - 10.0 * S5) / 20.0, "√(50 − 10√5)/20"),
            m(-S5 / 5.0, "−√5/5"),
            m((3.0 * S5 - 5.0) / 4.0, "(3√5 − 5)/4"),
            m((25.0 * S5 - 55.0) / 4.0, "(25√5 − 55)/4"),
            m(15.0 * r(85.0 - 38.0 * S5), "15√(85 − 38√5)"),
            m(3.0 * r(650.0 - 290.0 * S5), "3√(650 − 290√5)"),
        ],
        1 => [
            m(r(10.0 + 2.0 * S5) / 4.0, "√(10 + 2√5)/4"),
            m((1.0 + S5) / 4.0, "(1 + √5)/4"),
            m(r(50.0 + 10.0 * S5) / 20.0, "√(50 + 10√5)/20"),
            m(S5 / 5.0, "√5/5"),
            m((5.0 + 3.0 * S5) / 4.0, "(5 + 3√5)/4"),
            m((5.0 * S5 - 5.0) / 4.0, "(5√5 − 5)/4"),
            m(15.0 * r(5.0 - 2.0 * S5), "15√(5 − 2√5)"),
            m(3.0 * r(25.0 + 10.0 * S5), "3√(25 + 10√5)"),
        ],
        2 => [
            m(r(18.0 - 6.0 * S5) / 4.0, "√(18 − 6√5)/4"),
            m((3.0 - S5) / 4.0, "(3 − √5)/4"),
            m(r(250.0 - 110.0 * S5) / 20.0, "√(250 − 110√5)/20"),
            m(S5 / 5.0, "√5/5"),
            m((7.0 * S5 - 15.0) / 4.0, "(7√5 − 15)/4"),
            m((65.0 * S5 - 145.0) / 4.0, "(65√5 − 145)/4"),
            m(15.0 * r(85.0 - 38.0 * S5), "15√(85 − 38√5)"),
            m(3.0 * r(650.0 - 290.0 * S5), "3√(650 − 290√5)"),
        ],
        _ => [
            m(r(10.0 - 2.0 * S5) / 4.0, "√(10 − 2√5)/4"),
            m((S5 - 1.0) / 4.0, "(√5 − 1)/4"),
            m(r(42.0 - 18.0 * S5) / 12.0, "√(42 − 18√5)/12"),
            m(S5 / 3.0, "√5/3"),
            m((15.0 - 5.0 * S5) / 12.0, "(15 − 5√5)/12"),
            m((83.0 * S5 - 185.0) / 4.0, "(83√5 − 185)/4"),
            m(3.0 * S3 * (16.0 * S5 - 35.0), "3√3(16√5 − 35)"),
            m(5.0 * S3, "5√3"),
        ],
    }
}

fn kepler<const K: usize>(p: &P) -> Built {
    let d = &KPS[K];
    let a = p.f("a");
    let mut star = kp_poly(K);
    star.scale(a);
    let sn = seen(&star);
    let mut b = Built::new(Kind::Space);
    for poly in &sn.polys {
        if poly.len() >= 3 {
            b.mesh.face(poly);
        }
    }
    star.edge_lines(&mut b.lines);
    for [p0, p1] in creases(&sn, &star, 1e-7 * a) {
        b.lines.push(faint(vec![p0, p1], false));
    }
    b.solid = true;
    let [circ, mid, inr, dih, weighted, vis, vis_area, face_area] = kp_measures(K);
    b.facts = vec![
        Fact::count("Vertices", star.verts.len() as i64),
        Fact::count("Edges", star.edges().len() as i64),
        Fact::count("Faces", star.faces.len() as i64),
        Fact::count("Euler characteristic V − E + F", star.euler()),
        Fact::text("Faces by kind", d.kinds),
        Fact::text("Schläfli symbol", d.schlafli),
        Fact::count("Density", d.density),
        Fact::text("Vertex figure", d.vfig),
    ];
    b.fact(flen("Circumradius", circ, a));
    b.fact(flen("Midradius", mid, a));
    b.fact(flen("Inradius (distance to the face planes)", inr, a));
    b.fact(fcos("Dihedral angle", dih));
    b.fact(fvol("Volume you see", vis, a));
    b.fact(farea("Surface you see", vis_area, a));
    b.fact(fvol("Volume counted with density, Σ winding × cell volume", weighted, a));
    b.fact(farea("Area of the star faces, each region once", face_area, a));
    b.fact(Fact::count("Convex cells cut out by the face planes", sn.cells as i64));
    b.fact(Fact::count("Cells inside (winding ≠ 0)", sn.kept as i64));
    let ws: Vec<String> = sn.windings.iter().map(|w| w.to_string()).collect();
    b.fact(Fact::text("Winding numbers of the cells", &ws.join(", ")));
    b.fact(Fact::text("Symmetry", IH));
    b.fact(Fact::text("Dual", d.dual));
    b.note("The faces pass through each other. Space is cut into convex cells by every face plane; each cell gets the winding number of the faces around it. The cells with nonzero winding make the solid you see, and its outer faces make the surface drawn here; the edges of the star faces are drawn in ink and the other creases faintly.");
    b
}

// ------------------------------------------------------- foams and tissue

fn scutoid_poly(r: f64, h: f64, y: f64, cut_share: f64) -> Polyhedron {
    let big = 4.0 * (r + h);
    let mut cell = Cell::cube(DVec3::ZERO, big);
    let eps = 1e-12 * (r + h);
    let mut planes: Vec<(DVec3, f64)> = vec![(DVec3::Z, h / 2.0), (-DVec3::Z, h / 2.0)];
    // Five side planes of a regular pentagon with a corner C on +y.
    let rho = r * (PI / 5.0).cos();
    for k in 0..5 {
        let t = FRAC_PI_2 + PI / 5.0 + TAU * k as f64 / 5.0;
        planes.push((DVec3::new(t.cos(), t.sin(), 0.0), rho));
    }
    // The seventh seed: its bisector cuts the edge above C from the Y corner
    // up, and the top face along a line a share `cut_share` down each side.
    let zy = -h / 2.0 + y * h;
    let delta = cut_share * r * (1.0 - (PI / 10.0).sin());
    let n = DVec3::new(0.0, h / 2.0 - zy, delta).normalize();
    planes.push((n, n.dot(DVec3::new(0.0, r, zy))));
    for (i, (n, d)) in planes.into_iter().enumerate() {
        if let Some(c) = cell.clip(n, d, i as i32, eps) {
            cell = c;
        }
    }
    cell_poly(&cell, 1e-9 * (r + h))
}

fn scutoid(p: &P) -> Built {
    let (r, h, y, cs) = (p.f("r"), p.f("h"), p.f("y"), p.f("cut"));
    let poly = scutoid_poly(r, h, y, cs);
    let mut b = solid_built(&poly);
    b.facts = counts(&poly, "a pentagon below, a hexagon above; on the sides 3 quadrilaterals, 2 pentagons and 1 triangle");
    let e = 2.0 * r * (PI / 5.0).sin();
    let a5 = 2.5 * r * r * (TAU / 5.0).sin();
    let cutoff = (cs * e).powi(2) * (0.6 * PI).sin() * (h - y * h) / 6.0;
    b.fact(Fact::len("Side of the pentagon", e).exact("2r sin 36°"));
    b.fact(Fact::area("Pentagon area", a5).exact("(5/8)√(10 + 2√5) · r²"));
    b.fact(Fact::vol("Volume", a5 * h - cutoff).exact("A₅h − (1/6)(c·e)² sin 108° (h − y)"));
    b.fact(Fact::area("Surface area", poly.area()));
    b.fact(Fact::len("Height of the Y corner", y * h));
    b.fact(Fact::text("Construction", "Voronoi cell of a seed among six neighbours (five beside it, one above and outward), cut by z = 0 and z = h"));
    b.note("The volume is the pentagonal prism less the corner tetrahedron the seventh seed's plane cuts off; c is the share of each side cut and e the side.");
    b
}

/// The Voronoi cell of the origin in the body-centred cubic lattice of cube edge 1.
fn kelvin_poly() -> Polyhedron {
    let mut pts = Vec::new();
    for i in -2..=2 {
        for j in -2..=2 {
            for k in -2..=2 {
                let v = DVec3::new(i as f64, j as f64, k as f64);
                pts.push(v);
                pts.push(v + DVec3::splat(0.5));
            }
        }
    }
    voronoi(DVec3::ZERO, &pts, 1.0)
}

fn packed(cells: &[(DVec3, Polyhedron, f32)], gap: f64, colour: bool) -> Built {
    let mut b = Built::new(Kind::Space);
    let c = cells.iter().map(|x| x.0).sum::<DVec3>() / cells.len() as f64;
    for (seed, poly, val) in cells {
        let mut q = poly.clone();
        shift(&mut q, -c + (*seed - c) * gap);
        let mut mesh = TriMesh::new();
        q.mesh(&mut mesh);
        if colour {
            mesh.color_by(|_| *val as f64);
        }
        b.mesh.append(&mesh);
        q.edge_lines(&mut b.lines);
    }
    b.solid = true;
    b
}

fn kelvin(p: &P) -> Built {
    let a = p.f("a");
    let lat = 2.0 * S2 * a;
    let mut cell = kelvin_poly();
    cell.scale(lat);
    let mut b = if p.u("show") == 0 {
        solid_built(&cell)
    } else {
        let centres = [(0.0, 0.0, 0.0), (0.5, 0.5, 0.5), (0.5, 0.5, -0.5), (0.5, -0.5, 0.5), (-0.5, 0.5, 0.5), (1.0, 0.0, 0.0), (0.0, 1.0, 0.0), (0.0, 0.0, 1.0)];
        let cells: Vec<(DVec3, Polyhedron, f32)> = centres
            .iter()
            .map(|&(x, y, z)| {
                let s = DVec3::new(x, y, z) * lat;
                let mut q = cell.clone();
                shift(&mut q, s);
                (s, q, 0.5)
            })
            .collect();
        packed(&cells, p.f("gap"), false)
    };
    let mut facts = counts(&cell, "6 squares, 8 regular hexagons");
    facts.push(flen("Lattice constant (cube edge)", m(2.0 * S2, "2√2"), a));
    facts.push(fvol("Volume of a cell", m(8.0 * S2, "8√2"), a));
    facts.push(farea("Surface area of a cell", m(6.0 + 12.0 * S3, "6 + 12√3"), a));
    facts.push(flen("Circumradius", m(10f64.sqrt() / 2.0, "√10/2"), a));
    let q = (6.0 + 12.0 * S3) / (8.0 * S2).powf(2.0 / 3.0);
    facts.push(Fact::num("Area of a unit-volume cell (flat faces)", q).exact("(6 + 12√3)/(8√2)^(2/3)"));
    facts.push(Fact::num("Same, Kelvin's curved cell (published value)", 5.306));
    facts.push(Fact::text("Packing", "fills space: one cell at each point of the body-centred cubic lattice; two cells share each face, three meet along each edge and four at each corner"));
    b.facts = facts;
    b.note("This is the flat-faced cell. In Kelvin's minimal foam the hexagons bow slightly into saddles so that films meet at 120° and edges at about 109.47° (Plateau's laws), which lowers the area by about 0.2%.");
    b
}

/// The eight Voronoi cells of the A15 lattice in the unit cube: seed, cell.
fn a15_cells() -> Vec<(DVec3, Polyhedron)> {
    let base = [
        DVec3::new(0.0, 0.0, 0.0),
        DVec3::new(0.5, 0.5, 0.5),
        DVec3::new(0.25, 0.0, 0.5),
        DVec3::new(0.75, 0.0, 0.5),
        DVec3::new(0.5, 0.25, 0.0),
        DVec3::new(0.5, 0.75, 0.0),
        DVec3::new(0.0, 0.5, 0.25),
        DVec3::new(0.0, 0.5, 0.75),
    ];
    let mut all = Vec::new();
    for i in -2..=2 {
        for j in -2..=2 {
            for k in -2..=2 {
                for b in base {
                    all.push(b + DVec3::new(i as f64, j as f64, k as f64));
                }
            }
        }
    }
    base.iter().map(|&s| (s, voronoi(s, &all, 1.0))).collect()
}

/// Volume and surface area of the dodecahedral and the fourteen-faced cell
/// for a unit cube. The corners are rational, so the volumes are too.
fn wp_measures() -> [[M; 2]; 2] {
    [
        [m(125.0 / 1024.0, "125/1024"), m(75.0 * S5 / 128.0, "75√5/128")],
        [m(129.0 / 1024.0, "129/1024"), m((117.0 + 75.0 * S5 + 92.0 * S6) / 384.0, "(117 + 75√5 + 92√6)/384")],
    ]
}

fn weaire_phelan(p: &P) -> Built {
    let l = p.f("l");
    let cells = a15_cells();
    let show = p.u("show");
    let mut scaled: Vec<(DVec3, Polyhedron, f32)> = cells
        .iter()
        .map(|(s, c)| {
            let mut q = c.clone();
            q.scale(l);
            (*s * l, q, if c.faces.len() == 12 { 0.25 } else { 0.75 })
        })
        .collect();
    let mut b = if show == 0 {
        packed(&scaled, p.f("gap"), true)
    } else {
        let want = if show == 1 { 12 } else { 14 };
        let (s, mut q, _) = scaled.drain(..).find(|x| x.1.faces.len() == want).unwrap_or_else(|| (DVec3::ZERO, Polyhedron::default(), 0.0));
        shift(&mut q, -s);
        solid_built(&q)
    };
    let cell_text = |faces: usize| -> String {
        let c = cells.iter().find(|x| x.1.faces.len() == faces).map(|x| &x.1);
        c.map_or(String::new(), |c| format!("{} vertices, {} edges, {} faces: {}", c.verts.len(), c.edges().len(), c.faces.len(), kinds_text(c)))
    };
    let [[vd, ad], [vt, at]] = wp_measures();
    let cube = |label: &str, k: M, unit: &str, pw: i32| with_exact(Fact::vol(label, k.c * l.powi(pw)), &times(k.s, unit));
    b.fact(Fact::text("Cells in one cube", "8: 2 pentagonal dodecahedra and 6 fourteen-faced cells"));
    b.fact(Fact::text("Dodecahedral cell", &cell_text(12)));
    b.fact(Fact::text("Fourteen-faced cell", &cell_text(14)));
    b.fact(cube("Volume of a dodecahedral cell", vd, "L³", 3));
    b.fact(cube("Volume of a fourteen-faced cell", vt, "L³", 3));
    b.fact(Fact::vol("Mean cell volume", l * l * l / 8.0).exact("L³/8"));
    let mut f = cube("Surface area of a dodecahedral cell", ad, "L²", 2);
    f.unit = "area";
    b.fact(f);
    let mut f = cube("Surface area of a fourteen-faced cell", at, "L²", 2);
    f.unit = "area";
    b.fact(f);
    // Mean full surface of a cell when the mean cell volume is 1, the usual measure of a foam.
    let wp = (2.0 * ad.c + 6.0 * at.c) / 8.0 * 4.0;
    let kel = (6.0 + 12.0 * S3) / (8.0 * S2).powf(2.0 / 3.0);
    b.fact(Fact::num("Mean cell area at unit mean volume, flat Weaire–Phelan", wp).exact("(117 + 150√5 + 92√6)/128"));
    b.fact(Fact::num("Same for the flat Kelvin cell", kel).exact("(6 + 12√3)/(8√2)^(2/3)"));
    b.fact(Fact::num("Flat Weaire–Phelan less than flat Kelvin, per cent", 100.0 * (1.0 - wp / kel)));
    b.fact(Fact::text("Published values for the curved foams", "Kelvin 5.306, Weaire–Phelan 5.288 (equal-volume cells)"));
    b.note("These are the flat-faced Voronoi cells, so the two kinds differ in volume: 125/1024 and 129/1024 of the cube, where the real foam has 128/1024 each. In the foam the films curve (Plateau's laws) until every cell has the same volume. The comparison above is flat against flat; the flat Weaire–Phelan cells already have less area than Kelvin's curved ones.");
    b
}

// --------------------------------------------------------------------- tests

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(id: &str) -> Spec {
        specs().into_iter().find(|s| s.id == id).unwrap_or_else(|| panic!("no spec {id}"))
    }

    fn build(id: &str, set: &[(&str, f64)]) -> Built {
        let s = spec(id);
        (s.build)(&P::with(&s, set))
    }

    fn fact(b: &Built, label: &str) -> f64 {
        b.facts.iter().find(|f| f.label == label).and_then(|f| f.value).unwrap_or_else(|| panic!("no fact {label}"))
    }

    fn close(a: f64, b: f64, tol: f64) -> bool {
        (a - b).abs() <= tol * a.abs().max(b.abs()).max(1.0)
    }

    fn closed(b: &Built) {
        let mut m = b.mesh.clone();
        m.weld(1e-9);
        assert_eq!(m.boundary_edges(), 0, "open mesh");
        assert!(m.volume() > 0.0, "mesh faces inward");
    }

    fn edges_equal(p: &Polyhedron, a: f64) {
        for [i, j] in p.edges() {
            let l = (p.verts[i] - p.verts[j]).length();
            assert!((l - a).abs() < 1e-12 * a.max(1.0), "edge {l} vs {a}");
        }
    }

    fn planar(p: &Polyhedron) {
        for f in 0..p.faces.len() {
            let pts = p.face_points(f);
            let n = unit_normal(&pts);
            let d = n.dot(pts[0]);
            for q in &pts {
                assert!((n.dot(*q) - d).abs() < 1e-12, "face {f} not flat");
            }
        }
    }

    fn regular_faces(p: &Polyhedron) {
        for f in 0..p.faces.len() {
            let pts = p.face_points(f);
            let c = centroid(&pts);
            let e0 = (pts[1] - pts[0]).length();
            let r0 = (pts[0] - c).length();
            for k in 0..pts.len() {
                assert!(((pts[(k + 1) % pts.len()] - pts[k]).length() - e0).abs() < 1e-12);
                assert!(((pts[k] - c).length() - r0).abs() < 1e-12);
            }
        }
    }

    fn outward(p: &Polyhedron) {
        for f in 0..p.faces.len() {
            let pts = p.face_points(f);
            assert!(unit_normal(&pts).dot(centroid(&pts)) > 0.0, "face {f} faces inward");
        }
    }

    fn canonical(seq: Vec<usize>) -> Vec<usize> {
        let n = seq.len();
        let mut best: Option<Vec<usize>> = None;
        for rev in [false, true] {
            let s: Vec<usize> = if rev { seq.iter().rev().copied().collect() } else { seq.clone() };
            for k in 0..n {
                let r: Vec<usize> = (0..n).map(|i| s[(i + k) % n]).collect();
                if best.as_ref().map_or(true, |b| r < *b) {
                    best = Some(r);
                }
            }
        }
        best.unwrap_or_default()
    }

    /// Side counts of the faces around a corner, in order.
    fn vertex_config(p: &Polyhedron, v: usize) -> Vec<usize> {
        let axis = p.verts[v].normalize();
        let (u, w) = plane_basis(axis);
        let mut fs: Vec<(f64, usize)> = p
            .faces
            .iter()
            .enumerate()
            .filter(|(_, f)| f.contains(&v))
            .map(|(i, f)| {
                let c = centroid(&p.face_points(i)) - p.verts[v];
                (c.dot(w).atan2(c.dot(u)), f.len())
            })
            .collect();
        fs.sort_by(|a, b| a.0.total_cmp(&b.0));
        canonical(fs.iter().map(|x| x.1).collect())
    }

    #[test]
    fn platonic_solids_are_exact() {
        let want = [(4, 6, 4), (8, 12, 6), (6, 12, 8), (20, 30, 12), (12, 30, 20)];
        for k in 0..5 {
            let p = plat_poly(k);
            assert_eq!((p.verts.len(), p.edges().len(), p.faces.len()), want[k]);
            assert_eq!(p.euler(), 2);
            edges_equal(&p, 1.0);
            planar(&p);
            regular_faces(&p);
            outward(&p);
            let [area, vol, circ, mid, inr, dih] = plat_measures(k);
            assert!(close(p.area(), area.c, 1e-12) && close(p.volume(), vol.c, 1e-12), "{k}");
            assert!(p.verts.iter().all(|v| close(v.length(), circ.c, 1e-12)));
            assert!(p.edges().iter().all(|&[i, j]| close(((p.verts[i] + p.verts[j]) * 0.5).length(), mid.c, 1e-12)));
            assert!((0..p.faces.len()).all(|f| close(face_normal(&p, f).dot(p.verts[p.faces[f][0]]), inr.c, 1e-12)));
            assert!(dihedral_list(&p).iter().all(|(_, x)| (x - dih.c.acos()).abs() < 1e-12));
            let mut mesh = TriMesh::new();
            p.mesh(&mut mesh);
            assert!(close(mesh.volume(), vol.c, 1e-12));
        }
    }

    #[test]
    fn archimedean_solids_are_uniform_and_exact() {
        let want = [(12, 18, 8), (12, 24, 14), (24, 36, 14), (24, 36, 14), (24, 48, 26), (48, 72, 26), (24, 60, 38), (30, 60, 32), (60, 90, 32), (60, 90, 32), (60, 120, 62), (120, 180, 62), (60, 150, 92)];
        for k in 0..13 {
            for left in [true, false] {
                let p = arch_poly(k, left);
                assert_eq!((p.verts.len(), p.edges().len(), p.faces.len()), want[k], "{}", ARCHS[k].name);
                assert_eq!(p.euler(), 2);
                edges_equal(&p, 1.0);
                planar(&p);
                regular_faces(&p);
                outward(&p);
                let c0 = vertex_config(&p, 0);
                for v in 0..p.verts.len() {
                    assert_eq!(vertex_config(&p, v), c0, "{} is not vertex-transitive", ARCHS[k].name);
                }
                let cfg: Vec<String> = c0.iter().map(|x| x.to_string()).collect();
                assert_eq!(canonical(ARCHS[k].config.split('.').map(|x| x.parse().unwrap()).collect()), c0, "{} config {}", ARCHS[k].name, cfg.join("."));
                let ms = arch_measures(k);
                assert!(close(p.area(), ms.area.c, 1e-12), "{} area {} vs {}", ARCHS[k].name, p.area(), ms.area.c);
                assert!(close(p.volume(), ms.vol.c, 1e-12), "{} volume {} vs {}", ARCHS[k].name, p.volume(), ms.vol.c);
                assert!(p.verts.iter().all(|v| close(v.length(), ms.circ.c, 1e-12)), "{} circumradius", ARCHS[k].name);
                assert!(close(mean_midradius(&p), ms.mid.c, 1e-12), "{} midradius", ARCHS[k].name);
                for ((x, y), ang) in dihedral_list(&p) {
                    if let Some((_, c)) = ms.dih.iter().find(|(q, _)| *q == (x, y)) {
                        assert!((ang - c.c.acos()).abs() < 1e-12, "{} dihedral {x}-{y}", ARCHS[k].name);
                    } else {
                        assert!(ms.dih.is_empty(), "{} has no dihedral {x}-{y}", ARCHS[k].name);
                    }
                }
                if !ARCHS[k].snub {
                    break;
                }
            }
        }
        // The two hands of a snub are mirror images, not rotations of each other.
        for k in [6, 12] {
            let l = arch_poly(k, true);
            let r = arch_poly(k, false);
            let mirrored: Vec<DVec3> = l.verts.iter().map(|v| DVec3::new(-v.x, v.y, v.z)).collect();
            assert!(mirrored.iter().all(|v| r.verts.iter().any(|w| (*v - *w).length() < 1e-9)));
            assert!(!l.verts.iter().all(|v| r.verts.iter().any(|w| (*v - *w).length() < 1e-9)));
        }
    }

    #[test]
    fn snub_roots_and_group() {
        let t = tribonacci();
        assert!((t * t * t - t * t - t - 1.0).abs() < 1e-14);
        let x = snub_xi();
        assert!((x * x * x - 2.0 * x - PHI).abs() < 1e-14);
        assert_eq!(rot_icosahedral().len(), 60);
        assert!(rot_icosahedral().iter().all(|r| (r.determinant() - 1.0).abs() < 1e-12));
    }

    #[test]
    fn catalan_solids_are_exact_duals() {
        for k in 0..13 {
            let ak = CATS[k].arch;
            let arch = arch_poly(ak, true);
            let c = cat_poly(k, true);
            let name = CATS[k].name;
            assert_eq!(c.faces.len(), arch.verts.len(), "{name}: faces = corners of the dual");
            assert_eq!(c.verts.len(), arch.faces.len(), "{name}: corners = faces of the dual");
            assert_eq!(c.edges().len(), arch.edges().len());
            assert_eq!(c.euler(), 2);
            planar(&c);
            outward(&c);
            assert!(close(c.edge_range().0, 1.0, 1e-12));
            // One dihedral angle, one inradius, one midradius.
            let dl = dihedral_list(&c);
            assert!(dl.iter().all(|(_, x)| (x - dl[0].1).abs() < 1e-12), "{name}: dihedral");
            let inr = face_normal(&c, 0).dot(c.verts[c.faces[0][0]]);
            assert!((0..c.faces.len()).all(|f| close(face_normal(&c, f).dot(c.verts[c.faces[f][0]]), inr, 1e-12)), "{name}: insphere");
            let mids: Vec<f64> = c.edges().iter().map(|&[i, j]| {
                let (p, q) = (c.verts[i], c.verts[j]);
                let d = (q - p).normalize();
                (p - d * p.dot(d)).length()
            }).collect();
            assert!(mids.iter().all(|x| close(*x, mids[0], 1e-12)), "{name}: midsphere");
            let deg = degrees(&c);
            let mut mesh = TriMesh::new();
            c.mesh(&mut mesh);
            assert!(close(mesh.volume(), c.volume(), 1e-12));
            match cat_measures(ak) {
                Some(cm) => {
                    assert!(close(c.area(), cm.area.c, 1e-12), "{name}: area {} vs {}", c.area(), cm.area.c);
                    assert!(close(c.volume(), cm.vol.c, 1e-12), "{name}: volume");
                    assert!(close(inr, cm.inr.c, 1e-12), "{name}: inradius");
                    assert!(close(mids[0], cm.mid.c, 1e-12), "{name}: midradius");
                    assert!((dl[0].1 - cm.dih.c.acos()).abs() < 1e-12, "{name}: dihedral");
                    for f in 0..c.faces.len() {
                        let fv = &c.faces[f];
                        for i in 0..fv.len() {
                            let (pv, cv, nv) = (c.verts[fv[(i + fv.len() - 1) % fv.len()]], c.verts[fv[i]], c.verts[fv[(i + 1) % fv.len()]]);
                            let ang = (pv - cv).angle_between(nv - cv);
                            let want = cm.angles.iter().find(|(d, _)| *d == deg[fv[i]]).unwrap_or_else(|| panic!("{name}: degree {}", deg[fv[i]])).1;
                            assert!((ang - want.c.acos()).abs() < 1e-12, "{name}: face angle");
                        }
                    }
                    for [i, j] in c.edges() {
                        let key = (deg[i].min(deg[j]), deg[i].max(deg[j]));
                        let want = cm.edges.iter().find(|(e, _)| *e == key).unwrap_or_else(|| panic!("{name}: edge {key:?}")).1;
                        assert!(close((c.verts[i] - c.verts[j]).length(), want.c, 1e-12), "{name}: edge {key:?}");
                    }
                    for (i, v) in c.verts.iter().enumerate() {
                        let want = cm.dist.iter().find(|(d, _)| *d == deg[i]).unwrap_or_else(|| panic!("{name}: corner")).1;
                        assert!(close(v.length(), want.c, 1e-12), "{name}: corner distance");
                    }
                }
                None => {
                    let (angles, dih) = snub_dual_closed(ak);
                    assert!((dl[0].1 - dih.c.acos()).abs() < 1e-12, "{name}: dihedral");
                    for f in 0..c.faces.len() {
                        let fv = &c.faces[f];
                        for i in 0..fv.len() {
                            let (pv, cv, nv) = (c.verts[fv[(i + fv.len() - 1) % fv.len()]], c.verts[fv[i]], c.verts[fv[(i + 1) % fv.len()]]);
                            let want = angles.iter().find(|(d, _)| *d == deg[fv[i]]).unwrap().1;
                            assert!(((pv - cv).angle_between(nv - cv) - want.c.acos()).abs() < 1e-11, "{name}: face angle");
                        }
                    }
                    let (lo, hi) = c.edge_range();
                    let ratio = if ak == 6 { (tribonacci() + 1.0) / 2.0 } else { let x = snub_xi() * snub_xi() - 2.0; (1.0 + x) / (2.0 - x * x) };
                    assert!(close(hi / lo, ratio, 1e-12), "{name}: edge ratio {}", hi / lo);
                }
            }
        }
    }

    #[test]
    fn kepler_poinsot_solids() {
        let want = [(12, 30, 12, -6), (12, 30, 12, -6), (20, 30, 12, 2), (12, 30, 20, 2)];
        for k in 0..4 {
            let star = kp_poly(k);
            let name = KPS[k].name;
            assert_eq!((star.verts.len(), star.edges().len(), star.faces.len(), star.euler()), want[k], "{name}");
            edges_equal(&star, 1.0);
            planar(&star);
            let [circ, mid, inr, dih, weighted, vis, vis_area, face_area] = kp_measures(k);
            assert!(star.verts.iter().all(|v| close(v.length(), circ.c, 1e-12)), "{name}: circumradius");
            assert!(close(mean_midradius(&star), mid.c, 1e-12), "{name}: midradius");
            assert!((0..star.faces.len()).all(|f| close(face_normal(&star, f).dot(star.verts[star.faces[f][0]]), inr.c, 1e-12)), "{name}: inradius");
            assert!(dihedral_list(&star).iter().all(|(_, x)| (x.cos() - dih.c).abs() < 1e-12), "{name}: dihedral");
            assert!(close(star.volume(), weighted.c, 1e-12), "{name}: density volume {} vs {}", star.volume(), weighted.c);
            let sn = seen(&star);
            assert_eq!(*sn.windings.last().unwrap(), KPS[k].density, "{name}: density");
            assert!(sn.windings.iter().all(|w| *w >= 0));
            // Σ winding × cell volume is the divergence-theorem volume of the star faces.
            assert!(close(sn.weighted, star.volume(), 1e-12), "{name}: {} vs {}", sn.weighted, star.volume());
            let area_seen: f64 = sn.polys.iter().map(|q| newell(q).1).sum();
            assert!(close(sn.vol, vis.c, 1e-12), "{name}: visible volume {} vs {}", sn.vol, vis.c);
            assert!(close(area_seen, vis_area.c, 1e-12), "{name}: visible area {} vs {}", area_seen, vis_area.c);
            // Region area of the star faces: pentagram = winding area less the inner pentagon once.
            let region: f64 = (0..star.faces.len())
                .map(|f| {
                    let pts = star.face_points(f);
                    let w = newell(&pts).1;
                    if k == 0 || k == 2 {
                        let s = 1.0 / PHI.powi(3);
                        w - s * s * (25.0 + 10.0 * S5).sqrt() / 4.0
                    } else {
                        w
                    }
                })
                .sum();
            assert!(close(region, face_area.c, 1e-12), "{name}: face area");
            let b = build(KPS[k].id, &[]);
            closed(&b);
            assert!(b.solid);
            assert!(close(b.mesh.volume(), sn.vol * KPS[k].a.powi(3), 1e-11), "{name}: mesh volume");
            assert_eq!(b.lines.iter().filter(|l| l.tone == super::super::Tone::Ink).count(), 30);
        }
    }

    #[test]
    fn visible_solids_match_independent_decompositions() {
        // Small stellated dodecahedron: a dodecahedron with twelve pentagonal pyramids.
        // Core faces are the inner pentagons (side 1/φ³); spike tips are the corners.
        let s = 1.0 / PHI.powi(3);
        let pent = s * s * (25.0 + 10.0 * S5).sqrt() / 4.0;
        let ssd = kp_poly(0);
        let r = ssd.verts[0].length();
        // Twelve pyramids from the centre over the core faces, plus twelve spikes, make 12 · pent · R / 3.
        assert!(close(seen(&ssd).vol, 4.0 * pent * r, 1e-12));
        // The core really is a regular dodecahedron of edge 1/φ³ with inradius = distance of the face planes.
        let core = plat_measures(3);
        assert!(close(core[4].c * s, face_normal(&ssd, 0).dot(ssd.verts[ssd.faces[0][0]]), 1e-12));
        // Great stellated dodecahedron: an icosahedron of edge 1/φ³ with twenty triangular spikes.
        let gsd = kp_poly(2);
        let tri = S3 / 4.0 * s * s;
        assert!(close(seen(&gsd).vol, 20.0 * tri * gsd.verts[0].length() / 3.0, 1e-12));
        // Great dodecahedron: an icosahedron with twenty tetrahedral pits.
        let gd = kp_poly(1);
        let ico = hull(&gd.verts);
        let pits: f64 = (0..ico.faces.len())
            .map(|f| {
                let p = ico.face_points(f);
                let apex = (p[0] + p[1] + p[2]) / (2.0 + S5);
                (p[0] - apex).dot((p[1] - apex).cross(p[2] - apex)).abs() / 6.0
            })
            .sum();
        assert!(close(seen(&gd).vol, ico.volume() - pits, 1e-12));
        // Great icosahedron: count grid points with nonzero winding.
        let gi = kp_poly(3);
        let sn = seen(&gi);
        let centers: Vec<DVec3> = (0..gi.faces.len()).map(|f| centroid(&gi.face_points(f))).collect();
        let r = gi.verts[0].length();
        let n = 48;
        let h = 2.0 * r / n as f64;
        let mut inside = 0;
        for i in 0..n {
            for j in 0..n {
                for k in 0..n {
                    let x = DVec3::new(-r + (i as f64 + 0.5) * h, -r + (j as f64 + 0.5) * h, -r + (k as f64 + 0.5) * h);
                    if winding(&gi, &centers, x).round() as i64 != 0 {
                        inside += 1;
                    }
                }
            }
        }
        let est = inside as f64 * h * h * h;
        assert!((est - sn.vol).abs() < 0.03 * sn.vol, "{est} vs {}", sn.vol);
    }

    #[test]
    fn prisms_pyramids_and_kin_measure_right() {
        for n in [3, 4, 5, 6, 7, 8, 12] {
            let b = build("prism", &[("n", n as f64), ("a", 1.3), ("h", 0.9)]);
            closed(&b);
            assert!(close(b.mesh.volume(), fact(&b, "Volume"), 1e-12));
            assert!(close(b.mesh.area(), fact(&b, "Surface area"), 1e-12));
            let ap = antiprism_poly(n, 1.0);
            edges_equal(&ap, 1.0);
            outward(&ap);
            let b = build("antiprism", &[("n", n as f64), ("a", 1.0)]);
            assert!(close(ap.volume(), fact(&b, "Volume"), 1e-12), "antiprism {n}");
            assert!(close(ap.area(), fact(&b, "Surface area"), 1e-12));
            let b = build("pyramid", &[("n", n as f64), ("a", 1.1), ("h", 1.7)]);
            closed(&b);
            assert!(close(b.mesh.volume(), fact(&b, "Volume"), 1e-12));
            assert!(close(b.mesh.area(), fact(&b, "Surface area"), 1e-12));
            let b = build("bipyramid", &[("n", n as f64), ("a", 1.1), ("h", 0.8)]);
            closed(&b);
            assert!(close(b.mesh.volume(), fact(&b, "Volume"), 1e-12));
            assert!(close(b.mesh.area(), fact(&b, "Surface area"), 1e-12));
        }
        // The triangular antiprism is the octahedron.
        assert!(close(antiprism_poly(3, 1.0).volume(), S2 / 3.0, 1e-12));
        for (id, set) in [("cuboid", vec![]), ("wedge", vec![]), ("wedge", vec![("c", 3.5)]), ("parallelepiped", vec![]), ("rhombohedron", vec![]), ("rhombohedron", vec![("angle", 100.0)])] {
            let b = build(id, &set);
            closed(&b);
            assert!(close(b.mesh.volume(), fact(&b, "Volume"), 1e-12), "{id}");
            assert!(close(b.mesh.area(), fact(&b, "Surface area"), 1e-12), "{id}");
        }
        // Impossible angles are moved until they meet.
        let b = build("parallelepiped", &[("alpha", 150.0), ("beta", 150.0), ("gamma", 150.0)]);
        closed(&b);
        assert!(close(b.mesh.volume(), fact(&b, "Volume"), 1e-12));
        // At 90° the rhombohedron is a cube.
        let b = build("rhombohedron", &[("a", 1.5), ("angle", 90.0)]);
        assert!(close(fact(&b, "Volume"), 3.375, 1e-12));
    }

    #[test]
    fn trapezohedron_is_the_antiprism_dual() {
        for n in 3..=12 {
            let t = trapezohedron_poly(n);
            let anti = antiprism_poly(n, 1.0);
            assert_eq!(t.faces.len(), anti.verts.len());
            assert_eq!(t.verts.len(), anti.faces.len());
            assert_eq!(t.edges().len(), anti.edges().len());
            assert!(t.faces.iter().all(|f| f.len() == 4), "kites");
            planar(&t);
            outward(&t);
            let dl = dihedral_list(&t);
            assert!(dl.iter().all(|(_, x)| (x - dl[0].1).abs() < 1e-12));
            // Kites: two pairs of equal adjacent sides.
            for f in 0..t.faces.len() {
                let p = t.face_points(f);
                let e: Vec<f64> = (0..4).map(|i| (p[(i + 1) % 4] - p[i]).length()).collect();
                assert!(((e[0] - e[1]).abs() < 1e-12 && (e[2] - e[3]).abs() < 1e-12) || ((e[1] - e[2]).abs() < 1e-12 && (e[3] - e[0]).abs() < 1e-12));
            }
        }
        // The trigonal one is a cube.
        let t = trapezohedron_poly(3);
        let (lo, hi) = t.edge_range();
        assert!(close(lo, hi, 1e-12));
        assert!(dihedral_list(&t).iter().all(|(_, x)| (x - FRAC_PI_2).abs() < 1e-12));
    }

    #[test]
    fn cupolas_and_the_rotunda() {
        for (k, want) in [(0usize, (9, 15, 8)), (1, (12, 20, 10)), (2, (15, 25, 12))] {
            let n = k + 3;
            let p = cupola_poly(n, 1.0);
            assert_eq!((p.verts.len(), p.edges().len(), p.faces.len()), want);
            edges_equal(&p, 1.0);
            planar(&p);
            regular_faces(&p);
            outward(&p);
            let b = build("cupola", &[("kind", k as f64), ("a", 1.0)]);
            assert!(close(p.volume(), fact(&b, "Volume"), 1e-12), "cupola {n}");
            assert!(close(p.area(), fact(&b, "Surface area"), 1e-12), "cupola {n}");
            let hz = p.verts.iter().map(|v| v.z).fold(f64::MIN, f64::max) - p.verts.iter().map(|v| v.z).fold(f64::MAX, f64::min);
            assert!(close(hz, fact(&b, "Height"), 1e-12));
        }
        let r = rotunda_poly(1.0);
        assert_eq!((r.verts.len(), r.edges().len(), r.faces.len()), (20, 35, 17));
        edges_equal(&r, 1.0);
        planar(&r);
        regular_faces(&r);
        let b = build("rotunda", &[("a", 1.0)]);
        assert!(close(r.volume(), fact(&b, "Volume"), 1e-12));
        assert!(close(r.area(), fact(&b, "Surface area"), 1e-12));
        assert!(close(fact(&b, "Volume") * 2.0, arch_measures(7).vol.c, 1e-12));
    }

    #[test]
    fn frustum_formula() {
        for n in [3, 4, 6, 9] {
            let b = build("frustum", &[("n", n as f64), ("r1", 1.3), ("r2", 0.4), ("h", 1.1)]);
            closed(&b);
            assert!(close(b.mesh.volume(), fact(&b, "Volume"), 1e-12));
            assert!(close(b.mesh.area(), fact(&b, "Surface area"), 1e-12));
        }
        let (r1, r2, h) = (1.3, 0.4, 1.1);
        let b = build("frustum", &[("round", 1.0), ("r1", r1), ("r2", r2), ("h", h)]);
        closed(&b);
        let v = super::super::kit::integrate(|z| PI * (r1 + (r2 - r1) * z / h).powi(2), 0.0, h);
        assert!(close(fact(&b, "Volume"), v, 1e-12));
        // The drawing converges to the exact value: 128 strips are within 0.1%.
        assert!((b.mesh.volume() - v).abs() < 1e-3 * v);
    }

    #[test]
    fn prismatoid_formula_is_exact() {
        for (n1, n2, tw) in [(4, 3, 0.0), (5, 3, 17.0), (6, 6, 30.0), (6, 6, 0.0), (3, 8, 45.0), (12, 5, 80.0)] {
            let b = build("prismatoid", &[("n1", n1 as f64), ("n2", n2 as f64), ("twist", tw), ("r1", 1.3), ("r2", 0.7), ("h", 1.2)]);
            closed(&b);
            assert!(close(b.mesh.volume(), fact(&b, "Volume"), 1e-12), "{n1} {n2} {tw}: {} vs {}", b.mesh.volume(), fact(&b, "Volume"));
        }
    }

    #[test]
    fn scutoid_is_well_formed() {
        for (y, c) in [(0.5, 0.45), (0.2, 0.2), (0.8, 0.8)] {
            let p = scutoid_poly(1.0, 2.0, y, c);
            assert_eq!((p.verts.len(), p.edges().len(), p.faces.len()), (12, 18, 8));
            planar(&p);
            outward(&p);
            let fc = p.face_counts();
            assert_eq!(fc.get(&3), Some(&1));
            assert_eq!(fc.get(&4), Some(&3));
            assert_eq!(fc.get(&5), Some(&3));
            assert_eq!(fc.get(&6), Some(&1));
            // Exactly one corner lies strictly between the two planes: the Y.
            let mid: Vec<&DVec3> = p.verts.iter().filter(|v| v.z.abs() < 1.0 - 1e-9).collect();
            assert_eq!(mid.len(), 1);
            assert!((mid[0].z - (-1.0 + 2.0 * y)).abs() < 1e-12);
            let b = build("scutoid", &[("y", y), ("cut", c)]);
            closed(&b);
            assert!(close(p.volume(), fact(&b, "Volume"), 1e-12));
        }
    }

    #[test]
    fn kelvin_cell_is_the_bcc_voronoi_cell() {
        let p = kelvin_poly();
        assert_eq!((p.verts.len(), p.edges().len(), p.faces.len()), (24, 36, 14));
        edges_equal(&p, S2 / 4.0);
        regular_faces(&p);
        assert!(close(p.volume(), 0.5, 1e-12));
        let b = build("kelvin-cell", &[("a", 1.0)]);
        assert!(close(fact(&b, "Volume of a cell"), p.volume() * (2.0 * S2).powi(3), 1e-12));
        assert!(close(fact(&b, "Surface area of a cell"), p.area() * 8.0, 1e-12));
        closed(&b);
        let b = build("kelvin-cell", &[("show", 1.0)]);
        closed(&b);
        assert!(close(b.mesh.volume(), 8.0 * fact(&b, "Volume of a cell"), 1e-12));
    }

    #[test]
    fn weaire_phelan_cells() {
        let cells = a15_cells();
        let mut total = 0.0;
        let (mut d, mut t) = (0, 0);
        for (s, c) in &cells {
            total += c.volume();
            planar(c);
            outward(&{
                let mut q = c.clone();
                shift(&mut q, -*s);
                q
            });
            let fc = c.face_counts();
            match c.faces.len() {
                12 => {
                    d += 1;
                    assert_eq!((c.verts.len(), c.edges().len()), (20, 30));
                    assert_eq!(fc.get(&5), Some(&12));
                }
                14 => {
                    t += 1;
                    assert_eq!((c.verts.len(), c.edges().len()), (24, 36));
                    assert_eq!((fc.get(&5), fc.get(&6)), (Some(&12), Some(&2)));
                }
                n => panic!("cell with {n} faces"),
            }
        }
        assert_eq!((d, t), (2, 6));
        assert!(close(total, 1.0, 1e-12), "{total}");
        let [[vd, ad], [vt, at]] = wp_measures();
        for (_, c) in &cells {
            let (v, a) = if c.faces.len() == 12 { (vd, ad) } else { (vt, at) };
            assert!(close(c.volume(), v.c, 1e-12), "volume {}", c.volume());
            assert!(close(c.area(), a.c, 1e-12), "area {}", c.area());
        }
        // The cells come in two volumes only because the faces are flat.
        assert!(vd.c < 1.0 / 8.0 && vt.c > 1.0 / 8.0);
        let b = build("weaire-phelan-structure", &[("l", 1.0)]);
        closed(&b);
        assert!(close(b.mesh.volume(), 1.0, 1e-12));
        let wp = fact(&b, "Mean cell area at unit mean volume, flat Weaire–Phelan");
        let kel = fact(&b, "Same for the flat Kelvin cell");
        assert!(close(wp, (117.0 + 150.0 * S5 + 92.0 * S6) / 128.0, 1e-12));
        // Flat Weaire–Phelan beats flat Kelvin, and even the published curved Kelvin value.
        assert!(wp < kel && wp < 5.306);
        // Kelvin's flat cell from its own Voronoi construction.
        let k = kelvin_poly();
        assert!(close(k.area() / k.volume().powf(2.0 / 3.0), kel, 1e-12));
        for show in [1.0, 2.0] {
            let b = build("weaire-phelan-structure", &[("show", show)]);
            closed(&b);
        }
    }

    #[test]
    fn every_solid_here_is_closed_and_outward() {
        for s in specs() {
            let b = (s.build)(&P::defaults(&s));
            if b.solid {
                let mut m = b.mesh.clone();
                m.weld(1e-9);
                assert_eq!(m.boundary_edges(), 0, "{}: open", s.id);
                assert!(m.volume() > 0.0, "{}: inward", s.id);
            }
            if let Some(v) = b.facts.iter().find(|f| f.label == "Volume").and_then(|f| f.value) {
                if s.id != "frustum" || !P::defaults(&s).b("round") {
                    assert!(close(b.mesh.volume(), v, 1e-11), "{}: mesh {} vs fact {v}", s.id, b.mesh.volume());
                }
            }
        }
    }

    #[test]
    fn every_name_on_the_list_is_here() {
        let names: Vec<String> = specs().iter().flat_map(|s| std::iter::once(s.name).chain(s.aka.iter().copied())).map(|n| n.to_lowercase()).collect();
        let list = [
            "cube", "hexahedron", "cuboid", "rectangular prism", "box", "pyramid", "triangular prism", "prism", "pentagonal prism", "hexagonal prism",
            "antiprism", "parallelepiped", "rhombohedron", "frustum", "wedge", "bipyramid", "trapezohedron", "cupola", "rotunda", "prismatoid",
            "tetrahedron", "octahedron", "dodecahedron", "icosahedron", "truncated tetrahedron", "cuboctahedron", "truncated cube", "truncated octahedron",
            "rhombicuboctahedron", "truncated cuboctahedron", "snub cube", "icosidodecahedron", "truncated dodecahedron", "truncated icosahedron", "soccer ball",
            "rhombicosidodecahedron", "truncated icosidodecahedron", "snub dodecahedron", "triakis tetrahedron", "rhombic dodecahedron", "triakis octahedron",
            "tetrakis hexahedron", "deltoidal icositetrahedron", "disdyakis dodecahedron", "pentagonal icositetrahedron", "rhombic triacontahedron",
            "triakis icosahedron", "pentakis dodecahedron", "deltoidal hexecontahedron", "disdyakis triacontahedron", "pentagonal hexecontahedron",
            "small stellated dodecahedron", "great stellated dodecahedron", "great dodecahedron", "great icosahedron", "scutoid", "Kelvin cell", "Weaire–Phelan structure",
        ];
        for n in list {
            assert!(names.contains(&n.to_lowercase()), "missing {n}");
        }
        let fam = |f: &str| specs().iter().filter(|s| s.family == f || s.also.contains(&f)).count();
        assert_eq!((fam(PLATONIC), fam(ARCH), fam(CATALAN), fam(KEPLER)), (5, 13, 13, 4));
    }

    #[test]
    fn closed_forms_read_unambiguously() {
        assert_eq!(times("6 + 8√3", "a²"), "(6 + 8√3) · a²");
        assert_eq!(times("−√5/5", "a"), "−√5/5 · a");
        assert_eq!(times("30(1 + √3 + √(5 + 2√5))", "a²"), "30(1 + √3 + √(5 + 2√5)) · a²");
        assert_eq!(times("(3 + 2√2)/2", "a³"), "(3 + 2√2)/2 · a³");
        assert_eq!(times("1", "a"), "a");
    }
}
