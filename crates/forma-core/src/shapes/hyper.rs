//! Shapes in four and more dimensions: the six regular 4-polytopes, the
//! penteract, the simplex and cross-polytope in dimensions 2 to 6, the glome
//! with its Hopf fibration, the round products (spherinder, cubinder,
//! duocylinder), the Clifford torus, the Klein bottle embedded in four
//! dimensions, and Hanson's cross-section of the quintic Calabi–Yau.
//!
//! The regular 4-polytopes start from exact coordinates (the golden ratio for
//! the 120-cell and the 600-cell) and their faces are found from the vertices
//! alone: edges are the nearest pairs, 2-faces are walked out one plane at a
//! time, and cells are the supporting hyperplanes through each 2-face. Counts,
//! the Euler characteristic and the order of the symmetry group (the number of
//! flags) are read off that face lattice.
//!
//! Every shape goes to the bench as vertices in its own space with edges and
//! triangles. The bench turns and projects it, so nothing here is projected.

use super::kit::integrate;
use super::{Built, Fact, Hyper, Kind, Param, Spec, P};
use glam::{DVec3, DVec4};
use std::collections::{HashMap, HashSet};
use std::f64::consts::{FRAC_1_SQRT_2, FRAC_PI_2, PI, TAU};
use std::sync::OnceLock;

const FAMILY: &str = "Higher dimensions";
/// The golden ratio (1 + √5)/2.
const PHI: f64 = 1.618_033_988_749_895;

// ===================================================================== specs

pub fn specs() -> Vec<Spec> {
    let mut out = Vec::new();
    let builds: [fn(&P) -> Built; 6] = [tesseract, five_cell, sixteen_cell, twenty_four_cell, hundred_twenty_cell, six_hundred_cell];
    for (r, build) in regs().into_iter().zip(builds) {
        out.push(Spec {
            id: r.id,
            name: r.name,
            family: FAMILY,
            also: &[],
            aka: r.aka,
            about: r.about,
            kind: Kind::Hyper,
            params: vec![Param::num("a", "Edge length", r.a / 4.0, r.a * 2.5, 0.01, r.a), Param::toggle("faces", "Show the 2-faces", r.sheets)],
            build,
        });
    }
    out.push(Spec {
        id: "penteract",
        name: "Penteract",
        family: FAMILY,
        also: &[],
        aka: &["5-cube", "5-hypercube"],
        about: "The five-dimensional cube: 32 vertices, 80 edges, 80 squares, 40 cubes and 10 tesseracts, with five edges meeting at right angles at every vertex.",
        kind: Kind::Hyper,
        params: vec![Param::num("a", "Edge length", 0.35, 3.5, 0.01, 1.4), Param::toggle("faces", "Show the 2-faces", true)],
        build: penteract,
    });
    out.push(Spec {
        id: "simplex",
        name: "Simplex",
        family: FAMILY,
        also: &[],
        aka: &["n-simplex", "regular simplex"],
        about: "The simplest polytope in each dimension: n + 1 points, every pair joined by an edge. The 2-simplex is a triangle, the 3-simplex a tetrahedron and the 4-simplex the 5-cell.",
        kind: Kind::Hyper,
        params: vec![Param::int("n", "Dimension", 2, 6, 5), Param::num("a", "Edge length", 0.6, 6.0, 0.01, 2.4), Param::toggle("faces", "Show the 2-faces", true)],
        build: simplex,
    });
    out.push(Spec {
        id: "cross-polytope",
        name: "Cross-polytope",
        family: FAMILY,
        also: &[],
        aka: &["orthoplex", "n-orthoplex", "hyperoctahedron", "cocube"],
        about: "The polytope whose 2n vertices lie one unit out along each axis, both ways, every pair joined except opposite ones. It is the dual of the n-cube: a square, an octahedron, the 16-cell and so on.",
        kind: Kind::Hyper,
        params: vec![Param::int("n", "Dimension", 2, 6, 5), Param::num("a", "Edge length", 0.55, 5.5, 0.01, 2.2), Param::toggle("faces", "Show the 2-faces", true)],
        build: cross_polytope,
    });
    out.push(Spec {
        id: "hypersphere",
        name: "Hypersphere",
        family: FAMILY,
        also: &[],
        aka: &["glome", "3-sphere", "Hopf fibration"],
        about: "The 3-sphere: every point at distance r from a centre in four dimensions. It is drawn through its Hopf fibration, which fills it with great circles, any two of them linked once.",
        kind: Kind::Hyper,
        params: vec![
            Param::num("r", "Radius", 0.3, 2.5, 0.01, 1.6),
            Param::int("tori", "Nested tori", 1, 9, 5),
            Param::int("fibres", "Fibres on each torus", 1, 48, 12),
            Param::toggle("sheets", "Show the tori", false),
        ],
        build: hypersphere,
    });
    out.push(Spec {
        id: "spherinder",
        name: "Spherinder",
        family: FAMILY,
        also: &[],
        aka: &["spherical cylinder", "spherical prism"],
        about: "The prism over a ball: a ball of radius r moved a distance h along a fourth direction. Its boundary is two balls joined by a spherical cylinder.",
        kind: Kind::Hyper,
        params: vec![Param::num("r", "Radius", 0.3, 2.0, 0.01, 1.2), Param::num("h", "Height", 0.2, 4.0, 0.01, 2.0)],
        build: spherinder,
    });
    out.push(Spec {
        id: "cubinder",
        name: "Cubinder",
        family: FAMILY,
        also: &[],
        aka: &["cylindrical prism"],
        about: "The product of a square and a disk, or a solid cylinder moved along a fourth direction. Its boundary is one solid torus (square × circle) and four solid cylinders (edge × disk).",
        kind: Kind::Hyper,
        params: vec![Param::num("s", "Side of the square", 0.2, 3.0, 0.01, 1.8), Param::num("r", "Radius of the disk", 0.2, 2.0, 0.01, 1.0)],
        build: cubinder,
    });
    out.push(Spec {
        id: "duocylinder",
        name: "Duocylinder",
        family: FAMILY,
        also: &[],
        aka: &[],
        about: "The product of two disks. Its boundary is two solid tori glued along a flat torus, which is the only ridge of the shape.",
        kind: Kind::Hyper,
        params: vec![
            Param::num("r1", "Radius r₁", 0.2, 2.0, 0.01, 1.2),
            Param::num("r2", "Radius r₂", 0.2, 2.0, 0.01, 1.2),
            Param::choice("show", "Show", &["Both halves", "Half S¹(r₁) × D²(r₂)", "Half D²(r₁) × S¹(r₂)", "Ridge torus only"], 0),
        ],
        build: duocylinder,
    });
    out.push(Spec {
        id: "clifford-torus",
        name: "Clifford torus",
        family: FAMILY,
        also: &[],
        aka: &["flat torus in the 3-sphere"],
        about: "The torus of points R(cos u, sin u, cos v, sin v)/√2 on the 3-sphere of radius R. It is flat, and it splits the 3-sphere into two equal solid tori.",
        kind: Kind::Hyper,
        params: vec![Param::num("R", "Radius of the 3-sphere", 0.3, 2.5, 0.01, 1.6), Param::toggle("hopf", "Show Hopf circles", true)],
        build: clifford_torus,
    });
    out.push(Spec {
        id: "calabi-yau-manifold",
        name: "Calabi–Yau manifold",
        family: FAMILY,
        also: &[],
        aka: &["Calabi-Yau manifold", "Calabi–Yau space", "quintic threefold"],
        about: "The quintic Calabi–Yau threefold has six real dimensions. Shown is its exact two-dimensional slice z₁ⁿ + z₂ⁿ = c in C², the cross-section in Hanson's pictures, with the whole infinite surface fitted inside a ball.",
        kind: Kind::Hyper,
        params: vec![
            Param::int("n", "Degree n", 2, 8, 5),
            Param::num("slice", "Slice: phase of c (degrees)", 0.0, 360.0, 1.0, 0.0),
            Param::num("modulus", "Slice: |c|", 0.05, 4.0, 0.01, 1.0).log(),
        ],
        build: calabi_yau,
    });
    out.push(Spec {
        id: "klein-bottle-in-four-dimensions",
        name: "Klein bottle in four dimensions",
        family: "Topological shapes",
        also: &["Higher dimensions"],
        aka: &["Klein bottle in 4D", "embedded Klein bottle"],
        about: "A Klein bottle closes up without passing through itself only in four dimensions. Here a tube's circular cross-section turns half a revolution into the fourth coordinate on its way round.",
        kind: Kind::Hyper,
        params: vec![Param::num("R", "Radius of the centre circle", 1.0, 2.0, 0.01, 1.2), Param::num("r", "Radius of the tube", 0.2, 0.9, 0.01, 0.5)],
        build: klein_bottle_4d,
    });
    out
}

// ============================================================ shared pieces

/// Vertices, edges and triangles in `dim` dimensions, for the bench.
struct HB {
    dim: usize,
    coords: Vec<f64>,
    edges: Vec<[u32; 2]>,
    tris: Vec<[u32; 3]>,
}

impl HB {
    fn new(dim: usize) -> HB {
        HB { dim, coords: Vec::new(), edges: Vec::new(), tris: Vec::new() }
    }
    fn count(&self) -> usize {
        self.coords.len() / self.dim
    }
    /// A vertex; missing coordinates are zero.
    fn v(&mut self, p: &[f64]) -> u32 {
        let id = self.count() as u32;
        self.coords.extend((0..self.dim).map(|k| p.get(k).copied().unwrap_or(0.0)));
        id
    }
    fn v4(&mut self, p: DVec4) -> u32 {
        self.v(&p.to_array())
    }
    /// A vertex read back (four-dimensional builders only).
    fn at(&self, i: u32) -> DVec4 {
        let k = i as usize * self.dim;
        DVec4::new(self.coords[k], self.coords[k + 1], self.coords[k + 2], self.coords[k + 3])
    }
    fn edge(&mut self, a: u32, b: u32) {
        self.edges.push([a, b]);
    }
    fn tri(&mut self, a: u32, b: u32, c: u32) {
        self.tris.push([a, b, c]);
    }
    /// A closed loop of edges.
    fn ring(&mut self, ids: &[u32]) {
        for k in 0..ids.len() {
            self.edge(ids[k], ids[(k + 1) % ids.len()]);
        }
    }
    /// An open path of edges.
    fn path(&mut self, ids: &[u32]) {
        for w in ids.windows(2) {
            self.edge(w[0], w[1]);
        }
    }
    /// A closed loop of edges through new vertices.
    fn loop4(&mut self, pts: impl Iterator<Item = DVec4>) -> Vec<u32> {
        let ids: Vec<u32> = pts.map(|p| self.v4(p)).collect();
        self.ring(&ids);
        ids
    }
    fn finish(self) -> Hyper {
        Hyper { dim: self.dim, coords: self.coords, edges: self.edges, tris: self.tris }
    }
}

/// A sheet `f(u, v)` over `u, v ∈ [0, 1]` in `nu` by `nv` quads. A wrapped
/// direction shares its seam vertices. Returns the ids by row `j` (along v)
/// and column `i` (along u), with the seam repeated at the end.
fn grid4(hb: &mut HB, nu: usize, nv: usize, wrap_u: bool, wrap_v: bool, f: impl Fn(f64, f64) -> DVec4) -> Vec<Vec<u32>> {
    let cu = if wrap_u { nu } else { nu + 1 };
    let cv = if wrap_v { nv } else { nv + 1 };
    let mut made: Vec<Vec<u32>> = Vec::with_capacity(cv);
    for j in 0..cv {
        let mut row = Vec::with_capacity(cu);
        for i in 0..cu {
            row.push(hb.v4(f(i as f64 / nu as f64, j as f64 / nv as f64)));
        }
        made.push(row);
    }
    let ids: Vec<Vec<u32>> = (0..=nv).map(|j| (0..=nu).map(|i| made[j % cv][i % cu]).collect()).collect();
    for j in 0..nv {
        for i in 0..nu {
            hb.tri(ids[j][i], ids[j][i + 1], ids[j + 1][i + 1]);
            hb.tri(ids[j][i], ids[j + 1][i + 1], ids[j + 1][i]);
        }
    }
    ids
}

/// A flat disk from `centre` out to an existing rim of vertices, in `rings` steps.
fn disk4(hb: &mut HB, centre: DVec4, rim: &[u32], rings: usize) {
    let rim_pts: Vec<DVec4> = rim.iter().map(|&i| hb.at(i)).collect();
    let c = hb.v4(centre);
    let m = rim.len();
    let mut prev = vec![c; m];
    for k in 1..=rings {
        let row: Vec<u32> = if k == rings {
            rim.to_vec()
        } else {
            let t = k as f64 / rings as f64;
            rim_pts.iter().map(|&p| hb.v4(centre + (p - centre) * t)).collect()
        };
        for i in 0..m {
            let j = (i + 1) % m;
            if k == 1 {
                hb.tri(c, row[i], row[j]);
            } else {
                hb.tri(prev[i], row[i], row[j]);
                hb.tri(prev[i], row[j], prev[j]);
            }
        }
        prev = row;
    }
}

/// The 2-sphere of radius `r` in the hyperplane at height `w`, with a vertex
/// at each pole. Returns the south pole, the `lat − 1` rings of latitude from
/// south to north, and the north pole.
fn sphere4(hb: &mut HB, r: f64, w: f64, lat: usize, lon: usize) -> (u32, Vec<Vec<u32>>, u32) {
    let south = hb.v4(DVec4::new(0.0, 0.0, -r, w));
    let mut rings = Vec::new();
    for k in 1..lat {
        let t = -FRAC_PI_2 + PI * k as f64 / lat as f64;
        let mut ring = Vec::with_capacity(lon);
        for i in 0..lon {
            let a = TAU * i as f64 / lon as f64;
            ring.push(hb.v4(DVec4::new(r * t.cos() * a.cos(), r * t.cos() * a.sin(), r * t.sin(), w)));
        }
        rings.push(ring);
    }
    let north = hb.v4(DVec4::new(0.0, 0.0, r, w));
    let last = rings.len() - 1;
    for i in 0..lon {
        let j = (i + 1) % lon;
        hb.tri(south, rings[0][j], rings[0][i]);
        hb.tri(north, rings[last][i], rings[last][j]);
        for k in 0..last {
            hb.tri(rings[k][i], rings[k][j], rings[k + 1][j]);
            hb.tri(rings[k][i], rings[k + 1][j], rings[k + 1][i]);
        }
    }
    (south, rings, north)
}

/// Merges points of four coordinates that lie within a tiny distance of each
/// other, so separately computed copies of one point become one vertex.
struct Welder {
    cell: f64,
    tol: f64,
    map: HashMap<[i64; 4], Vec<u32>>,
    pts: Vec<DVec4>,
}

impl Welder {
    fn new(scale: f64) -> Welder {
        Welder { cell: 1e-6 * scale, tol: 1e-9 * scale, map: HashMap::new(), pts: Vec::new() }
    }
    fn id(&mut self, p: DVec4) -> u32 {
        let a = p.to_array();
        // The cell of p, plus a neighbouring cell wherever p sits within the tolerance of a cell wall.
        let mut keys: Vec<[i64; 4]> = vec![[0; 4]];
        for k in 0..4 {
            let f = a[k] / self.cell;
            let base = f.floor();
            let frac = f - base;
            let b = base as i64;
            let mut opts = vec![b];
            if frac * self.cell < self.tol {
                opts.push(b - 1);
            }
            if (1.0 - frac) * self.cell < self.tol {
                opts.push(b + 1);
            }
            keys = keys.iter().flat_map(|key| opts.iter().map(move |&o| {
                let mut q = *key;
                q[k] = o;
                q
            })).collect();
        }
        for key in &keys {
            if let Some(list) = self.map.get(key) {
                for &i in list {
                    if self.pts[i as usize].distance(p) <= self.tol {
                        return i;
                    }
                }
            }
        }
        let id = self.pts.len() as u32;
        self.pts.push(p);
        self.map.entry(keys[0]).or_default().push(id);
        id
    }
}

/// Counts for a triangle mesh: vertices, edges and triangles, edges on one
/// triangle (boundary), edges on more than two (not a surface there), and
/// the number of boundary loops.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Topo {
    v: usize,
    e: usize,
    f: usize,
    boundary: usize,
    singular: usize,
    loops: usize,
}

impl Topo {
    fn euler(&self) -> i64 {
        self.v as i64 - self.e as i64 + self.f as i64
    }
}

fn topo(tris: &[[u32; 3]]) -> Topo {
    let mut count: HashMap<(u32, u32), u32> = HashMap::new();
    let mut verts = HashSet::new();
    for t in tris {
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            *count.entry((a.min(b), a.max(b))).or_insert(0) += 1;
            verts.insert(t[k]);
        }
    }
    let bnd: Vec<(u32, u32)> = count.iter().filter(|(_, &c)| c == 1).map(|(&e, _)| e).collect();
    // Boundary loops: connected pieces of the boundary edges.
    let mut parent: HashMap<u32, u32> = HashMap::new();
    fn root(parent: &mut HashMap<u32, u32>, x: u32) -> u32 {
        let mut r = x;
        while let Some(&p) = parent.get(&r) {
            if p == r {
                break;
            }
            r = p;
        }
        parent.insert(x, r);
        r
    }
    for &(a, b) in &bnd {
        parent.entry(a).or_insert(a);
        parent.entry(b).or_insert(b);
        let (ra, rb) = (root(&mut parent, a), root(&mut parent, b));
        if ra != rb {
            parent.insert(ra, rb);
        }
    }
    let keys: Vec<u32> = parent.keys().copied().collect();
    let loops = keys.iter().map(|&k| root(&mut parent, k)).collect::<HashSet<_>>().len();
    Topo { v: verts.len(), e: count.len(), f: tris.len(), boundary: bnd.len(), singular: count.values().filter(|&&c| c > 2).count(), loops }
}

/// Whether the triangles can be given sides consistently: every edge shared
/// by two triangles must run in opposite directions in them.
fn orientable(tris: &[[u32; 3]]) -> bool {
    let mut by_edge: HashMap<(u32, u32), Vec<usize>> = HashMap::new();
    for (i, t) in tris.iter().enumerate() {
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            by_edge.entry((a.min(b), a.max(b))).or_default().push(i);
        }
    }
    let runs = |t: &[u32; 3], a: u32, b: u32| (0..3).any(|k| t[k] == a && t[(k + 1) % 3] == b);
    // flip[i]: whether triangle i must be turned over to agree with the first one.
    let mut flip: Vec<Option<bool>> = vec![None; tris.len()];
    for s in 0..tris.len() {
        if flip[s].is_some() {
            continue;
        }
        flip[s] = Some(false);
        let mut stack = vec![s];
        while let Some(i) = stack.pop() {
            let fi = flip[i].unwrap_or(false);
            for k in 0..3 {
                let (a, b) = (tris[i][k], tris[i][(k + 1) % 3]);
                for &j in &by_edge[&(a.min(b), a.max(b))] {
                    if j == i {
                        continue;
                    }
                    let want = fi ^ runs(&tris[j], a, b);
                    match flip[j] {
                        None => {
                            flip[j] = Some(want);
                            stack.push(j);
                        }
                        Some(x) if x != want => return false,
                        _ => {}
                    }
                }
            }
        }
    }
    true
}

fn tri_area4(a: DVec4, b: DVec4, c: DVec4) -> f64 {
    let (u, w) = (b - a, c - a);
    (u.length_squared() * w.length_squared() - u.dot(w).powi(2)).max(0.0).sqrt() / 2.0
}

fn factorial(n: usize) -> f64 {
    (1..=n).map(|k| k as f64).product()
}

// ====================================================== regular 4-polytopes

/// Generalised cross product: the vector at right angles to `a`, `b` and
/// `c`, as long as the 3-volume of the box they span.
fn cross4(a: DVec4, b: DVec4, c: DVec4) -> DVec4 {
    let d = |p: [f64; 3], q: [f64; 3], r: [f64; 3]| DVec3::from(p).dot(DVec3::from(q).cross(DVec3::from(r)));
    DVec4::new(
        d([a.y, a.z, a.w], [b.y, b.z, b.w], [c.y, c.z, c.w]),
        -d([a.x, a.z, a.w], [b.x, b.z, b.w], [c.x, c.z, c.w]),
        d([a.x, a.y, a.w], [b.x, b.y, b.w], [c.x, c.y, c.w]),
        -d([a.x, a.y, a.z], [b.x, b.y, b.z], [c.x, c.y, c.z]),
    )
}

/// The face lattice of a convex 4-polytope, found from its vertices alone.
struct Lattice4 {
    v: Vec<DVec4>,
    /// Common length of the edges.
    edge: f64,
    edges: Vec<[usize; 2]>,
    /// Edges at each vertex.
    degree: usize,
    /// 2-faces, each as its vertices in order round the polygon.
    faces: Vec<Vec<usize>>,
    /// Cells, each as its vertices in increasing order.
    cells: Vec<Vec<usize>>,
    /// Outward unit normal of each cell.
    #[cfg_attr(not(test), allow(dead_code))]
    normals: Vec<DVec4>,
    /// The cells holding each 2-face (read by the tests).
    #[cfg_attr(not(test), allow(dead_code))]
    face_cells: Vec<Vec<usize>>,
    /// The 2-faces of each cell.
    cell_faces: Vec<Vec<usize>>,
}

fn lattice4(v: Vec<DVec4>) -> Lattice4 {
    let n = v.len();
    let o = v.iter().copied().sum::<DVec4>() / n as f64;
    let size = v.iter().map(|p| (*p - o).length()).fold(0.0, f64::max);
    let eps = 1e-9 * size;
    // Edges: the pairs at the smallest distance.
    let mut d2 = f64::INFINITY;
    for i in 0..n {
        for j in i + 1..n {
            d2 = d2.min(v[i].distance_squared(v[j]));
        }
    }
    let mut edges = Vec::new();
    let mut nb = vec![Vec::new(); n];
    for i in 0..n {
        for j in i + 1..n {
            if (v[i].distance_squared(v[j]) - d2).abs() <= 1e-9 * d2 {
                edges.push([i, j]);
                nb[i].push(j);
                nb[j].push(i);
            }
        }
    }
    // 2-faces. At each vertex, two edges span a 2-face when their far ends are
    // nearest neighbours among all the far ends (an edge of the vertex
    // figure). Walk round the polygon in that plane until it closes.
    let mut faces: Vec<Vec<usize>> = Vec::new();
    let mut seen: HashSet<Vec<usize>> = HashSet::new();
    for c in 0..n {
        let around = &nb[c];
        let mut m2 = f64::INFINITY;
        for (x, &a) in around.iter().enumerate() {
            for &b in &around[x + 1..] {
                m2 = m2.min(v[a].distance_squared(v[b]));
            }
        }
        for (x, &a) in around.iter().enumerate() {
            for &b in &around[x + 1..] {
                if (v[a].distance_squared(v[b]) - m2).abs() > 1e-9 * m2 {
                    continue;
                }
                let e1 = (v[a] - v[c]).normalize();
                let t = v[b] - v[c];
                let e2 = (t - e1 * t.dot(e1)).normalize();
                let off = |x: usize| {
                    let t = v[x] - v[c];
                    (t - e1 * t.dot(e1) - e2 * t.dot(e2)).length()
                };
                let mut poly = vec![a, c, b];
                let (mut prev, mut cur) = (c, b);
                let mut closed = false;
                for _ in 0..16 {
                    match nb[cur].iter().copied().find(|&x| x != prev && off(x) < eps) {
                        Some(x) if x == a => {
                            closed = true;
                            break;
                        }
                        Some(x) => {
                            poly.push(x);
                            prev = cur;
                            cur = x;
                        }
                        None => break,
                    }
                }
                if !closed {
                    continue;
                }
                let mut key = poly.clone();
                key.sort_unstable();
                if seen.insert(key) {
                    faces.push(poly);
                }
            }
        }
    }
    // Cells: through each 2-face and one more vertex joined to it, a
    // hyperplane; it bounds a cell when every vertex lies on one side.
    let mut cells: Vec<Vec<usize>> = Vec::new();
    let mut normals = Vec::new();
    let mut cell_id: HashMap<Vec<usize>, usize> = HashMap::new();
    let mut face_cells: Vec<Vec<usize>> = vec![Vec::new(); faces.len()];
    for (fi, f) in faces.iter().enumerate() {
        let (p0, p1, p2) = (v[f[0]], v[f[1]], v[f[2]]);
        for &u in f {
            for &w in &nb[u] {
                if f.contains(&w) || face_cells[fi].iter().any(|&c| cells[c].binary_search(&w).is_ok()) {
                    continue;
                }
                let nrm = cross4(p1 - p0, p2 - p0, v[w] - p0);
                if nrm.length() <= 1e-12 * size.powi(3) {
                    continue;
                }
                let nrm = nrm.normalize();
                let s: Vec<f64> = v.iter().map(|x| nrm.dot(*x - p0)).collect();
                if !(s.iter().all(|&t| t <= eps) || s.iter().all(|&t| t >= -eps)) {
                    continue;
                }
                let cell: Vec<usize> = (0..n).filter(|&i| s[i].abs() <= eps).collect();
                let id = match cell_id.get(&cell) {
                    Some(&id) => id,
                    None => {
                        cell_id.insert(cell.clone(), cells.len());
                        cells.push(cell);
                        normals.push(if nrm.dot(p0 - o) < 0.0 { -nrm } else { nrm });
                        cells.len() - 1
                    }
                };
                if !face_cells[fi].contains(&id) {
                    face_cells[fi].push(id);
                }
            }
        }
    }
    let mut cell_faces = vec![Vec::new(); cells.len()];
    for (f, cs) in face_cells.iter().enumerate() {
        for &c in cs {
            cell_faces[c].push(f);
        }
    }
    let degree = nb.first().map_or(0, |x| x.len());
    Lattice4 { v, edge: d2.sqrt(), edges, degree, faces, cells, normals, face_cells, cell_faces }
}

impl Lattice4 {
    /// Chains vertex ⊂ edge ⊂ 2-face ⊂ cell.
    fn flags(&self) -> u64 {
        self.cell_faces.iter().map(|fs| fs.iter().map(|&f| 2 * self.faces[f].len() as u64).sum::<u64>()).sum()
    }

    /// Hypervolume, boundary 3-volume and total 2-face area, by cutting the
    /// polytope into simplices: one for every cell, 2-face of that cell and
    /// edge of that face, with corners at the centre, the cell's centroid, the
    /// face's centroid and the edge's two ends.
    #[cfg_attr(not(test), allow(dead_code))]
    fn measures(&self) -> (f64, f64, f64) {
        let o = self.v.iter().copied().sum::<DVec4>() / self.v.len() as f64;
        let mean = |ids: &[usize]| ids.iter().map(|&i| self.v[i]).sum::<DVec4>() / ids.len() as f64;
        let fc: Vec<DVec4> = self.faces.iter().map(|f| mean(f)).collect();
        let mut area = 0.0;
        for (f, poly) in self.faces.iter().enumerate() {
            for k in 0..poly.len() {
                area += tri_area4(fc[f], self.v[poly[k]], self.v[poly[(k + 1) % poly.len()]]);
            }
        }
        let (mut vol, mut bnd) = (0.0, 0.0);
        for (c, fs) in self.cell_faces.iter().enumerate() {
            let cc = mean(&self.cells[c]);
            for &f in fs {
                let poly = &self.faces[f];
                for k in 0..poly.len() {
                    let (p, q) = (self.v[poly[k]], self.v[poly[(k + 1) % poly.len()]]);
                    vol += cross4(cc - o, fc[f] - o, p - o).dot(q - o).abs() / 24.0;
                    bnd += cross4(fc[f] - cc, p - cc, q - cc).length() / 6.0;
                }
            }
        }
        (vol, bnd, area)
    }
}

/// Every sign change of the nonzero entries.
fn signs(base: [f64; 4]) -> Vec<[f64; 4]> {
    let mut out = vec![base];
    for k in 0..4 {
        if base[k] != 0.0 {
            let more: Vec<[f64; 4]> = out.iter().map(|p| {
                let mut q = *p;
                q[k] = -q[k];
                q
            }).collect();
            out.extend(more);
        }
    }
    out
}

/// The 24 orderings of four places, or the 12 even ones.
fn perms4(even: bool) -> Vec<[usize; 4]> {
    let mut out = Vec::new();
    for code in 0..256usize {
        let p = [code & 3, code >> 2 & 3, code >> 4 & 3, code >> 6 & 3];
        if (0..4).any(|i| (i + 1..4).any(|j| p[i] == p[j])) {
            continue;
        }
        let inversions = (0..4).map(|i| (i + 1..4).filter(|&j| p[i] > p[j]).count()).sum::<usize>();
        if !even || inversions % 2 == 0 {
            out.push(p);
        }
    }
    out
}

/// Every arrangement (or every even arrangement) of `base` with every choice
/// of signs, each point once.
fn orbit(base: [f64; 4], even: bool, out: &mut Vec<DVec4>) {
    let mut have: HashSet<[i64; 4]> = out.iter().map(|p| p.to_array().map(|x| (x * 1e9).round() as i64)).collect();
    for p in perms4(even) {
        for s in signs(base) {
            let q = [s[p[0]], s[p[1]], s[p[2]], s[p[3]]];
            if have.insert(q.map(|x| (x * 1e9).round() as i64)) {
                out.push(DVec4::from(q));
            }
        }
    }
}

/// The n + 1 vertices of a regular n-simplex with edge √2, centred: the
/// corners of the standard simplex in n + 1 dimensions, written in an
/// orthonormal basis of the hyperplane they span (Helmert's basis).
fn simplex_coords(n: usize) -> Vec<Vec<f64>> {
    (0..=n)
        .map(|i| {
            (1..=n)
                .map(|k| {
                    let s = ((k * (k + 1)) as f64).sqrt();
                    if i < k {
                        1.0 / s
                    } else if i == k {
                        -(k as f64) / s
                    } else {
                        0.0
                    }
                })
                .collect()
        })
        .collect()
}

/// Exact vertices of the six regular 4-polytopes, at whatever size the
/// classic coordinates give.
fn reg_vertices(k: usize) -> Vec<DVec4> {
    let mut v = Vec::new();
    let (p, q) = (PHI, 1.0 / PHI);
    match k {
        0 => orbit([1.0; 4], false, &mut v),
        1 => v = simplex_coords(4).into_iter().map(|c| DVec4::new(c[0], c[1], c[2], c[3])).collect(),
        2 => orbit([1.0, 0.0, 0.0, 0.0], false, &mut v),
        3 => orbit([1.0, 1.0, 0.0, 0.0], false, &mut v),
        4 => {
            // Circumradius √8, edge 2/φ² = 3 − √5.
            let s5 = 5f64.sqrt();
            orbit([0.0, 0.0, 2.0, 2.0], false, &mut v);
            orbit([1.0, 1.0, 1.0, s5], false, &mut v);
            orbit([q * q, p, p, p], false, &mut v);
            orbit([q, q, q, p * p], false, &mut v);
            orbit([0.0, q * q, 1.0, p * p], true, &mut v);
            orbit([0.0, q, p, s5], true, &mut v);
            orbit([q, 1.0, p, 2.0], true, &mut v);
        }
        _ => {
            // Circumradius 1, edge 1/φ.
            orbit([1.0, 0.0, 0.0, 0.0], false, &mut v);
            orbit([0.5; 4], false, &mut v);
            orbit([p / 2.0, 0.5, q / 2.0, 0.0], true, &mut v);
        }
    }
    v
}

/// The face lattice of regular 4-polytope `k`, worked out once.
fn reg_lattice(k: usize) -> &'static Lattice4 {
    static CACHE: [OnceLock<Lattice4>; 6] = [OnceLock::new(), OnceLock::new(), OnceLock::new(), OnceLock::new(), OnceLock::new(), OnceLock::new()];
    CACHE[k].get_or_init(|| lattice4(reg_vertices(k)))
}

/// A regular 4-polytope and its measures at edge length 1, each with its closed form.
struct Reg {
    id: &'static str,
    name: &'static str,
    aka: &'static [&'static str],
    about: &'static str,
    schlafli: &'static str,
    /// Default edge length: about 1.6 from centre to vertex.
    a: f64,
    sheets: bool,
    dual: &'static str,
    group: &'static str,
    order: &'static str,
    vol: (f64, &'static str),
    bnd: (f64, &'static str),
    area: (f64, &'static str),
    r_out: (f64, &'static str),
    r_in: (f64, &'static str),
    dihedral: (f64, &'static str),
}

fn regs() -> [Reg; 6] {
    let (s2, s3, s5, s10) = (2f64.sqrt(), 3f64.sqrt(), 5f64.sqrt(), 10f64.sqrt());
    [
        Reg {
            id: "tesseract",
            name: "Tesseract",
            aka: &["hypercube", "8-cell", "4-cube", "octachoron"],
            about: "The four-dimensional cube: 16 vertices, 32 edges, 24 squares and 8 cubic cells, with three cubes around every edge and four edges meeting at right angles at every vertex.",
            schlafli: "{4,3,3}",
            a: 1.6,
            sheets: true,
            dual: "16-cell",
            group: "B₄, the hyperoctahedral group",
            order: "2⁴ · 4! = 384",
            vol: (1.0, "a⁴"),
            bnd: (8.0, "8a³"),
            area: (24.0, "24a²"),
            r_out: (1.0, "a"),
            r_in: (0.5, "a/2"),
            dihedral: (FRAC_PI_2, "π/2"),
        },
        Reg {
            id: "5-cell",
            name: "5-cell",
            aka: &["4-simplex", "pentachoron", "pentatope", "hypertetrahedron"],
            about: "The simplest regular polytope in four dimensions: five vertices, every pair joined by an edge, bounded by five regular tetrahedra.",
            schlafli: "{3,3,3}",
            a: 2.5,
            sheets: true,
            dual: "itself (self-dual)",
            group: "A₄, every permutation of the five vertices",
            order: "5! = 120",
            vol: (s5 / 96.0, "(√5/96)·a⁴"),
            bnd: (5.0 * s2 / 12.0, "(5√2/12)·a³"),
            area: (2.5 * s3, "(5√3/2)·a²"),
            r_out: (s10 / 5.0, "(√10/5)·a"),
            r_in: (s10 / 20.0, "(√10/20)·a"),
            dihedral: (0.25f64.acos(), "arccos(1/4)"),
        },
        Reg {
            id: "16-cell",
            name: "16-cell",
            aka: &["4-orthoplex", "hexadecachoron", "4-cross-polytope"],
            about: "The four-dimensional cross-polytope: eight vertices one unit out along each axis, bounded by 16 regular tetrahedra, four around every edge. It is the dual of the tesseract.",
            schlafli: "{3,3,4}",
            a: 2.2,
            sheets: true,
            dual: "tesseract",
            group: "B₄, the hyperoctahedral group",
            order: "2⁴ · 4! = 384",
            vol: (1.0 / 6.0, "a⁴/6"),
            bnd: (4.0 * s2 / 3.0, "(4√2/3)·a³"),
            area: (8.0 * s3, "8√3·a²"),
            r_out: (s2 / 2.0, "(√2/2)·a"),
            r_in: (s2 / 4.0, "(√2/4)·a"),
            dihedral: (2.0 * PI / 3.0, "2π/3"),
        },
        Reg {
            id: "24-cell",
            name: "24-cell",
            aka: &["icositetrachoron", "octaplex", "polyoctahedron"],
            about: "A regular polytope with no counterpart in three dimensions: 24 vertices, bounded by 24 regular octahedra, three around every edge. It is its own dual.",
            schlafli: "{3,4,3}",
            a: 1.6,
            sheets: true,
            dual: "itself (self-dual)",
            group: "F₄",
            order: "1152",
            vol: (2.0, "2a⁴"),
            bnd: (8.0 * s2, "8√2·a³"),
            area: (24.0 * s3, "24√3·a²"),
            r_out: (1.0, "a"),
            r_in: (s2 / 2.0, "(√2/2)·a"),
            dihedral: (2.0 * PI / 3.0, "2π/3"),
        },
        Reg {
            id: "120-cell",
            name: "120-cell",
            aka: &["hecatonicosachoron", "dodecaplex", "hyperdodecahedron"],
            about: "The four-dimensional counterpart of the dodecahedron: 600 vertices, bounded by 120 regular dodecahedra, three around every edge. It is the dual of the 600-cell.",
            schlafli: "{5,3,3}",
            a: 0.43,
            sheets: false,
            dual: "600-cell",
            group: "H₄",
            order: "14400",
            vol: (3.75 * (105.0 + 47.0 * s5), "(15/4)(105 + 47√5)·a⁴"),
            bnd: (30.0 * (15.0 + 7.0 * s5), "30(15 + 7√5)·a³"),
            area: (180.0 * (25.0 + 10.0 * s5).sqrt(), "180√(25 + 10√5)·a²"),
            r_out: (PHI * PHI * s2, "φ²√2·a = ((3√2 + √10)/2)·a"),
            r_in: (PHI.powi(4) / 2.0, "(φ⁴/2)·a = ((7 + 3√5)/4)·a"),
            dihedral: (0.8 * PI, "4π/5"),
        },
        Reg {
            id: "600-cell",
            name: "600-cell",
            aka: &["hexacosichoron", "tetraplex", "hypericosahedron"],
            about: "The four-dimensional counterpart of the icosahedron: 120 vertices, bounded by 600 regular tetrahedra, five around every edge. It is the dual of the 120-cell.",
            schlafli: "{3,3,5}",
            a: 1.0,
            sheets: false,
            dual: "120-cell",
            group: "H₄",
            order: "14400",
            vol: (6.25 * (2.0 + s5), "(25/4)(2 + √5)·a⁴"),
            bnd: (50.0 * s2, "50√2·a³"),
            area: (300.0 * s3, "300√3·a²"),
            r_out: (PHI, "φ·a = ((1 + √5)/2)·a"),
            r_in: (PHI.powi(3) / (2.0 * s2), "(φ³/(2√2))·a = ((2√2 + √10)/4)·a"),
            dihedral: ((-(1.0 + 3.0 * s5) / 8.0).acos(), "arccos(−(1 + 3√5)/8)"),
        },
    ]
}

fn tesseract(p: &P) -> Built {
    reg_build(0, p)
}
fn five_cell(p: &P) -> Built {
    reg_build(1, p)
}
fn sixteen_cell(p: &P) -> Built {
    reg_build(2, p)
}
fn twenty_four_cell(p: &P) -> Built {
    reg_build(3, p)
}
fn hundred_twenty_cell(p: &P) -> Built {
    reg_build(4, p)
}
fn six_hundred_cell(p: &P) -> Built {
    reg_build(5, p)
}

fn polygons(sides: usize) -> &'static str {
    match sides {
        3 => "equilateral triangles",
        4 => "squares",
        5 => "regular pentagons",
        _ => "polygons",
    }
}

fn solids(verts: usize) -> &'static str {
    match verts {
        4 => "regular tetrahedra",
        6 => "regular octahedra",
        8 => "cubes",
        12 => "regular icosahedra",
        20 => "regular dodecahedra",
        _ => "polyhedra",
    }
}

fn vertex_figure(degree: usize) -> &'static str {
    match degree {
        4 => "regular tetrahedron",
        6 => "regular octahedron",
        8 => "cube",
        12 => "regular icosahedron",
        _ => "polyhedron",
    }
}

fn reg_build(k: usize, p: &P) -> Built {
    let all = regs();
    let r = &all[k];
    let l = reg_lattice(k);
    let a = p.f("a");
    let s = a / l.edge;
    let mut hb = HB::new(4);
    for q in &l.v {
        hb.v4(*q * s);
    }
    for e in &l.edges {
        hb.edge(e[0] as u32, e[1] as u32);
    }
    if p.b("faces") {
        for f in &l.faces {
            for t in 1..f.len() - 1 {
                hb.tri(f[0] as u32, f[t] as u32, f[t + 1] as u32);
            }
        }
    }
    let mut b = Built::new(Kind::Hyper);
    b.hyper = Some(hb.finish());
    let (nv, ne, nf, nc) = (l.v.len() as i64, l.edges.len() as i64, l.faces.len() as i64, l.cells.len() as i64);
    let around = l.cells.iter().filter(|c| c.binary_search(&l.edges[0][0]).is_ok() && c.binary_search(&l.edges[0][1]).is_ok()).count();
    let flags = l.flags();
    b.fact(Fact::text("Schläfli symbol", r.schlafli));
    b.fact(Fact::count("Vertices", nv));
    b.fact(Fact::count("Edges", ne));
    b.fact(Fact::count("2-faces", nf));
    b.fact(Fact::count("Cells", nc));
    b.fact(Fact::count("Euler characteristic V − E + F − C", nv - ne + nf - nc).exact("0"));
    b.fact(Fact::text("2-faces by kind", &format!("{nf} {}", polygons(l.faces[0].len()))));
    b.fact(Fact::text("Cells by kind", &format!("{nc} {}, {around} around every edge", solids(l.cells[0].len()))));
    b.fact(Fact::text("Vertex figure", vertex_figure(l.degree)));
    b.fact(Fact::len("Edge length", a));
    b.fact(Fact::num("Hypervolume (4-volume)", r.vol.0 * a.powi(4)).exact(r.vol.1));
    b.fact(Fact::vol("Boundary 3-volume", r.bnd.0 * a.powi(3)).exact(r.bnd.1));
    b.fact(Fact::area("Area of all 2-faces", r.area.0 * a * a).exact(r.area.1));
    b.fact(Fact::len("Circumradius", r.r_out.0 * a).exact(r.r_out.1));
    b.fact(Fact::len("Inradius", r.r_in.0 * a).exact(r.r_in.1));
    b.fact(Fact::deg("Dihedral angle between cells", r.dihedral.0).exact(r.dihedral.1));
    b.fact(Fact::text("Dual", r.dual));
    b.fact(Fact::text("Symmetry group", r.group));
    b.fact(Fact::count("Order of the symmetry group", flags as i64).exact(r.order));
    b.note("Edges are the nearest pairs of vertices. Each 2-face is traced from the vertices, and each cell is a hyperplane through a 2-face with every other vertex on one side. The counts and the Euler characteristic come from that face lattice.");
    b.note(&format!("The symmetries of a regular polytope move any flag (a vertex in an edge in a 2-face in a cell) to any other in exactly one way, so the order of the group is the number of flags: {flags}."));
    if k >= 4 {
        b.note("The coordinates are exact and use the golden ratio φ = (1 + √5)/2.");
    }
    b
}

// ======================================= n-cube, n-simplex, n-cross-polytope

/// A polytope with at most 64 vertices and its proper faces by dimension,
/// each face given as a bit mask of its vertices.
struct FacesN {
    dim: usize,
    verts: Vec<Vec<f64>>,
    by_dim: Vec<Vec<u64>>,
}

/// Every subset of the vertices is a face.
fn simplex_faces(n: usize) -> FacesN {
    let mut by_dim = vec![Vec::new(); n];
    for m in 1u64..(1 << (n + 1)) {
        let k = m.count_ones() as usize - 1;
        if k < n {
            by_dim[k].push(m);
        }
    }
    FacesN { dim: n, verts: simplex_coords(n), by_dim }
}

/// Vertex 2i is +eᵢ and 2i + 1 is −eᵢ; a face takes at most one from each axis.
fn cross_faces(n: usize) -> FacesN {
    let verts: Vec<Vec<f64>> = (0..2 * n)
        .map(|i| {
            let mut p = vec![0.0; n];
            p[i / 2] = if i % 2 == 0 { 1.0 } else { -1.0 };
            p
        })
        .collect();
    let mut by_dim = vec![Vec::new(); n];
    for code in 0..3usize.pow(n as u32) {
        let (mut c, mut mask, mut used) = (code, 0u64, 0usize);
        for i in 0..n {
            match c % 3 {
                1 => {
                    mask |= 1 << (2 * i);
                    used += 1;
                }
                2 => {
                    mask |= 1 << (2 * i + 1);
                    used += 1;
                }
                _ => {}
            }
            c /= 3;
        }
        if used >= 1 {
            by_dim[used - 1].push(mask);
        }
    }
    FacesN { dim: n, verts, by_dim }
}

/// Bit i of a vertex index is its i-th coordinate (+1 or −1); a face holds
/// some coordinates fixed and lets the rest run free.
fn cube_faces(n: usize) -> FacesN {
    let verts: Vec<Vec<f64>> = (0..1usize << n).map(|b| (0..n).map(|i| if b >> i & 1 == 1 { 1.0 } else { -1.0 }).collect()).collect();
    let mut by_dim = vec![Vec::new(); n];
    for code in 0..3usize.pow(n as u32) {
        let mut c = code;
        let fixed: Vec<usize> = (0..n).map(|_| {
            let d = c % 3;
            c /= 3;
            d
        }).collect();
        let k = fixed.iter().filter(|&&d| d == 2).count();
        if k == n {
            continue;
        }
        let mask = (0..1usize << n).filter(|&b| (0..n).all(|i| fixed[i] == 2 || (b >> i & 1) == fixed[i])).fold(0u64, |m, b| m | 1 << b);
        by_dim[k].push(mask);
    }
    FacesN { dim: n, verts, by_dim }
}

impl FacesN {
    fn fvec(&self) -> Vec<usize> {
        self.by_dim.iter().map(|f| f.len()).collect()
    }
    /// f₀ − f₁ + f₂ − … over the proper faces.
    fn euler(&self) -> i64 {
        self.by_dim.iter().enumerate().map(|(k, f)| if k % 2 == 0 { f.len() as i64 } else { -(f.len() as i64) }).sum()
    }
    /// Chains vertex ⊂ edge ⊂ … ⊂ facet.
    fn flags(&self) -> u64 {
        let mut cnt: Vec<u64> = vec![1; self.by_dim[0].len()];
        for k in 1..self.dim {
            cnt = self.by_dim[k].iter().map(|&f| self.by_dim[k - 1].iter().zip(&cnt).filter(|(&g, _)| g & f == g).map(|(_, &c)| c).sum()).collect();
        }
        cnt.iter().sum()
    }
    fn all(&self) -> u64 {
        if self.verts.len() == 64 { u64::MAX } else { (1u64 << self.verts.len()) - 1 }
    }
    /// The vertices of a polygonal face in order round it.
    fn polygon(&self, mask: u64) -> Vec<u32> {
        let edges: Vec<u64> = self.by_dim[1].iter().copied().filter(|&e| e & mask == e).collect();
        let start = mask.trailing_zeros();
        let mut order = vec![start];
        let (mut prev, mut cur) = (u32::MAX, start);
        for _ in 0..64 {
            let next = edges.iter().filter(|&&e| e >> cur & 1 == 1).map(|&e| (e & !(1u64 << cur)).trailing_zeros()).find(|&o| o != prev);
            match next {
                Some(x) if x != start => {
                    order.push(x);
                    prev = cur;
                    cur = x;
                }
                _ => break,
            }
        }
        order
    }
    fn hyper(&self, scale: f64, sheets: bool) -> Hyper {
        let mut hb = HB::new(self.dim.max(3));
        for p in &self.verts {
            let q: Vec<f64> = p.iter().map(|x| x * scale).collect();
            hb.v(&q);
        }
        for &e in &self.by_dim[1] {
            hb.edge(e.trailing_zeros(), 63 - e.leading_zeros());
        }
        if sheets {
            let polys: Vec<u64> = if self.dim == 2 { vec![self.all()] } else { self.by_dim[2].clone() };
            for m in polys {
                let o = self.polygon(m);
                for t in 1..o.len() - 1 {
                    hb.tri(o[0], o[t], o[t + 1]);
                }
            }
        }
        hb.finish()
    }
}

const FACE_LABEL: [&str; 6] = ["Vertices", "Edges", "2-faces", "3-faces (cells)", "4-faces", "5-faces"];

/// The face counts and Euler characteristic of an n-polytope, computed from its faces.
fn nd_facts(b: &mut Built, f: &FacesN) {
    for (k, c) in f.fvec().iter().enumerate() {
        b.fact(Fact::count(FACE_LABEL[k], *c as i64));
    }
    let exact = if f.dim % 2 == 0 { "1 − (−1)ⁿ = 0" } else { "1 − (−1)ⁿ = 2" };
    b.fact(Fact::count("Euler characteristic f₀ − f₁ + f₂ − …", f.euler()).exact(exact));
}

/// Content and boundary measure of an n-polytope, labelled by dimension.
fn measure_facts(b: &mut Built, n: usize, content: (f64, &str), boundary: (f64, &str)) {
    let c = match n {
        2 => Fact::area("Area", content.0),
        3 => Fact::vol("Volume", content.0),
        _ => Fact::num(&format!("{n}-volume"), content.0),
    };
    let d = match n {
        2 => Fact::len("Perimeter", boundary.0),
        3 => Fact::area("Surface area", boundary.0),
        4 => Fact::vol("Boundary 3-volume", boundary.0),
        _ => Fact::num(&format!("Boundary {}-volume", n - 1), boundary.0),
    };
    b.fact(c.exact(content.1));
    b.fact(d.exact(boundary.1));
}

/// Content, facet content, circumradius, inradius and dihedral angle of the
/// regular n-simplex with edge 1.
fn simplex_measures(n: usize) -> [f64; 5] {
    let nf = n as f64;
    [
        (nf + 1.0).sqrt() / (factorial(n) * 2f64.powf(nf / 2.0)),
        nf.sqrt() / (factorial(n - 1) * 2f64.powf((nf - 1.0) / 2.0)),
        (nf / (2.0 * (nf + 1.0))).sqrt(),
        1.0 / (2.0 * nf * (nf + 1.0)).sqrt(),
        (1.0 / nf).acos(),
    ]
}

/// The same for the n-cross-polytope with edge 1 (its facets are (n−1)-simplices).
fn cross_measures(n: usize) -> [f64; 5] {
    let nf = n as f64;
    [2f64.powf(nf / 2.0) / factorial(n), simplex_measures(n - 1)[0], FRAC_1_SQRT_2, 1.0 / (2.0 * nf).sqrt(), (-(nf - 2.0) / nf).acos()]
}

/// Per dimension 2 to 6: name, Schläfli symbol, content, boundary, circumradius, inradius, dihedral angle.
const SIMPLEX_X: [[&str; 7]; 5] = [
    ["triangle", "{3}", "(√3/4)·a²", "3a", "(√3/3)·a", "(√3/6)·a", "π/3"],
    ["regular tetrahedron", "{3,3}", "(√2/12)·a³", "√3·a²", "(√6/4)·a", "(√6/12)·a", "arccos(1/3)"],
    ["5-cell", "{3,3,3}", "(√5/96)·a⁴", "(5√2/12)·a³", "(√10/5)·a", "(√10/20)·a", "arccos(1/4)"],
    ["5-simplex (hexateron)", "{3,3,3,3}", "(√3/480)·a⁵", "(√5/16)·a⁴", "(√15/6)·a", "(√15/30)·a", "arccos(1/5)"],
    ["6-simplex (heptapeton)", "{3,3,3,3,3}", "(√7/5760)·a⁶", "(7√3/480)·a⁵", "(√21/7)·a", "(√21/42)·a", "arccos(1/6)"],
];

/// Per dimension 2 to 6: name, Schläfli symbol, content, boundary, inradius, dihedral angle, dual, group order.
const CROSS_X: [[&str; 8]; 5] = [
    ["square", "{4}", "a²", "4a", "a/2", "π/2", "square", "2² · 2! = 8"],
    ["regular octahedron", "{3,4}", "(√2/3)·a³", "2√3·a²", "(√6/6)·a", "arccos(−1/3)", "cube", "2³ · 3! = 48"],
    ["16-cell", "{3,3,4}", "a⁴/6", "(4√2/3)·a³", "(√2/4)·a", "2π/3", "tesseract", "2⁴ · 4! = 384"],
    ["5-orthoplex (pentacross)", "{3,3,3,4}", "(√2/30)·a⁵", "(√5/3)·a⁴", "(√10/10)·a", "arccos(−3/5)", "penteract", "2⁵ · 5! = 3840"],
    ["6-orthoplex (hexacross)", "{3,3,3,3,4}", "a⁶/90", "(2√3/15)·a⁵", "(√3/6)·a", "arccos(−2/3)", "6-cube (hexeract)", "2⁶ · 6! = 46080"],
];

const SIMPLEX_ORDER: [&str; 5] = ["3! = 6", "4! = 24", "5! = 120", "6! = 720", "7! = 5040"];

fn simplex(p: &P) -> Built {
    let n = p.u("n").clamp(2, 6);
    let a = p.f("a");
    let f = simplex_faces(n);
    let x = &SIMPLEX_X[n - 2];
    let m = simplex_measures(n);
    let mut b = Built::new(Kind::Hyper);
    b.hyper = Some(f.hyper(a / 2f64.sqrt(), p.b("faces")));
    b.fact(Fact::text("Name in this dimension", x[0]));
    b.fact(Fact::text("Schläfli symbol", x[1]));
    nd_facts(&mut b, &f);
    b.fact(Fact::len("Edge length", a));
    measure_facts(&mut b, n, (m[0] * a.powi(n as i32), x[2]), ((n + 1) as f64 * m[1] * a.powi(n as i32 - 1), x[3]));
    b.fact(Fact::len("Circumradius", m[2] * a).exact(x[4]));
    b.fact(Fact::len("Inradius", m[3] * a).exact(x[5]));
    b.fact(Fact::deg(if n == 2 { "Interior angle" } else { "Dihedral angle between facets" }, m[4]).exact(x[6]));
    b.fact(Fact::text("Dual", "itself (self-dual)"));
    b.fact(Fact::text("Symmetry group", &format!("A{}: every permutation of the {} vertices", sub(n), n + 1)));
    b.fact(Fact::count("Order of the symmetry group", f.flags() as i64).exact(SIMPLEX_ORDER[n - 2]));
    b.note("Every set of vertices of a simplex spans a face, so it has C(n + 1, k + 1) faces of dimension k.");
    if n <= 3 {
        b.note("In three dimensions or fewer the shape is shown in ordinary space.");
    }
    b
}

fn cross_polytope(p: &P) -> Built {
    let n = p.u("n").clamp(2, 6);
    let a = p.f("a");
    let f = cross_faces(n);
    let x = &CROSS_X[n - 2];
    let m = cross_measures(n);
    let mut b = Built::new(Kind::Hyper);
    b.hyper = Some(f.hyper(a / 2f64.sqrt(), p.b("faces")));
    b.fact(Fact::text("Name in this dimension", x[0]));
    b.fact(Fact::text("Schläfli symbol", x[1]));
    nd_facts(&mut b, &f);
    b.fact(Fact::len("Edge length", a));
    let facets = 2f64.powi(n as i32);
    measure_facts(&mut b, n, (m[0] * a.powi(n as i32), x[2]), (facets * m[1] * a.powi(n as i32 - 1), x[3]));
    b.fact(Fact::len("Circumradius", m[2] * a).exact("(√2/2)·a"));
    b.fact(Fact::len("Inradius", m[3] * a).exact(x[4]));
    b.fact(Fact::deg(if n == 2 { "Interior angle" } else { "Dihedral angle between facets" }, m[4]).exact(x[5]));
    b.fact(Fact::text("Dual", x[6]));
    b.fact(Fact::text("Symmetry group", &format!("B{}, the hyperoctahedral group", sub(n))));
    b.fact(Fact::count("Order of the symmetry group", f.flags() as i64).exact(x[7]));
    b.note("A set of vertices spans a face exactly when it holds no opposite pair, so there are 2ᵏ⁺¹·C(n, k + 1) faces of dimension k.");
    if n <= 3 {
        b.note("In three dimensions or fewer the shape is shown in ordinary space.");
    }
    b
}

/// A subscript digit.
fn sub(n: usize) -> char {
    ['₀', '₁', '₂', '₃', '₄', '₅', '₆', '₇', '₈', '₉'][n % 10]
}

fn penteract(p: &P) -> Built {
    let a = p.f("a");
    let f = cube_faces(5);
    let mut b = Built::new(Kind::Hyper);
    b.hyper = Some(f.hyper(a / 2.0, p.b("faces")));
    b.fact(Fact::text("Schläfli symbol", "{4,3,3,3}"));
    nd_facts(&mut b, &f);
    let fv = f.fvec();
    b.fact(Fact::text("Faces by kind", &format!("{} squares, {} cubes, {} tesseracts", fv[2], fv[3], fv[4])));
    b.fact(Fact::len("Edge length", a));
    measure_facts(&mut b, 5, (a.powi(5), "a⁵"), (10.0 * a.powi(4), "10a⁴"));
    b.fact(Fact::area("Area of all 2-faces", 80.0 * a * a).exact("80a²"));
    b.fact(Fact::len("Circumradius", 5f64.sqrt() / 2.0 * a).exact("(√5/2)·a"));
    b.fact(Fact::len("Inradius", a / 2.0).exact("a/2"));
    b.fact(Fact::deg("Dihedral angle between facets", FRAC_PI_2).exact("π/2"));
    b.fact(Fact::text("Dual", "5-orthoplex (pentacross)"));
    b.fact(Fact::text("Symmetry group", "B₅, the hyperoctahedral group"));
    b.fact(Fact::count("Order of the symmetry group", f.flags() as i64).exact("2⁵ · 5! = 3840"));
    b.note("A face of the cube holds some coordinates at ±1 and lets the others run, so there are 2⁵⁻ᵏ·C(5, k) faces of dimension k.");
    b
}

// ================================================================ the glome

/// The point at angle `t` on the Hopf fibre through r(cos η, 0, sin η·cos δ, sin η·sin δ):
/// the circle (z₁, z₂)·e^{it}, a great circle of the 3-sphere.
fn hopf_fibre(r: f64, eta: f64, d: f64, t: f64) -> DVec4 {
    let (ce, se) = (eta.cos(), eta.sin());
    DVec4::new(r * ce * t.cos(), r * ce * t.sin(), r * se * (t + d).cos(), r * se * (t + d).sin())
}

/// Stereographic projection of the unit 3-sphere from (0, 0, 0, 1).
fn stereo(p: DVec4) -> DVec3 {
    DVec3::new(p.x, p.y, p.z) / (1.0 - p.w)
}

/// Gauss linking number of two closed polygons, summed exactly segment by
/// segment as signed solid angles (Klenin and Langowski).
fn linking(a: &[DVec3], b: &[DVec3]) -> f64 {
    let asin = |x: f64| x.clamp(-1.0, 1.0).asin();
    let mut total = 0.0;
    for i in 0..a.len() {
        let (p1, p2) = (a[i], a[(i + 1) % a.len()]);
        for j in 0..b.len() {
            let (p3, p4) = (b[j], b[(j + 1) % b.len()]);
            let (r13, r14, r23, r24) = (p3 - p1, p4 - p1, p3 - p2, p4 - p2);
            let n1 = r13.cross(r14).normalize_or_zero();
            let n2 = r14.cross(r24).normalize_or_zero();
            let n3 = r24.cross(r23).normalize_or_zero();
            let n4 = r23.cross(r13).normalize_or_zero();
            let omega = asin(n1.dot(n2)) + asin(n2.dot(n3)) + asin(n3.dot(n4)) + asin(n4.dot(n1));
            total += omega * (p4 - p3).cross(p2 - p1).dot(r13).signum();
        }
    }
    total / (4.0 * PI)
}

/// Linking number of two Hopf fibres of the unit 3-sphere.
fn hopf_linking(eta1: f64, d1: f64, eta2: f64, d2: f64, n: usize) -> f64 {
    let pts = |eta: f64, d: f64| (0..n).map(|i| stereo(hopf_fibre(1.0, eta, d, TAU * i as f64 / n as f64))).collect::<Vec<_>>();
    linking(&pts(eta1, d1), &pts(eta2, d2))
}

fn hypersphere(p: &P) -> Built {
    let r = p.f("r");
    let tori = p.u("tori").max(1);
    let per = p.u("fibres").max(1);
    // Fewer points on each fibre when there are many fibres.
    let seg = (14_000 / (tori * per)).clamp(32, 128);
    let mut hb = HB::new(4);
    for k in 0..tori {
        let eta = (k as f64 + 0.5) / tori as f64 * FRAC_PI_2;
        for j in 0..per {
            // Neighbouring tori are offset by half a step so their fibres interleave.
            let d = TAU * (j as f64 + 0.5 * (k % 2) as f64) / per as f64;
            hb.loop4((0..seg).map(|i| hopf_fibre(r, eta, d, TAU * i as f64 / seg as f64)));
        }
        if p.b("sheets") {
            let (ce, se) = (eta.cos(), eta.sin());
            grid4(&mut hb, 24, 12, true, true, |u, v| {
                let (a, c) = (TAU * u, TAU * v);
                DVec4::new(r * ce * a.cos(), r * ce * a.sin(), r * se * c.cos(), r * se * c.sin())
            });
        }
    }
    let lk = hopf_linking(PI / 6.0, 0.0, PI / 3.0, 2.0, 128).abs().round() as i64;
    let mut b = Built::new(Kind::Hyper);
    b.hyper = Some(hb.finish());
    b.fact(Fact::len("Radius", r));
    b.fact(Fact::vol("3-volume of the glome", 2.0 * PI * PI * r.powi(3)).exact("2π²r³"));
    b.fact(Fact::num("4-volume of the ball inside", PI * PI * r.powi(4) / 2.0).exact("π²r⁴/2"));
    b.fact(Fact::len("Length of each fibre", TAU * r).exact("2πr"));
    b.fact(Fact::count("Fibres drawn", (tori * per) as i64));
    b.fact(Fact::count("Nested Clifford tori", tori as i64));
    b.fact(Fact::count("Linking number of any two fibres", lk).exact("1"));
    b.fact(Fact::text("Hopf map", "(z₁, z₂) ↦ (2z₁z̄₂, |z₁|² − |z₂|²), from S³ onto S²; each point of S² has one great circle over it"));
    b.fact(Fact::text("Euler characteristic", "0, as for every closed odd-dimensional manifold"));
    b.note("Each closed curve is one fibre of the Hopf map: a great circle of the 3-sphere. No two fibres meet, and the fibres over one circle of latitude on S² fill one Clifford torus; the tori nest round the two core circles z₂ = 0 and z₁ = 0.");
    b.note("The linking number is computed here, by the Gauss integral summed exactly over two fibres after stereographic projection to ordinary space.");
    b
}

// ======================================================= round products

fn spherinder(p: &P) -> Built {
    let (r, h) = (p.f("r"), p.f("h"));
    let (lat, lon) = (16, 32);
    let mut hb = HB::new(4);
    let ends = [sphere4(&mut hb, r, -h / 2.0, lat, lon), sphere4(&mut hb, r, h / 2.0, lat, lon)];
    for (south, rings, north) in &ends {
        // Three latitudes and eight meridians on each end sphere.
        for k in [3, 7, 11] {
            hb.ring(&rings[k]);
        }
        for i in (0..lon).step_by(lon / 8) {
            let mut m = vec![*south];
            m.extend(rings.iter().map(|ring| ring[i]));
            m.push(*north);
            hb.path(&m);
        }
    }
    // Straight lines across the spherical cylinder S² × [−h/2, h/2].
    let (a, z) = (&ends[0], &ends[1]);
    hb.edge(a.0, z.0);
    hb.edge(a.2, z.2);
    for k in [3, 7, 11] {
        for i in (0..lon).step_by(lon / 8) {
            hb.edge(a.1[k][i], z.1[k][i]);
        }
    }
    let mut b = Built::new(Kind::Hyper);
    b.hyper = Some(hb.finish());
    b.fact(Fact::len("Radius", r));
    b.fact(Fact::len("Height", h));
    b.fact(Fact::num("4-volume", 4.0 / 3.0 * PI * r.powi(3) * h).exact("(4/3)πr³h"));
    b.fact(Fact::vol("Boundary 3-volume", 8.0 / 3.0 * PI * r.powi(3) + 4.0 * PI * r * r * h).exact("(8/3)πr³ + 4πr²h"));
    b.fact(Fact::area("Area of the two ridge spheres", 8.0 * PI * r * r).exact("2 · 4πr²"));
    b.fact(Fact::text("Boundary", "two balls B³(r) at the ends and the spherical cylinder S²(r) × [0, h] between them; together a topological 3-sphere"));
    b.fact(Fact::text("Cross-sections at fixed w", "balls of radius r"));
    b.note("The two spheres are the ridges where the end balls meet the side. Straight lines in the fourth direction run across the side between them.");
    b
}

fn cubinder(p: &P) -> Built {
    let (side, r) = (p.f("s"), p.f("r"));
    let s = side / 2.0;
    let (seg, along, rings) = (48, 8, 6);
    let corners = [(-s, -s), (s, -s), (s, s), (-s, s)];
    let circ = |c: (f64, f64), t: f64| DVec4::new(c.0, c.1, r * t.cos(), r * t.sin());
    let mut hb = HB::new(4);
    // Corner circles: corner × S¹(r).
    let mut rims: Vec<Vec<u32>> = Vec::new();
    for &c in &corners {
        rims.push(hb.loop4((0..seg).map(|i| circ(c, TAU * i as f64 / seg as f64))));
    }
    // Ridge disks: corner × D²(r).
    for (c, rim) in corners.iter().zip(&rims) {
        disk4(&mut hb, DVec4::new(c.0, c.1, 0.0, 0.0), rim, rings);
    }
    // Ridge cylinders: edge × S¹(r), from one corner circle to the next.
    for e in 0..4 {
        let (c0, c1) = (corners[e], corners[(e + 1) % 4]);
        let mut prev = rims[e].clone();
        for k in 1..=along {
            let t = k as f64 / along as f64;
            let row: Vec<u32> = if k == along {
                rims[(e + 1) % 4].clone()
            } else {
                (0..seg).map(|i| hb.v4(circ((c0.0 + (c1.0 - c0.0) * t, c0.1 + (c1.1 - c0.1) * t), TAU * i as f64 / seg as f64))).collect()
            };
            for i in 0..seg {
                let j = (i + 1) % seg;
                hb.tri(prev[i], row[i], row[j]);
                hb.tri(prev[i], row[j], prev[j]);
            }
            prev = row;
        }
        for i in (0..seg).step_by(seg / 8) {
            hb.edge(rims[e][i], rims[(e + 1) % 4][i]);
        }
    }
    let mut b = Built::new(Kind::Hyper);
    b.hyper = Some(hb.finish());
    b.fact(Fact::len("Side of the square", side));
    b.fact(Fact::len("Radius of the disk", r));
    b.fact(Fact::num("4-volume", PI * r * r * side * side).exact("πr²s²"));
    b.fact(Fact::vol("Boundary 3-volume", TAU * r * side * side + 4.0 * PI * r * r * side).exact("2πr·s² + 4πr²·s"));
    b.fact(Fact::area("Area of the ridges", 8.0 * PI * r * side + 4.0 * PI * r * r).exact("8πrs + 4πr²"));
    b.fact(Fact::text("Boundary", "one solid torus (square × circle) and four solid cylinders (edge × disk)"));
    b.fact(Fact::text("Ridges", "four cylinders (edge × circle) and four disks (corner × disk)"));
    b.note("Sheets are the ridges, where the five boundary pieces meet. Straight lines run along the square's edges at eight angles round the circle.");
    b
}

fn duocylinder(p: &P) -> Built {
    let (r1, r2) = (p.f("r1"), p.f("r2"));
    let show = p.u("show");
    let (n, m, rings) = (64, 8, 6);
    let mut hb = HB::new(4);
    // The ridge: the flat torus S¹(r₁) × S¹(r₂). ids[j][i]: i turns round circle 1, j round circle 2.
    let ids = grid4(&mut hb, n, n, true, true, |u, v| {
        let (a, c) = (TAU * u, TAU * v);
        DVec4::new(r1 * a.cos(), r1 * a.sin(), r2 * c.cos(), r2 * c.sin())
    });
    if show == 0 || show == 1 {
        // Half S¹(r₁) × D²(r₂): a disk at each of m points of circle 1.
        for k in 0..m {
            let i = k * n / m;
            let a = TAU * i as f64 / n as f64;
            let rim: Vec<u32> = (0..n).map(|j| ids[j][i]).collect();
            disk4(&mut hb, DVec4::new(r1 * a.cos(), r1 * a.sin(), 0.0, 0.0), &rim, rings);
            hb.ring(&rim);
        }
        hb.loop4((0..n).map(|i| {
            let a = TAU * i as f64 / n as f64;
            DVec4::new(r1 * a.cos(), r1 * a.sin(), 0.0, 0.0)
        }));
    }
    if show == 0 || show == 2 {
        // Half D²(r₁) × S¹(r₂): a disk at each of m points of circle 2.
        for k in 0..m {
            let j = k * n / m;
            let c = TAU * j as f64 / n as f64;
            let rim: Vec<u32> = (0..n).map(|i| ids[j][i]).collect();
            disk4(&mut hb, DVec4::new(0.0, 0.0, r2 * c.cos(), r2 * c.sin()), &rim, rings);
            hb.ring(&rim);
        }
        hb.loop4((0..n).map(|j| {
            let c = TAU * j as f64 / n as f64;
            DVec4::new(0.0, 0.0, r2 * c.cos(), r2 * c.sin())
        }));
    }
    if show == 3 {
        for k in 0..m {
            let t = k * n / m;
            let col: Vec<u32> = (0..n).map(|j| ids[j][t]).collect();
            let row: Vec<u32> = (0..n).map(|i| ids[t][i]).collect();
            hb.ring(&col);
            hb.ring(&row);
        }
    }
    let mut b = Built::new(Kind::Hyper);
    b.hyper = Some(hb.finish());
    b.fact(Fact::len("Radius r₁", r1));
    b.fact(Fact::len("Radius r₂", r2));
    b.fact(Fact::num("4-volume", PI * PI * r1 * r1 * r2 * r2).exact("π²r₁²r₂²"));
    b.fact(Fact::vol("Boundary 3-volume", 2.0 * PI * PI * r1 * r2 * (r1 + r2)).exact("2π²r₁r₂(r₁ + r₂)"));
    b.fact(Fact::vol("3-volume of the half S¹(r₁) × D²(r₂)", 2.0 * PI * PI * r1 * r2 * r2).exact("2πr₁ · πr₂² = 2π²r₁r₂²"));
    b.fact(Fact::vol("3-volume of the half D²(r₁) × S¹(r₂)", 2.0 * PI * PI * r1 * r1 * r2).exact("πr₁² · 2πr₂ = 2π²r₁²r₂"));
    b.fact(Fact::area("Area of the ridge torus", 4.0 * PI * PI * r1 * r2).exact("4π²r₁r₂"));
    b.fact(Fact::num("Gaussian curvature of the ridge", 0.0).exact("0 (flat)"));
    b.fact(Fact::text("Boundary", "two solid tori glued along the ridge torus: a genus-one Heegaard splitting of the 3-sphere"));
    b.note("Each half of the boundary is a solid torus, drawn as a ring of its meridian disks round its core circle. The halves meet only along the flat ridge torus.");
    if (r1 - r2).abs() < 1e-12 {
        b.note("With equal radii the ridge is a Clifford torus on the 3-sphere of radius r√2.");
    }
    b
}

fn clifford_torus(p: &P) -> Built {
    let big = p.f("R");
    let k = big * FRAC_1_SQRT_2;
    let (n, step) = (64, 8);
    let mut hb = HB::new(4);
    let ids = grid4(&mut hb, n, n, true, true, |u, v| {
        let (a, c) = (TAU * u, TAU * v);
        DVec4::new(k * a.cos(), k * a.sin(), k * c.cos(), k * c.sin())
    });
    for t in (0..n).step_by(step) {
        let col: Vec<u32> = (0..n).map(|j| ids[j][t]).collect();
        let row: Vec<u32> = (0..n).map(|i| ids[t][i]).collect();
        hb.ring(&col);
        hb.ring(&row);
    }
    if p.b("hopf") {
        // The diagonals v = u + δ are Hopf fibres: great circles of the 3-sphere.
        for q in 0..n / step {
            let ring: Vec<u32> = (0..n).map(|i| ids[(i + q * step) % n][i]).collect();
            hb.ring(&ring);
        }
    }
    let t = topo(&hb.tris);
    let mut b = Built::new(Kind::Hyper);
    b.hyper = Some(hb.finish());
    b.fact(Fact::len("Radius R of the 3-sphere", big));
    b.fact(Fact::len("Radius of each circle factor", k).exact("R/√2"));
    b.fact(Fact::area("Area", 2.0 * PI * PI * big * big).exact("2π²R²"));
    b.fact(Fact::num("Gaussian curvature", 0.0).exact("0 (flat)"));
    b.fact(Fact::num("Mean curvature inside the 3-sphere", 0.0).exact("0 (a minimal surface of S³)"));
    b.fact(Fact::count("Euler characteristic V − E + F of the mesh", t.euler()).exact("0"));
    b.fact(Fact::text("Intrinsic shape", "a square flat torus whose two circles each have length √2·πR"));
    b.fact(Fact::text("Divides the 3-sphere", "into two congruent solid tori, |z₁| ≥ |z₂| and |z₁| ≤ |z₂|, swapped by (z₁, z₂) ↦ (z₂, z₁)"));
    b.fact(Fact::text("Uniqueness", "the only embedded minimal torus in S³ up to rotation (Lawson's conjecture, proved by Brendle in 2013)"));
    b.note("Stereographic projection carries it to a torus in ordinary space that has the least Willmore energy, 2π², of any torus (Marques and Neves, 2014).");
    b
}

// ============================================================ Klein bottle

/// A tube round a circle of radius R whose cross-section turns half a
/// revolution into the fourth coordinate on the way round.
fn klein4(big: f64, r: f64, u: f64, v: f64) -> DVec4 {
    let ring = big + r * v.cos();
    DVec4::new(ring * u.cos(), ring * u.sin(), r * v.sin() * (u / 2.0).cos(), r * v.sin() * (u / 2.0).sin())
}

/// 2πr ∫₀^{2π} √((R + r cos v)² + (r sin v)²/4) dv: the metric is diagonal with
/// E = (R + r cos v)² + (r sin v)²/4 and G = r², independent of u.
fn klein4_area(big: f64, r: f64) -> f64 {
    TAU * r * integrate(|v| ((big + r * v.cos()).powi(2) + (r * v.sin() / 2.0).powi(2)).sqrt(), 0.0, TAU)
}

fn klein_bottle_4d(p: &P) -> Built {
    let (big, r) = (p.f("R"), p.f("r"));
    let (nu, nv) = (96, 48);
    let mut weld = Welder::new(big + r);
    // Column u = 2π lands on column u = 0 with v reversed; the welder joins them by position.
    let ids: Vec<Vec<u32>> = (0..=nu).map(|i| (0..nv).map(|j| weld.id(klein4(big, r, TAU * i as f64 / nu as f64, TAU * j as f64 / nv as f64))).collect()).collect();
    let mut hb = HB::new(4);
    for q in &weld.pts {
        hb.v4(*q);
    }
    for i in 0..nu {
        for j in 0..nv {
            let jn = (j + 1) % nv;
            hb.tri(ids[i][j], ids[i + 1][j], ids[i + 1][jn]);
            hb.tri(ids[i][j], ids[i + 1][jn], ids[i][jn]);
        }
    }
    for i in (0..nu).step_by(nu / 16) {
        hb.ring(&ids[i]);
    }
    // The curves v = 0 and v = π close after one turn; every other one needs two.
    for j in [0, nv / 2] {
        let core: Vec<u32> = (0..nu).map(|i| ids[i][j]).collect();
        hb.ring(&core);
    }
    let t = topo(&hb.tris);
    let one_sided = !orientable(&hb.tris);
    let mut b = Built::new(Kind::Hyper);
    b.hyper = Some(hb.finish());
    b.fact(Fact::len("Radius R of the centre circle", big));
    b.fact(Fact::len("Radius r of the tube", r));
    b.fact(Fact::area("Surface area", klein4_area(big, r)).exact("2πr ∫₀^{2π} √((R + r cos v)² + (r sin v)²/4) dv"));
    b.fact(Fact::count("Euler characteristic V − E + F of the welded mesh", t.euler()).exact("0"));
    b.fact(Fact::count("Edges on the boundary", t.boundary as i64).exact("0 (a closed surface)"));
    b.fact(Fact::text("Orientable", if one_sided { "no: the mesh admits no consistent choice of sides" } else { "yes" }));
    b.fact(Fact::count("Non-orientable genus 2 − χ", 2 - t.euler()).exact("2: the sum of two projective planes"));
    b.fact(Fact::text("Self-intersections in four dimensions", "none: the map (u, v) ↦ point is one-to-one because R > r"));
    b.note("Without the bench's turning, dropping the fourth coordinate folds the circle u = π flat, and the points at v and −v land on each other. Their fourth coordinates there are +r sin v and −r sin v, so the two sheets carry different colours wherever the 3D picture seems to cross: they do not meet in four dimensions.");
    b
}

// ============================================================== Calabi–Yau

/// A complex number, just enough for the Fermat curves.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Cx {
    re: f64,
    im: f64,
}

impl Cx {
    fn new(re: f64, im: f64) -> Cx {
        Cx { re, im }
    }
    fn polar(r: f64, a: f64) -> Cx {
        Cx::new(r * a.cos(), r * a.sin())
    }
    fn abs(self) -> f64 {
        self.re.hypot(self.im)
    }
    fn arg(self) -> f64 {
        self.im.atan2(self.re)
    }
    fn mul(self, o: Cx) -> Cx {
        Cx::new(self.re * o.re - self.im * o.im, self.re * o.im + self.im * o.re)
    }
    /// Principal power; zero stays zero.
    fn pow(self, p: f64) -> Cx {
        let r = self.abs();
        if r == 0.0 {
            Cx::new(0.0, 0.0)
        } else {
            Cx::polar(r.powf(p), self.arg() * p)
        }
    }
}

/// Patch (k₁, k₂) of z₁ⁿ + z₂ⁿ = 1 at ζ = θ + iξ: z₁ = e^{2πik₁/n}·cos(ζ)^{2/n},
/// z₂ = e^{2πik₂/n}·sin(ζ)^{2/n}, principal branch. `ct`, `st` are cos θ and
/// sin θ, passed in so they are exactly 0 and 1 on the patch edges.
fn fermat_point(n: usize, k1: usize, k2: usize, ct: f64, st: f64, xi: f64) -> (Cx, Cx) {
    let nf = n as f64;
    let cos_z = Cx::new(ct * xi.cosh(), -st * xi.sinh());
    let sin_z = Cx::new(st * xi.cosh(), ct * xi.sinh());
    let w1 = Cx::polar(1.0, TAU * k1 as f64 / nf);
    let w2 = Cx::polar(1.0, TAU * k2 as f64 / nf);
    (w1.mul(cos_z.pow(2.0 / nf)), w2.mul(sin_z.pow(2.0 / nf)))
}

/// Where patch (k₁, k₂) heads as ξ → +∞ (`up`) or −∞, after the compression
/// p ↦ p/(1 + |p|): cos ζ and sin ζ grow like e^{|ξ|}/2 times e^{∓iθ} and
/// e^{±i(π/2 − θ)}, so the limit is a point on the unit sphere.
fn fermat_end(n: usize, k1: usize, k2: usize, theta: f64, up: bool) -> (Cx, Cx) {
    let nf = n as f64;
    let s = if up { 1.0 } else { -1.0 };
    (Cx::polar(FRAC_1_SQRT_2, (TAU * k1 as f64 - s * 2.0 * theta) / nf), Cx::polar(FRAC_1_SQRT_2, (TAU * k2 as f64 + s * (PI - 2.0 * theta)) / nf))
}

/// Samples per patch: θ steps and half the ξ steps, keeping n² patches near 16 000 vertices.
fn cy_grid(n: usize) -> (usize, i64) {
    let per = 16_000 / (n * n);
    let nt = ((per as f64 / 2.2).sqrt().round() as usize).clamp(8, 24);
    let half = (per / (nt + 1) / 2).clamp(10, 40);
    (nt, half as i64)
}

/// Vertex (i, j) of patch (k₁, k₂): θ = (π/2)·i/nt and ξ = (n/2)·artanh(j/half),
/// with j = ±half the limits at infinity. `lam` is an nth root of c, which
/// carries the curve for 1 onto the curve for c. The result is compressed
/// into the ball of radius `size`.
#[allow(clippy::too_many_arguments)]
fn cy_vertex(n: usize, k1: usize, k2: usize, i: usize, nt: usize, j: i64, half: i64, lam: Cx, size: f64) -> DVec4 {
    let theta = FRAC_PI_2 * i as f64 / nt as f64;
    if j.abs() == half {
        let (a, b) = fermat_end(n, k1, k2, theta, j > 0);
        let u = Cx::polar(1.0, lam.arg());
        let (a, b) = (u.mul(a), u.mul(b));
        return DVec4::new(a.re, a.im, b.re, b.im) * size;
    }
    let (ct, st) = if i == 0 { (1.0, 0.0) } else if i == nt { (0.0, 1.0) } else { (theta.cos(), theta.sin()) };
    let s = j.unsigned_abs() as f64 / half as f64;
    let xi = 0.5 * n as f64 * s.atanh() * j.signum() as f64;
    let (a, b) = fermat_point(n, k1, k2, ct, st, xi);
    let (a, b) = (lam.mul(a), lam.mul(b));
    let q = DVec4::new(a.re, a.im, b.re, b.im);
    q * (size / (1.0 + q.length()))
}

/// The whole mesh: welded vertices, triangles, and the patch borders as edges.
fn cy_mesh(n: usize, phase: f64, modulus: f64, size: f64) -> (Vec<DVec4>, Vec<[u32; 3]>, Vec<[u32; 2]>) {
    let lam = Cx::polar(modulus.powf(1.0 / n as f64), phase / n as f64);
    let (nt, half) = cy_grid(n);
    let m = (2 * half) as usize;
    let mut weld = Welder::new(size);
    let mut tris = Vec::new();
    let mut seams: HashSet<(u32, u32)> = HashSet::new();
    for k1 in 0..n {
        for k2 in 0..n {
            let ids: Vec<Vec<u32>> = (0..=nt).map(|i| (-half..=half).map(|j| weld.id(cy_vertex(n, k1, k2, i, nt, j, half, lam, size))).collect()).collect();
            for i in 0..nt {
                for j in 0..m {
                    tris.push([ids[i][j], ids[i + 1][j], ids[i + 1][j + 1]]);
                    tris.push([ids[i][j], ids[i + 1][j + 1], ids[i][j + 1]]);
                }
            }
            let mut seam = |a: u32, b: u32| {
                seams.insert((a.min(b), a.max(b)));
            };
            for j in 0..m {
                seam(ids[0][j], ids[0][j + 1]);
                seam(ids[nt][j], ids[nt][j + 1]);
            }
            for i in 0..nt {
                seam(ids[i][0], ids[i + 1][0]);
                seam(ids[i][m], ids[i + 1][m]);
            }
        }
    }
    let mut edges: Vec<[u32; 2]> = seams.into_iter().map(|(a, b)| [a, b]).collect();
    edges.sort_unstable();
    (weld.pts, tris, edges)
}

/// Euler characteristic of a smooth hypersurface of degree d in CP⁴:
/// ((1 − d)⁵ − 1)/d + 5, from its Chern classes.
fn hypersurface_euler(d: i64) -> i64 {
    ((1 - d).pow(5) - 1) / d + 5
}

fn calabi_yau(p: &P) -> Built {
    let n = p.u("n").clamp(2, 8);
    let phase = p.f("slice").to_radians();
    let modulus = p.f("modulus");
    let size = 2.4;
    let (pts, tris, edges) = cy_mesh(n, phase, modulus, size);
    let t = topo(&tris);
    let genus = (2 - t.euler() - t.loops as i64) / 2;
    let mut hb = HB::new(4);
    for q in &pts {
        hb.v4(*q);
    }
    hb.tris = tris;
    hb.edges = edges;
    // Hodge numbers of the quintic: h¹¹ = 1 (the hyperplane class); h²¹ counts
    // quintic polynomials, C(9, 4) = 126, less the 25 dimensions of GL(5).
    let (h11, h21) = (1i64, 126 - 25);
    let c = Cx::polar(modulus, phase);
    let nn = n as i64;
    let mut b = Built::new(Kind::Hyper);
    b.hyper = Some(hb.finish());
    b.fact(Fact::count("Real dimension of the quintic threefold", 6).exact("complex dimension 3"));
    b.fact(Fact::count("Real dimension of the slice shown", 2).exact("complex dimension 1"));
    b.fact(Fact::count("Euler characteristic of the quintic", hypersurface_euler(5)).exact("2(h¹¹ − h²¹) = −200"));
    b.fact(Fact::count("Hodge number h¹¹", h11));
    b.fact(Fact::count("Hodge number h²¹", h21).exact("126 − 25 = 101"));
    b.fact(Fact::text("Ricci-flat Kähler metric", "exists (Yau, 1978), but no closed formula for it is known"));
    b.fact(Fact::text("Slice", &format!("z₁ⁿ + z₂ⁿ = c with c = {:.4} {} {:.4}i", c.re, if c.im < 0.0 { "−" } else { "+" }, c.im.abs())));
    b.fact(Fact::count("Patches", (n * n) as i64).exact("n²"));
    b.fact(Fact::count("Points at infinity (ends)", t.loops as i64).exact("n"));
    b.fact(Fact::count("Euler characteristic of the drawn surface", t.euler()).exact("2n − n²"));
    b.fact(Fact::count("Genus of the completed slice curve", genus).exact(&format!("(n − 1)(n − 2)/2 = {}", (nn - 1) * (nn - 2) / 2)));
    b.note("What is shown: the exact complex curve z₁ⁿ + z₂ⁿ = c, a real surface in C² = R⁴, built from n² patches z₁ = e^{2πik₁/n}·cos(ζ)^{2/n}, z₂ = e^{2πik₂/n}·sin(ζ)^{2/n} that meet along shared edges. It is not the whole Calabi–Yau manifold, which has six real dimensions.");
    b.note("In the chart z₅ = 1 the quintic z₁⁵ + … + z₅⁵ = 0 reads z₁⁵ + z₂⁵ = −1 − z₃⁵ − z₄⁵, so with n = 5 each value of c is the slice where z₃ and z₄ are held fixed. Moving c moves through that family of slices, each one exact.");
    b.note("The surface runs off to infinity, so C² is compressed by p ↦ p/(1 + |p|): every point of the curve is drawn inside the ball, and its n ends reach the boundary sphere along n circles.");
    match n {
        3 => {
            b.note("With n = 3 the completed curve is a torus, an elliptic curve. An elliptic curve is itself a complete Calabi–Yau manifold of complex dimension one.");
        }
        5 => {}
        _ => {
            b.note("For n other than 5 the curve is the matching slice of the degree-n Fermat hypersurface in CP⁴, which is a Calabi–Yau threefold only when n = 5.");
        }
    }
    b
}

// =================================================================== tests

#[cfg(test)]
mod tests {
    use super::*;

    fn dotn(a: &[f64], b: &[f64]) -> f64 {
        a.iter().zip(b).map(|(x, y)| x * y).sum()
    }

    fn subn(a: &[f64], b: &[f64]) -> Vec<f64> {
        a.iter().zip(b).map(|(x, y)| x - y).collect()
    }

    fn det(mut m: Vec<Vec<f64>>) -> f64 {
        let n = m.len();
        let mut d = 1.0;
        for c in 0..n {
            let p = (c..n).max_by(|&a, &b| m[a][c].abs().total_cmp(&m[b][c].abs())).unwrap_or(c);
            if m[p][c] == 0.0 {
                return 0.0;
            }
            if p != c {
                m.swap(p, c);
                d = -d;
            }
            d *= m[c][c];
            for r in c + 1..n {
                let f = m[r][c] / m[c][c];
                for k in c..n {
                    let t = f * m[c][k];
                    m[r][k] -= t;
                }
            }
        }
        d
    }

    /// k-volume of the simplex on a base point and k more points.
    fn simplex_volume(pts: &[Vec<f64>]) -> f64 {
        let k = pts.len() - 1;
        let vs: Vec<Vec<f64>> = pts[1..].iter().map(|p| subn(p, &pts[0])).collect();
        let g: Vec<Vec<f64>> = (0..k).map(|i| (0..k).map(|j| dotn(&vs[i], &vs[j])).collect()).collect();
        det(g).max(0.0).sqrt() / factorial(k)
    }

    fn close(a: f64, b: f64, rel: f64) -> bool {
        (a - b).abs() <= rel * b.abs().max(1e-12)
    }

    fn spec(id: &str) -> Spec {
        specs().into_iter().find(|s| s.id == id).unwrap_or_else(|| panic!("no spec {id}"))
    }

    fn built(id: &str, set: &[(&str, f64)]) -> Built {
        let s = spec(id);
        (s.build)(&P::with(&s, set))
    }

    fn verts4(h: &Hyper) -> Vec<DVec4> {
        h.coords.chunks_exact(4).map(|c| DVec4::new(c[0], c[1], c[2], c[3])).collect()
    }

    #[test]
    fn regular_polytopes_have_the_right_face_lattice() {
        // (V, E, F, C), sides of a 2-face, vertices of a cell, 2-faces of a cell.
        let want = [
            ((16, 32, 24, 8), 4, 8, 6),
            ((5, 10, 10, 5), 3, 4, 4),
            ((8, 24, 32, 16), 3, 4, 4),
            ((24, 96, 96, 24), 3, 6, 8),
            ((600, 1200, 720, 120), 5, 20, 12),
            ((120, 720, 1200, 600), 3, 4, 4),
        ];
        for (k, (fv, sides, cell_v, cell_f)) in want.into_iter().enumerate() {
            let l = reg_lattice(k);
            let got = (l.v.len(), l.edges.len(), l.faces.len(), l.cells.len());
            assert_eq!(got, fv, "polytope {k}");
            assert_eq!(got.0 as i64 - got.1 as i64 + got.2 as i64 - got.3 as i64, 0, "Euler, polytope {k}");
            assert!(l.faces.iter().all(|f| f.len() == sides), "polytope {k}: face sides");
            assert!(l.cells.iter().all(|c| c.len() == cell_v), "polytope {k}: cell size");
            assert!(l.cell_faces.iter().all(|c| c.len() == cell_f), "polytope {k}: faces per cell");
            // Each 2-face lies in exactly two cells (the diamond property of a face lattice).
            assert!(l.face_cells.iter().all(|c| c.len() == 2), "polytope {k}: cells per face");
            // Every polygon edge is an edge of the polytope.
            let es: HashSet<[usize; 2]> = l.edges.iter().copied().collect();
            for f in &l.faces {
                for i in 0..f.len() {
                    let (a, b) = (f[i], f[(i + 1) % f.len()]);
                    assert!(es.contains(&[a.min(b), a.max(b)]));
                }
            }
        }
    }

    #[test]
    fn regular_polytopes_have_equal_edges_and_lie_on_their_sphere() {
        let rs = regs();
        for r in &rs {
            let a = r.a * 1.3;
            let b = built(r.id, &[("a", a)]);
            let h = b.hyper.as_ref().expect("hyper");
            assert_eq!(h.dim, 4);
            let v = verts4(h);
            for e in &h.edges {
                let d = v[e[0] as usize].distance(v[e[1] as usize]);
                assert!(close(d, a, 1e-12), "{}: edge {d}", r.id);
            }
            for q in &v {
                assert!(close(q.length(), r.r_out.0 * a, 1e-12), "{}: radius {}", r.id, q.length());
            }
            // No other pair of vertices is as close as an edge.
            let mut pairs = 0;
            for i in 0..v.len() {
                for j in i + 1..v.len() {
                    if v[i].distance(v[j]) < a * (1.0 + 1e-9) {
                        pairs += 1;
                    }
                }
            }
            assert_eq!(pairs, h.edges.len(), "{}", r.id);
        }
    }

    #[test]
    fn regular_polytope_measures_match_their_closed_forms() {
        let rs = regs();
        let orders = [384u64, 120, 384, 1152, 14400, 14400];
        for (k, r) in rs.iter().enumerate() {
            let l = reg_lattice(k);
            let e = l.edge;
            let (vol, bnd, area) = l.measures();
            assert!(close(vol / e.powi(4), r.vol.0, 1e-10), "{}: hypervolume {} vs {}", r.id, vol / e.powi(4), r.vol.0);
            assert!(close(bnd / e.powi(3), r.bnd.0, 1e-10), "{}: boundary {} vs {}", r.id, bnd / e.powi(3), r.bnd.0);
            assert!(close(area / (e * e), r.area.0, 1e-10), "{}: area {} vs {}", r.id, area / (e * e), r.area.0);
            // Inradius: the distance from the centre to every cell's hyperplane.
            for (c, nrm) in l.cells.iter().zip(&l.normals) {
                let d = nrm.dot(l.v[c[0]]);
                assert!(close(d / e, r.r_in.0, 1e-10), "{}: inradius {}", r.id, d / e);
            }
            // Dihedral angle at every 2-face.
            for fc in &l.face_cells {
                let ang = PI - l.normals[fc[0]].dot(l.normals[fc[1]]).clamp(-1.0, 1.0).acos();
                assert!((ang - r.dihedral.0).abs() < 1e-9, "{}: dihedral {}", r.id, ang.to_degrees());
            }
            assert_eq!(l.flags(), orders[k], "{}: flags", r.id);
            // The 4-volume equals a quarter of inradius × boundary (cones from the centre).
            assert!(close(r.vol.0, r.r_in.0 * r.bnd.0 / 4.0, 1e-12), "{}: cone formula", r.id);
        }
    }

    #[test]
    fn found_faces_and_cells_are_true_faces() {
        // A set of vertices is a face when some linear function is largest
        // exactly there; the direction to the set's centroid serves.
        for k in 0..6 {
            let l = reg_lattice(k);
            let sets = l.faces.iter().chain(&l.cells);
            for s in sets {
                let c = s.iter().map(|&i| l.v[i]).sum::<DVec4>() / s.len() as f64;
                let top = c.dot(l.v[s[0]]);
                for (i, q) in l.v.iter().enumerate() {
                    let x = c.dot(*q);
                    if s.contains(&i) {
                        assert!((x - top).abs() < 1e-9 * top, "polytope {k}");
                    } else {
                        assert!(x < top - 1e-9 * top, "polytope {k}: vertex {i} reaches a face");
                    }
                }
            }
        }
    }

    #[test]
    fn tesseract_lattice_matches_the_cube_enumeration() {
        let l = reg_lattice(0);
        let c = cube_faces(4);
        assert_eq!(c.fvec(), vec![l.v.len(), l.edges.len(), l.faces.len(), l.cells.len()]);
        assert_eq!(c.flags(), l.flags());
        let x = cross_faces(4);
        let l16 = reg_lattice(2);
        assert_eq!(x.fvec(), vec![l16.v.len(), l16.edges.len(), l16.faces.len(), l16.cells.len()]);
        let s = simplex_faces(4);
        let l5 = reg_lattice(1);
        assert_eq!(s.fvec(), vec![l5.v.len(), l5.edges.len(), l5.faces.len(), l5.cells.len()]);
    }

    #[test]
    fn penteract_is_right() {
        let f = cube_faces(5);
        assert_eq!(f.fvec(), vec![32, 80, 80, 40, 10]);
        assert_eq!(f.euler(), 2);
        assert_eq!(f.flags(), 3840);
        let a = 1.7;
        let b = built("penteract", &[("a", a)]);
        let h = b.hyper.as_ref().expect("hyper");
        assert_eq!(h.dim, 5);
        let v: Vec<&[f64]> = h.coords.chunks_exact(5).collect();
        for e in &h.edges {
            let d = dotn(&subn(v[e[0] as usize], v[e[1] as usize]), &subn(v[e[0] as usize], v[e[1] as usize])).sqrt();
            assert!(close(d, a, 1e-12));
        }
        for q in &v {
            assert!(close(dotn(q, q).sqrt(), 5f64.sqrt() / 2.0 * a, 1e-12));
        }
        assert_eq!(h.tris.len(), 160);
        // Content by cones from the centre over the ten facets, each a 4-cube
        // whose volume comes from the Gram determinant of its four edges.
        let mut content = 0.0;
        for &facet in &f.by_dim[4] {
            let base = facet.trailing_zeros() as usize;
            let edges: Vec<Vec<f64>> = f.by_dim[1]
                .iter()
                .filter(|&&e| e & facet == e && e >> base & 1 == 1)
                .map(|&e| {
                    let other = (e & !(1u64 << base)).trailing_zeros() as usize;
                    subn(&f.verts[other], &f.verts[base])
                })
                .collect();
            assert_eq!(edges.len(), 4);
            let g: Vec<Vec<f64>> = (0..4).map(|i| (0..4).map(|j| dotn(&edges[i], &edges[j])).collect()).collect();
            let vol4 = det(g).sqrt();
            let centre: Vec<f64> = (0..5).map(|k| (0..32).filter(|&i| facet >> i & 1 == 1).map(|i| f.verts[i][k]).sum::<f64>() / 16.0).collect();
            content += dotn(&centre, &centre).sqrt() * vol4 / 5.0;
        }
        // Raw coordinates have edge 2.
        assert!(close(content / 32.0, 1.0, 1e-12), "{content}");
    }

    #[test]
    fn simplices_and_cross_polytopes_in_every_dimension() {
        let binom = |n: usize, k: usize| (factorial(n) / (factorial(k) * factorial(n - k))).round() as usize;
        for n in 2..=6 {
            let s = simplex_faces(n);
            let want: Vec<usize> = (0..n).map(|k| binom(n + 1, k + 1)).collect();
            assert_eq!(s.fvec(), want, "simplex {n}");
            assert_eq!(s.euler(), if n % 2 == 0 { 0 } else { 2 });
            assert_eq!(s.flags() as f64, factorial(n + 1));
            let x = cross_faces(n);
            let want: Vec<usize> = (0..n).map(|k| (1 << (k + 1)) * binom(n, k + 1)).collect();
            assert_eq!(x.fvec(), want, "cross {n}");
            assert_eq!(x.euler(), if n % 2 == 0 { 0 } else { 2 });
            assert_eq!(x.flags() as f64, 2f64.powi(n as i32) * factorial(n));
            for f in [&s, &x] {
                // Every listed face is a true face: the sum of its vertices,
                // as a linear function, is largest exactly on it.
                for faces in &f.by_dim {
                    for &m in faces {
                        let ids: Vec<usize> = (0..f.verts.len()).filter(|&i| m >> i & 1 == 1).collect();
                        let c: Vec<f64> = (0..n).map(|k| ids.iter().map(|&i| f.verts[i][k]).sum()).collect();
                        let top = dotn(&c, &f.verts[ids[0]]);
                        for (i, q) in f.verts.iter().enumerate() {
                            let val = dotn(&c, q);
                            if ids.contains(&i) {
                                assert!((val - top).abs() < 1e-9);
                            } else {
                                assert!(val < top - 1e-9);
                            }
                        }
                    }
                }
            }
            // Measures at edge 1 against independent geometry.
            let scale = FRAC_1_SQRT_2;
            let sv: Vec<Vec<f64>> = s.verts.iter().map(|p| p.iter().map(|x| x * scale).collect()).collect();
            let sm = simplex_measures(n);
            assert!(close(simplex_volume(&sv), sm[0], 1e-10), "simplex {n} content");
            assert!(close(simplex_volume(&sv[1..]), sm[1], 1e-10), "simplex {n} facet");
            assert!(close(dotn(&sv[0], &sv[0]).sqrt(), sm[2], 1e-12), "simplex {n} circumradius");
            let facet_centre: Vec<f64> = (0..n).map(|k| sv[1..].iter().map(|p| p[k]).sum::<f64>() / n as f64).collect();
            assert!(close(dotn(&facet_centre, &facet_centre).sqrt(), sm[3], 1e-12), "simplex {n} inradius");
            // Facet opposite vertex i faces −vᵢ.
            let cos = dotn(&sv[0], &sv[1]) / dotn(&sv[0], &sv[0]);
            assert!((PI - cos.acos() - sm[4]).abs() < 1e-12, "simplex {n} dihedral");
            let xv: Vec<Vec<f64>> = x.verts.iter().map(|p| p.iter().map(|q| q * scale).collect()).collect();
            let xm = cross_measures(n);
            let facets = &x.by_dim[n - 1];
            assert_eq!(facets.len(), 1 << n);
            let mut content = 0.0;
            let mut boundary = 0.0;
            for &m in facets {
                let pts: Vec<Vec<f64>> = (0..2 * n).filter(|&i| m >> i & 1 == 1).map(|i| xv[i].clone()).collect();
                content += det(pts.clone()).abs() / factorial(n);
                boundary += simplex_volume(&pts);
                let c: Vec<f64> = (0..n).map(|k| pts.iter().map(|p| p[k]).sum::<f64>() / n as f64).collect();
                assert!(close(dotn(&c, &c).sqrt(), xm[3], 1e-12), "cross {n} inradius");
            }
            assert!(close(content, xm[0], 1e-10), "cross {n} content {content}");
            assert!(close(boundary, 2f64.powi(n as i32) * xm[1], 1e-10), "cross {n} boundary");
            assert!(close(dotn(&xv[0], &xv[0]).sqrt(), xm[2], 1e-12));
            // Facets sharing n − 1 vertices: normals are their sign vectors.
            let (f0, f1) = (facets[0], facets.iter().copied().find(|&g| (g & facets[0]).count_ones() as usize == n - 1).expect("neighbour"));
            let normal = |m: u64| (0..n).map(|k| if m >> (2 * k) & 1 == 1 { 1.0 } else { -1.0 }).collect::<Vec<f64>>();
            let cos = dotn(&normal(f0), &normal(f1)) / n as f64;
            assert!((PI - cos.acos() - xm[4]).abs() < 1e-12, "cross {n} dihedral");
            // The drawn shapes.
            for id in ["simplex", "cross-polytope"] {
                let b = built(id, &[("n", n as f64)]);
                let h = b.hyper.as_ref().expect("hyper");
                assert_eq!(h.dim, n.max(3));
            }
        }
    }

    #[test]
    fn hopf_fibres_are_great_circles_and_link_once() {
        let r = 1.7;
        for &(eta, d) in &[(0.3, 0.0), (0.8, 1.1), (1.3, 4.0)] {
            let (p0, p1) = (hopf_fibre(r, eta, d, 0.0), hopf_fibre(r, eta, d, FRAC_PI_2));
            for i in 0..20 {
                let t = TAU * i as f64 / 20.0;
                let q = hopf_fibre(r, eta, d, t);
                assert!(close(q.length(), r, 1e-12));
                // In the plane through the centre spanned by p0 and p1.
                assert!((q - (p0 * t.cos() + p1 * t.sin())).length() < 1e-12);
            }
        }
        let pairs = [(0.3, 0.0, 1.0, 2.0), (PI / 6.0, 0.0, PI / 3.0, 2.0), (0.5, 0.0, 0.5, PI), (0.2, 1.0, 1.2, 1.0)];
        for (e1, d1, e2, d2) in pairs {
            let lk = hopf_linking(e1, d1, e2, d2, 128);
            assert!((lk.abs() - 1.0).abs() < 1e-6, "linking {lk}");
        }
        // Control: two circles z₂ = const on a torus do not link.
        let lat = |d: f64| (0..128).map(|i| {
            let t = TAU * i as f64 / 128.0;
            stereo(DVec4::new(0.8f64.cos() * t.cos(), 0.8f64.cos() * t.sin(), 0.8f64.sin() * d.cos(), 0.8f64.sin() * d.sin()))
        }).collect::<Vec<_>>();
        assert!(linking(&lat(0.0), &lat(PI)).abs() < 1e-6);
        let b = built("hypersphere", &[("r", r), ("sheets", 1.0)]);
        let h = b.hyper.as_ref().expect("hyper");
        assert!(verts4(h).iter().all(|q| close(q.length(), r, 1e-12)));
        assert!(b.facts.iter().any(|f| f.label.starts_with("Linking") && f.value == Some(1.0)));
    }

    #[test]
    fn clifford_torus_is_flat_closed_and_splits_the_sphere_evenly() {
        let big = 1.4;
        let b = built("clifford-torus", &[("R", big)]);
        let h = b.hyper.as_ref().expect("hyper");
        let v = verts4(h);
        for q in &v {
            assert!(close(q.length(), big, 1e-12));
            assert!(close(q.x.hypot(q.y), big * FRAC_1_SQRT_2, 1e-12));
            assert!(close(q.z.hypot(q.w), big * FRAC_1_SQRT_2, 1e-12));
        }
        let t = topo(&h.tris);
        assert_eq!(t.euler(), 0);
        assert_eq!(t.boundary, 0);
        assert!(orientable(&h.tris));
        let area: f64 = h.tris.iter().map(|t| tri_area4(v[t[0] as usize], v[t[1] as usize], v[t[2] as usize])).sum();
        assert!(close(area, 2.0 * PI * PI * big * big, 2e-3), "{area}");
        // Swapping z₁ and z₂ carries the torus onto itself.
        let key = |q: DVec4| q.to_array().map(|x| (x * 1e9).round() as i64);
        let set: HashSet<[i64; 4]> = v.iter().map(|&q| key(q)).collect();
        assert!(v.iter().all(|q| set.contains(&key(DVec4::new(q.z, q.w, q.x, q.y)))));
    }

    #[test]
    fn round_products_lie_on_their_boundaries() {
        let b = built("duocylinder", &[("r1", 0.9), ("r2", 1.4)]);
        for q in verts4(b.hyper.as_ref().expect("hyper")) {
            let m = (q.x.hypot(q.y) / 0.9).max(q.z.hypot(q.w) / 1.4);
            assert!((m - 1.0).abs() < 1e-12, "duocylinder {m}");
        }
        let b = built("spherinder", &[("r", 1.1), ("h", 2.6)]);
        for q in verts4(b.hyper.as_ref().expect("hyper")) {
            assert!(close(q.truncate().length(), 1.1, 1e-12) && close(q.w.abs(), 1.3, 1e-12), "spherinder");
        }
        let b = built("cubinder", &[("s", 1.6), ("r", 0.7)]);
        for q in verts4(b.hyper.as_ref().expect("hyper")) {
            let m = (q.x.abs() / 0.8).max(q.y.abs() / 0.8).max(q.z.hypot(q.w) / 0.7);
            assert!((m - 1.0).abs() < 1e-12, "cubinder {m}");
            // Every point is on a ridge: a corner disk or an edge × circle.
            let corner = close(q.x.abs(), 0.8, 1e-12) && close(q.y.abs(), 0.8, 1e-12);
            let rim = close(q.z.hypot(q.w), 0.7, 1e-12) && (close(q.x.abs(), 0.8, 1e-12) || close(q.y.abs(), 0.8, 1e-12));
            assert!(corner || rim);
        }
        // The duocylinder's ridge mesh approaches 4π²r₁r₂.
        let b = built("duocylinder", &[("r1", 0.9), ("r2", 1.4), ("show", 3.0)]);
        let h = b.hyper.as_ref().expect("hyper");
        let v = verts4(h);
        let area: f64 = h.tris.iter().map(|t| tri_area4(v[t[0] as usize], v[t[1] as usize], v[t[2] as usize])).sum();
        assert!(close(area, 4.0 * PI * PI * 0.9 * 1.4, 2e-3));
    }

    #[test]
    fn klein_bottle_is_embedded_in_four_dimensions_but_its_shadow_is_not() {
        let (big, r) = (1.2, 0.5);
        let (nu, nv) = (80, 40);
        let mut s = Vec::new();
        for i in 0..nu {
            for j in 0..nv {
                let (u, v) = (TAU * i as f64 / nu as f64, TAU * j as f64 / nv as f64);
                s.push((u, v, klein4(big, r, u, v)));
            }
        }
        let circ = |x: f64| {
            let y = x.rem_euclid(TAU);
            y.min(TAU - y)
        };
        // Distance in the parameter domain, where (u + 2π, v) is (u, −v).
        let pd = |u1: f64, v1: f64, u2: f64, v2: f64| {
            let du = (u1 - u2).abs();
            du.hypot(circ(v1 - v2)).min((TAU - du).hypot(circ(v1 + v2)))
        };
        let (mut min4, mut min3) = (f64::INFINITY, f64::INFINITY);
        for a in 0..s.len() {
            for b in a + 1..s.len() {
                let (u1, v1, p) = s[a];
                let (u2, v2, q) = s[b];
                if pd(u1, v1, u2, v2) < 0.6 {
                    continue;
                }
                min4 = min4.min(p.distance(q));
                min3 = min3.min(p.truncate().distance(q.truncate()));
            }
        }
        assert!(min4 > 0.1, "points far apart on the surface come within {min4} in 4D");
        assert!(min3 < 1e-12, "the 3D shadow should cross itself, closest {min3}");
    }

    #[test]
    fn klein_bottle_mesh_is_closed_non_orientable_with_euler_zero() {
        let (big, r) = (1.3, 0.6);
        let b = built("klein-bottle-in-four-dimensions", &[("R", big), ("r", r)]);
        let h = b.hyper.as_ref().expect("hyper");
        let t = topo(&h.tris);
        assert_eq!(t.euler(), 0);
        assert_eq!(t.boundary, 0);
        assert_eq!(t.singular, 0);
        assert!(!orientable(&h.tris));
        let v = verts4(h);
        let area: f64 = h.tris.iter().map(|t| tri_area4(v[t[0] as usize], v[t[1] as usize], v[t[2] as usize])).sum();
        assert!(close(area, klein4_area(big, r), 2e-3), "{area} vs {}", klein4_area(big, r));
        // For a thin tube the area tends to that of a torus, 4π²Rr.
        assert!(close(klein4_area(1.0, 1e-4), 4.0 * PI * PI * 1e-4, 1e-4));
    }

    #[test]
    fn calabi_yau_slices_lie_exactly_on_their_curves() {
        let powi = |z: Cx, n: usize| (0..n).fold(Cx::new(1.0, 0.0), |acc, _| acc.mul(z));
        for n in 2..=8 {
            for &(modulus, phase) in &[(1.0, 0.0), (0.3, 1.0), (3.7, 4.0)] {
                let c = Cx::polar(modulus, phase);
                let lam = Cx::polar(f64::powf(modulus, 1.0 / n as f64), phase / n as f64);
                for k1 in 0..n {
                    for k2 in 0..n {
                        for i in 0..=6 {
                            let th = FRAC_PI_2 * i as f64 / 6.0;
                            for &xi in &[-4.0, -1.0, -0.1, 0.0, 0.2, 2.5, 6.0] {
                                let (a, b) = fermat_point(n, k1, k2, th.cos(), th.sin(), xi);
                                let (a, b) = (lam.mul(a), lam.mul(b));
                                let (an, bn) = (powi(a, n), powi(b, n));
                                let res = Cx::new(an.re + bn.re - c.re, an.im + bn.im - c.im).abs();
                                let scale = an.abs().max(bn.abs()).max(modulus);
                                assert!(res <= 1e-11 * scale, "n {n}: residual {res}");
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn calabi_yau_patches_glue_into_the_right_surface() {
        for n in 2..=8 {
            for &(phase, modulus) in &[(0.0, 1.0), (2.0, 0.4), (5.5, 3.0)] {
                let size = 2.4;
                let (pts, tris, _) = cy_mesh(n, phase, modulus, size);
                let t = topo(&tris);
                assert_eq!(t.singular, 0, "n {n}: an edge on three or more triangles");
                assert_eq!(t.loops, n, "n {n}: ends");
                let nn = n as i64;
                assert_eq!(t.euler(), 2 * nn - nn * nn, "n {n}: Euler characteristic");
                let genus = (2 - t.euler() - t.loops as i64) / 2;
                assert_eq!(genus, (nn - 1) * (nn - 2) / 2, "n {n}: genus");
                assert!(pts.iter().all(|q| q.length() <= size * (1.0 + 1e-12)));
                if n == 3 {
                    assert_eq!(genus, 1, "the Fermat cubic is a torus");
                }
                assert!(pts.len() <= 20_000 && tris.len() <= 60_000, "n {n}: {} vertices", pts.len());
            }
        }
    }

    #[test]
    fn quintic_numbers() {
        assert_eq!(hypersurface_euler(5), -200);
        assert_eq!(hypersurface_euler(5), 2 * (1 - 101));
        // A smooth cubic threefold in CP⁴ has χ = −6.
        assert_eq!(hypersurface_euler(3), -6);
        let quintic_monomials = (factorial(9) / (factorial(4) * factorial(5))).round() as i64;
        assert_eq!(quintic_monomials - 25, 101);
    }

    #[test]
    fn every_hyper_shape_stays_small_enough_to_turn_live() {
        for s in specs() {
            let mut sets: Vec<Vec<(&str, f64)>> = vec![Vec::new()];
            for p in &s.params {
                sets.push(vec![(p.key, p.min)]);
                sets.push(vec![(p.key, p.max)]);
            }
            // All counts at their largest together.
            sets.push(s.params.iter().map(|p| (p.key, p.max)).collect());
            for set in sets {
                let b = (s.build)(&P::with(&s, &set));
                let h = b.hyper.as_ref().expect("hyper");
                let nv = h.coords.len() / h.dim;
                assert!(nv <= 20_000 && h.tris.len() <= 60_000, "{} {set:?}: {nv} vertices, {} triangles", s.id, h.tris.len());
                assert!(h.edges.iter().all(|e| e[0] != e[1]), "{}: loop edge", s.id);
                assert!(h.tris.iter().all(|t| t[0] != t[1] && t[1] != t[2] && t[0] != t[2]), "{}: degenerate triangle", s.id);
            }
        }
    }

    #[test]
    fn every_listed_name_is_here() {
        let want = [
            "tesseract", "hypercube", "8-cell", "4-cube", "5-cell", "4-simplex", "pentachoron", "16-cell", "4-orthoplex", "hexadecachoron", "24-cell",
            "icositetrachoron", "120-cell", "hecatonicosachoron", "600-cell", "hexacosichoron", "penteract", "5-cube", "simplex", "n-simplex",
            "cross-polytope", "orthoplex", "hypersphere", "glome", "3-sphere", "spherinder", "cubinder", "duocylinder", "clifford torus",
            "calabi–yau manifold", "klein bottle in four dimensions",
        ];
        let names: HashSet<String> = specs().iter().flat_map(|s| std::iter::once(s.name).chain(s.aka.iter().copied())).map(|n| n.to_lowercase()).collect();
        for w in want {
            assert!(names.contains(w), "missing {w}");
        }
    }
}
