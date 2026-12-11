//! Shared tools for the shape builders: triangle meshes, polyhedra, tubes,
//! solids of revolution, implicit surfaces, planar regions with holes, and
//! adaptive quadrature for exact measures.

use super::{Fact, Line, Tone};
use glam::{DQuat, DVec2, DVec3};
use std::collections::{BTreeMap, HashMap};

// ------------------------------------------------------------- triangle mesh

/// Triangles with one normal per vertex and an optional colour value per
/// vertex. A zero normal means "work it out from the triangles around me"
/// (see [`TriMesh::finish_normals`]).
#[derive(Debug, Default, Clone)]
pub struct TriMesh {
    pub pos: Vec<DVec3>,
    pub nrm: Vec<DVec3>,
    pub tri: Vec<[u32; 3]>,
    /// Empty, or one value in `[0, 1]` per vertex: drawn through a colour ramp.
    pub val: Vec<f32>,
}

impl TriMesh {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_empty(&self) -> bool {
        self.tri.is_empty()
    }

    /// A vertex whose normal is computed later from its triangles.
    pub fn vertex(&mut self, p: DVec3) -> u32 {
        self.pos.push(p);
        self.nrm.push(DVec3::ZERO);
        (self.pos.len() - 1) as u32
    }

    /// A vertex with a known normal.
    pub fn vertex_n(&mut self, p: DVec3, n: DVec3) -> u32 {
        self.pos.push(p);
        self.nrm.push(n.normalize_or_zero());
        (self.pos.len() - 1) as u32
    }

    pub fn tri(&mut self, a: u32, b: u32, c: u32) {
        self.tri.push([a, b, c]);
    }

    /// Two triangles: `a b c` and `a c d`, counter-clockwise seen from the front.
    pub fn quad(&mut self, a: u32, b: u32, c: u32, d: u32) {
        self.tri.push([a, b, c]);
        self.tri.push([a, c, d]);
    }

    /// A flat polygon with its own vertices and one normal. The points must be
    /// planar and form a simple polygon (convex or not), counter-clockwise
    /// seen from the side the face should look toward. Returns the normal.
    pub fn face(&mut self, pts: &[DVec3]) -> Option<DVec3> {
        if pts.len() < 3 {
            return None;
        }
        let (n, _) = newell(pts);
        let n = n.normalize_or_zero();
        if n == DVec3::ZERO {
            return None;
        }
        let base = self.pos.len() as u32;
        for p in pts {
            self.vertex_n(*p, n);
        }
        if pts.len() == 3 {
            self.tri(base, base + 1, base + 2);
            return Some(n);
        }
        let (u, v) = plane_basis(n);
        let flat: Vec<DVec2> = pts.iter().map(|p| DVec2::new(p.dot(u), p.dot(v))).collect();
        for t in earcut(&flat, &[]).chunks_exact(3) {
            self.orient_push(base, [t[0], t[1], t[2]], n);
        }
        Some(n)
    }

    /// A star or self-intersecting planar polygon (a pentagram face) drawn
    /// as the region it encloses: a fan from `center`, which must see every
    /// edge. `normal` is the direction the face looks toward.
    pub fn star_face(&mut self, pts: &[DVec3], center: DVec3, normal: DVec3) {
        let n = normal.normalize_or_zero();
        let c = self.vertex_n(center, n);
        let base = self.pos.len() as u32;
        for p in pts {
            self.vertex_n(*p, n);
        }
        let k = pts.len() as u32;
        for i in 0..k {
            self.orient_push(0, [c, base + i, base + (i + 1) % k], n);
        }
    }

    /// A planar region with holes in the plane `z`, facing +z. Outer and
    /// hole rings may run either way round.
    pub fn region(&mut self, outer: &[DVec2], holes: &[Vec<DVec2>], z: f64) {
        if outer.len() < 3 {
            return;
        }
        let base = self.pos.len() as u32;
        let mut all: Vec<DVec2> = outer.to_vec();
        let mut starts = Vec::new();
        for h in holes {
            if h.len() >= 3 {
                starts.push(all.len());
                all.extend_from_slice(h);
            }
        }
        for p in &all {
            self.vertex_n(DVec3::new(p.x, p.y, z), DVec3::Z);
        }
        let flat: Vec<f64> = all.iter().flat_map(|p| [p.x, p.y]).collect();
        let tris = earcutr::earcut(&flat, &starts, 2).unwrap_or_default();
        for t in tris.chunks_exact(3) {
            self.orient_push(base, [t[0] as u32, t[1] as u32, t[2] as u32], DVec3::Z);
        }
    }

    /// Push a triangle (indices relative to `base`) turned to face `n`.
    fn orient_push(&mut self, base: u32, t: [u32; 3], n: DVec3) {
        let [a, b, c] = [t[0] + base, t[1] + base, t[2] + base];
        let (pa, pb, pc) = (self.pos[a as usize], self.pos[b as usize], self.pos[c as usize]);
        if (pb - pa).cross(pc - pa).dot(n) < 0.0 {
            self.tri(a, c, b);
        } else {
            self.tri(a, b, c);
        }
    }

    /// A parametric sheet: `f(u, v)` for `u, v` in `[0, 1]`, `nu` by `nv`
    /// quads. A wrapped direction shares its seam vertices, so normals are
    /// smooth across it. Triangles face along `∂f/∂u × ∂f/∂v`.
    pub fn grid(&mut self, nu: usize, nv: usize, wrap_u: bool, wrap_v: bool, f: impl Fn(f64, f64) -> DVec3) {
        let nu = nu.max(1);
        let nv = nv.max(1);
        let cu = if wrap_u { nu } else { nu + 1 };
        let cv = if wrap_v { nv } else { nv + 1 };
        let base = self.pos.len() as u32;
        for j in 0..cv {
            for i in 0..cu {
                self.vertex(f(i as f64 / nu as f64, j as f64 / nv as f64));
            }
        }
        let id = |i: usize, j: usize| base + ((j % cv) * cu + (i % cu)) as u32;
        for j in 0..nv {
            for i in 0..nu {
                self.quad(id(i, j), id(i + 1, j), id(i + 1, j + 1), id(i, j + 1));
            }
        }
    }

    pub fn append(&mut self, other: &TriMesh) {
        let base = self.pos.len() as u32;
        self.pos.extend_from_slice(&other.pos);
        self.nrm.extend_from_slice(&other.nrm);
        if !other.val.is_empty() || !self.val.is_empty() {
            self.val.resize(base as usize, 0.0);
            if other.val.is_empty() {
                self.val.resize(self.pos.len(), 0.0);
            } else {
                self.val.extend_from_slice(&other.val);
            }
        }
        self.tri.extend(other.tri.iter().map(|t| [t[0] + base, t[1] + base, t[2] + base]));
    }

    /// Move every vertex. Normals are cleared and recomputed later.
    pub fn map(&mut self, f: impl Fn(DVec3) -> DVec3) {
        for p in &mut self.pos {
            *p = f(*p);
        }
        for n in &mut self.nrm {
            *n = DVec3::ZERO;
        }
    }

    /// Rotate then translate, keeping the normals.
    pub fn rigid(&mut self, q: DQuat, t: DVec3) {
        for p in &mut self.pos {
            *p = q * *p + t;
        }
        for n in &mut self.nrm {
            *n = q * *n;
        }
    }

    pub fn scale(&mut self, k: f64) {
        for p in &mut self.pos {
            *p *= k;
        }
        if k < 0.0 {
            self.flip();
        }
    }

    /// Turn every triangle and normal around.
    pub fn flip(&mut self) {
        for t in &mut self.tri {
            t.swap(1, 2);
        }
        for n in &mut self.nrm {
            *n = -*n;
        }
    }

    /// Fill in every zero normal with the area-weighted average of the
    /// triangles around that vertex.
    pub fn finish_normals(&mut self) {
        self.nrm.resize(self.pos.len(), DVec3::ZERO);
        let open: Vec<bool> = self.nrm.iter().map(|n| *n == DVec3::ZERO).collect();
        if !open.iter().any(|&o| o) {
            return;
        }
        let mut acc = vec![DVec3::ZERO; self.pos.len()];
        for t in &self.tri {
            let [a, b, c] = t.map(|i| self.pos[i as usize]);
            let n = (b - a).cross(c - a);
            for &i in t {
                acc[i as usize] += n;
            }
        }
        for (i, o) in open.iter().enumerate() {
            if *o {
                self.nrm[i] = acc[i].normalize_or(DVec3::Z);
            }
        }
    }

    /// Total area of the triangles.
    pub fn area(&self) -> f64 {
        self.tri
            .iter()
            .map(|t| {
                let [a, b, c] = t.map(|i| self.pos[i as usize]);
                0.5 * (b - a).cross(c - a).length()
            })
            .sum()
    }

    /// Signed volume by the divergence theorem. Positive for a closed mesh
    /// whose triangles face outward.
    pub fn volume(&self) -> f64 {
        self.tri
            .iter()
            .map(|t| {
                let [a, b, c] = t.map(|i| self.pos[i as usize]);
                a.dot(b.cross(c)) / 6.0
            })
            .sum()
    }

    pub fn bounds(&self) -> Option<(DVec3, DVec3)> {
        bounds_of(self.pos.iter().copied())
    }

    /// Merge vertices closer than `eps`, keeping the first normal.
    pub fn weld(&mut self, eps: f64) {
        let mut map: HashMap<(i64, i64, i64), u32> = HashMap::new();
        let mut remap = vec![0u32; self.pos.len()];
        let mut pos = Vec::new();
        let mut nrm = Vec::new();
        let mut val = Vec::new();
        let q = |x: f64| (x / eps).round() as i64;
        for (i, p) in self.pos.iter().enumerate() {
            let key = (q(p.x), q(p.y), q(p.z));
            let id = *map.entry(key).or_insert_with(|| {
                pos.push(*p);
                nrm.push(self.nrm.get(i).copied().unwrap_or(DVec3::ZERO));
                if let Some(v) = self.val.get(i) {
                    val.push(*v);
                }
                (pos.len() - 1) as u32
            });
            remap[i] = id;
        }
        self.pos = pos;
        self.nrm = nrm;
        self.val = if self.val.is_empty() { Vec::new() } else { val };
        self.tri = self.tri.iter().map(|t| t.map(|i| remap[i as usize])).filter(|t| t[0] != t[1] && t[1] != t[2] && t[0] != t[2]).collect();
    }

    /// Colour every vertex by `f(position) -> [0, 1]`.
    pub fn color_by(&mut self, f: impl Fn(DVec3) -> f64) {
        self.val = self.pos.iter().map(|p| f(*p).clamp(0.0, 1.0) as f32).collect();
    }

    /// Edges used by exactly one triangle: zero for a closed surface.
    pub fn boundary_edges(&self) -> usize {
        let mut count: HashMap<(u32, u32), i32> = HashMap::new();
        for t in &self.tri {
            for k in 0..3 {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                *count.entry((a.min(b), a.max(b))).or_insert(0) += 1;
            }
        }
        count.values().filter(|&&c| c == 1).count()
    }
}

pub fn bounds_of(pts: impl Iterator<Item = DVec3>) -> Option<(DVec3, DVec3)> {
    let mut lo = DVec3::splat(f64::INFINITY);
    let mut hi = DVec3::splat(f64::NEG_INFINITY);
    let mut any = false;
    for p in pts {
        lo = lo.min(p);
        hi = hi.max(p);
        any = true;
    }
    any.then_some((lo, hi))
}

/// Newell's normal and the polygon's area (half its length). For a star
/// polygon the area counts each region by how many times it is wound.
pub fn newell(pts: &[DVec3]) -> (DVec3, f64) {
    let mut n = DVec3::ZERO;
    for i in 0..pts.len() {
        let a = pts[i];
        let b = pts[(i + 1) % pts.len()];
        n += DVec3::new((a.y - b.y) * (a.z + b.z), (a.z - b.z) * (a.x + b.x), (a.x - b.x) * (a.y + b.y));
    }
    (n, 0.5 * n.length())
}

/// Two unit vectors spanning the plane with normal `n`.
pub fn plane_basis(n: DVec3) -> (DVec3, DVec3) {
    let n = n.normalize_or(DVec3::Z);
    let helper = if n.x.abs() < 0.9 { DVec3::X } else { DVec3::Y };
    let u = n.cross(helper).normalize();
    (u, n.cross(u))
}

/// Triangulate a simple polygon with holes. Indices run over `outer`
/// followed by each hole in turn.
pub fn earcut(outer: &[DVec2], holes: &[Vec<DVec2>]) -> Vec<u32> {
    if outer.len() < 3 {
        return Vec::new();
    }
    if outer.len() == 3 && holes.is_empty() {
        return vec![0, 1, 2];
    }
    let mut flat: Vec<f64> = outer.iter().flat_map(|p| [p.x, p.y]).collect();
    let mut starts = Vec::new();
    for h in holes {
        starts.push(flat.len() / 2);
        flat.extend(h.iter().flat_map(|p| [p.x, p.y]));
    }
    earcutr::earcut(&flat, &starts, 2).unwrap_or_default().into_iter().map(|i| i as u32).collect()
}

/// Signed area by the shoelace formula: positive when counter-clockwise.
pub fn polygon_area(pts: &[DVec2]) -> f64 {
    let n = pts.len();
    0.5 * (0..n).map(|i| pts[i].perp_dot(pts[(i + 1) % n])).sum::<f64>()
}

pub fn polyline_length(pts: &[DVec3], closed: bool) -> f64 {
    let n = pts.len();
    if n < 2 {
        return 0.0;
    }
    let segs = if closed { n } else { n - 1 };
    (0..segs).map(|i| (pts[(i + 1) % n] - pts[i]).length()).sum()
}

/// Lift 2D points to the table (z = 0).
pub fn lift(pts: &[DVec2]) -> Vec<DVec3> {
    pts.iter().map(|p| DVec3::new(p.x, p.y, 0.0)).collect()
}

/// A line of the main ink colour.
pub fn ink(pts: Vec<DVec3>, closed: bool) -> Line {
    Line { pts, closed, tone: Tone::Ink }
}

/// A light construction line.
pub fn faint(pts: Vec<DVec3>, closed: bool) -> Line {
    Line { pts, closed, tone: Tone::Faint }
}

/// An amber highlight.
pub fn accent(pts: Vec<DVec3>, closed: bool) -> Line {
    Line { pts, closed, tone: Tone::Accent }
}

// ---------------------------------------------------------------- polyhedra

/// A polyhedron as vertices and faces. Each face lists vertex indices
/// counter-clockwise seen from outside. Faces may be star polygons (a
/// Kepler–Poinsot solid), in which case [`Polyhedron::volume`] and
/// [`Polyhedron::area`] count each region with its winding density.
#[derive(Debug, Default, Clone)]
pub struct Polyhedron {
    pub verts: Vec<DVec3>,
    pub faces: Vec<Vec<usize>>,
}

impl Polyhedron {
    pub fn new(verts: Vec<DVec3>, faces: Vec<Vec<usize>>) -> Self {
        Polyhedron { verts, faces }
    }

    pub fn face_points(&self, f: usize) -> Vec<DVec3> {
        self.faces[f].iter().map(|&i| self.verts[i]).collect()
    }

    /// Unique edges, each as `[low, high]`.
    pub fn edges(&self) -> Vec<[usize; 2]> {
        let mut set = std::collections::BTreeSet::new();
        for f in &self.faces {
            for k in 0..f.len() {
                let (a, b) = (f[k], f[(k + 1) % f.len()]);
                set.insert([a.min(b), a.max(b)]);
            }
        }
        set.into_iter().collect()
    }

    pub fn euler(&self) -> i64 {
        self.verts.len() as i64 - self.edges().len() as i64 + self.faces.len() as i64
    }

    /// Volume by the divergence theorem (with winding density for star faces).
    pub fn volume(&self) -> f64 {
        let mut v = 0.0;
        for f in &self.faces {
            let p = self.face_points_ref(f);
            let (n, _) = newell(&p);
            // Each face contributes (1/3) * (n_area · point on the face).
            v += n.dot(p[0]) / 6.0;
        }
        v
    }

    /// Total face area (with winding density for star faces).
    pub fn area(&self) -> f64 {
        self.faces.iter().map(|f| newell(&self.face_points_ref(f)).1).sum()
    }

    fn face_points_ref(&self, f: &[usize]) -> Vec<DVec3> {
        f.iter().map(|&i| self.verts[i]).collect()
    }

    /// Number of faces with each count of sides.
    pub fn face_counts(&self) -> BTreeMap<usize, usize> {
        let mut m = BTreeMap::new();
        for f in &self.faces {
            *m.entry(f.len()).or_insert(0) += 1;
        }
        m
    }

    /// Lengths of the shortest and longest edges.
    pub fn edge_range(&self) -> (f64, f64) {
        let mut lo = f64::INFINITY;
        let mut hi: f64 = 0.0;
        for [a, b] in self.edges() {
            let l = (self.verts[a] - self.verts[b]).length();
            lo = lo.min(l);
            hi = hi.max(l);
        }
        (lo, hi)
    }

    /// Scale about the origin.
    pub fn scale(&mut self, k: f64) {
        for v in &mut self.verts {
            *v *= k;
        }
    }

    /// Move the centroid of the vertices to the origin.
    pub fn center(&mut self) {
        let c = self.verts.iter().copied().sum::<DVec3>() / self.verts.len().max(1) as f64;
        for v in &mut self.verts {
            *v -= c;
        }
    }

    /// Scale so the shortest edge has length `len`.
    pub fn with_edge(mut self, len: f64) -> Self {
        let (lo, _) = self.edge_range();
        if lo > 0.0 && lo.is_finite() {
            self.scale(len / lo);
        }
        self
    }

    /// Every face as flat triangles. Star faces need [`TriMesh::star_face`]
    /// instead; this treats faces as simple polygons.
    pub fn mesh(&self, m: &mut TriMesh) {
        for f in &self.faces {
            m.face(&self.face_points_ref(f));
        }
    }

    /// Every edge as an ink line.
    pub fn edge_lines(&self, lines: &mut Vec<Line>) {
        for [a, b] in self.edges() {
            lines.push(ink(vec![self.verts[a], self.verts[b]], false));
        }
    }

    /// Vertices, edges, faces, Euler characteristic, face types, surface
    /// area and volume.
    pub fn standard_facts(&self) -> Vec<Fact> {
        let mut out = vec![
            Fact::count("Vertices", self.verts.len() as i64),
            Fact::count("Edges", self.edges().len() as i64),
            Fact::count("Faces", self.faces.len() as i64),
            Fact::count("Euler characteristic V − E + F", self.euler()),
        ];
        let kinds: Vec<String> = self.face_counts().iter().map(|(s, c)| format!("{c} {}", polygon_name(*s, *c != 1))).collect();
        out.push(Fact::text("Faces by kind", &kinds.join(", ")));
        out.push(Fact::area("Surface area", self.area()));
        out.push(Fact::vol("Volume", self.volume()));
        out
    }
}

/// "triangle", "squares", "pentagon" … for face listings.
pub fn polygon_name(sides: usize, plural: bool) -> String {
    let base = match sides {
        3 => "triangle",
        4 => "quadrilateral",
        5 => "pentagon",
        6 => "hexagon",
        7 => "heptagon",
        8 => "octagon",
        9 => "nonagon",
        10 => "decagon",
        12 => "dodecagon",
        n => return format!("{n}-gon{}", if plural { "s" } else { "" }),
    };
    format!("{base}{}", if plural { "s" } else { "" })
}

// --------------------------------------------------------------- generators

/// A tube of `radius` around a path. Frames are carried along by parallel
/// transport; on a closed path the leftover twist is spread evenly, so the
/// seam matches. Open tubes get flat end caps.
pub fn tube(m: &mut TriMesh, path: &[DVec3], closed: bool, radius: f64, sides: usize) {
    let n = path.len();
    if n < 2 {
        return;
    }
    let sides = sides.max(3);
    let tangent = |i: usize| -> DVec3 {
        let (a, b) = if closed {
            (path[(i + n - 1) % n], path[(i + 1) % n])
        } else {
            (path[i.saturating_sub(1)], path[(i + 1).min(n - 1)])
        };
        (b - a).normalize_or(DVec3::Z)
    };
    let mut t0 = tangent(0);
    let mut normal = plane_basis(t0).0;
    let mut frames = Vec::with_capacity(n);
    frames.push(normal);
    for i in 1..n {
        let t1 = tangent(i);
        // Rotation-minimizing step: turn the normal by the rotation taking t0 to t1.
        let q = DQuat::from_rotation_arc(t0, t1);
        normal = (q * normal).reject_from(t1).normalize_or(plane_basis(t1).0);
        frames.push(normal);
        t0 = t1;
    }
    let mut twist = 0.0;
    if closed {
        // Angle between where the frame ended and where it started, about the first tangent.
        let t = tangent(0);
        let q = DQuat::from_rotation_arc(tangent(n - 1), t);
        let end = (q * frames[n - 1]).reject_from(t).normalize_or(frames[0]);
        twist = frames[0].cross(end).dot(t).atan2(frames[0].dot(end));
    }
    let rings = n;
    let base = m.pos.len() as u32;
    for i in 0..rings {
        let t = tangent(i);
        let a = if closed { -twist * i as f64 / n as f64 } else { 0.0 };
        let nrm = DQuat::from_axis_angle(t, a) * frames[i];
        let bin = t.cross(nrm);
        for k in 0..sides {
            let th = std::f64::consts::TAU * k as f64 / sides as f64;
            let d = nrm * th.cos() + bin * th.sin();
            m.vertex_n(path[i] + d * radius, d);
        }
    }
    let id = |i: usize, k: usize| base + ((i % rings) * sides + (k % sides)) as u32;
    let segs = if closed { rings } else { rings - 1 };
    for i in 0..segs {
        for k in 0..sides {
            m.quad(id(i, k), id(i, k + 1), id(i + 1, k + 1), id(i + 1, k));
        }
    }
    if !closed {
        for (i, dir) in [(0usize, -1.0), (n - 1, 1.0)] {
            let t = tangent(i) * dir;
            let c = m.vertex_n(path[i], t);
            let ring: Vec<u32> = (0..sides)
                .map(|k| {
                    let p = m.pos[id(i, k) as usize];
                    m.vertex_n(p, t)
                })
                .collect();
            for k in 0..sides {
                let (a, b) = (ring[k], ring[(k + 1) % sides]);
                let (pa, pb, pc) = (m.pos[a as usize], m.pos[b as usize], m.pos[c as usize]);
                if (pa - pc).cross(pb - pc).dot(t) >= 0.0 {
                    m.tri(c, a, b);
                } else {
                    m.tri(c, b, a);
                }
            }
        }
    }
}

/// Spin a profile of `(r, z)` points about the z axis in `segs` steps. The
/// profile runs bottom to top with `r ≥ 0`; points on the axis become single
/// poles. Faces point outward for that ordering.
pub fn revolve(m: &mut TriMesh, profile: &[DVec2], segs: usize) {
    let segs = segs.max(3);
    let mut rings: Vec<Vec<u32>> = Vec::with_capacity(profile.len());
    for p in profile {
        if p.x.abs() < 1e-12 {
            let v = m.vertex(DVec3::new(0.0, 0.0, p.y));
            rings.push(vec![v; segs]);
        } else {
            rings.push(
                (0..segs)
                    .map(|j| {
                        let a = std::f64::consts::TAU * j as f64 / segs as f64;
                        m.vertex(DVec3::new(p.x * a.cos(), p.x * a.sin(), p.y))
                    })
                    .collect(),
            );
        }
    }
    for i in 0..profile.len().saturating_sub(1) {
        for j in 0..segs {
            let k = (j + 1) % segs;
            let (a, b, c, d) = (rings[i][j], rings[i][k], rings[i + 1][k], rings[i + 1][j]);
            if a != b {
                m.tri(a, b, c);
            }
            if c != d {
                m.tri(a, c, d);
            }
        }
    }
}

/// The surface `f = 0` inside the box `lo..hi`, sampled on an `n³` grid by
/// marching tetrahedra. Negative `f` is inside: triangles face toward
/// increasing `f`, and normals follow the gradient.
pub fn implicit(f: impl Fn(DVec3) -> f64, lo: DVec3, hi: DVec3, n: usize) -> TriMesh {
    let n = n.clamp(4, 200);
    let step = (hi - lo) / n as f64;
    let at = |i: usize, j: usize, k: usize| lo + DVec3::new(i as f64, j as f64, k as f64) * step;
    let stride = n + 1;
    let idx = |i: usize, j: usize, k: usize| (k * stride + j) * stride + i;
    let mut vals = vec![0.0f64; stride * stride * stride];
    for k in 0..=n {
        for j in 0..=n {
            for i in 0..=n {
                vals[idx(i, j, k)] = f(at(i, j, k));
            }
        }
    }
    let h = step.min_element() * 0.05;
    let grad = |p: DVec3| {
        DVec3::new(
            f(p + DVec3::X * h) - f(p - DVec3::X * h),
            f(p + DVec3::Y * h) - f(p - DVec3::Y * h),
            f(p + DVec3::Z * h) - f(p - DVec3::Z * h),
        )
    };
    let mut m = TriMesh::new();
    let mut cache: HashMap<(usize, usize), u32> = HashMap::new();
    // Cube corners, and the six tetrahedra around the main diagonal 0–6.
    const C: [(usize, usize, usize); 8] = [(0, 0, 0), (1, 0, 0), (1, 1, 0), (0, 1, 0), (0, 0, 1), (1, 0, 1), (1, 1, 1), (0, 1, 1)];
    const T: [[usize; 4]; 6] = [[0, 5, 1, 6], [0, 1, 2, 6], [0, 2, 3, 6], [0, 3, 7, 6], [0, 7, 4, 6], [0, 4, 5, 6]];
    let mut edge_vertex = |m: &mut TriMesh, a: usize, b: usize, pa: DVec3, pb: DVec3, va: f64, vb: f64| -> u32 {
        let key = (a.min(b), a.max(b));
        if let Some(&v) = cache.get(&key) {
            return v;
        }
        let t = if (vb - va).abs() < 1e-300 { 0.5 } else { (va / (va - vb)).clamp(0.0, 1.0) };
        let p = pa + (pb - pa) * t;
        let v = m.vertex_n(p, grad(p));
        cache.insert(key, v);
        v
    };
    for k in 0..n {
        for j in 0..n {
            for i in 0..n {
                let corner: Vec<(usize, DVec3, f64)> = C
                    .iter()
                    .map(|&(dx, dy, dz)| {
                        let id = idx(i + dx, j + dy, k + dz);
                        (id, at(i + dx, j + dy, k + dz), vals[id])
                    })
                    .collect();
                for tet in T {
                    let c: Vec<&(usize, DVec3, f64)> = tet.iter().map(|&q| &corner[q]).collect();
                    let inside: Vec<usize> = (0..4).filter(|&q| c[q].2 < 0.0).collect();
                    let outside: Vec<usize> = (0..4).filter(|&q| c[q].2 >= 0.0).collect();
                    let mut ev = |m: &mut TriMesh, p: usize, q: usize| edge_vertex(m, c[p].0, c[q].0, c[p].1, c[q].1, c[p].2, c[q].2);
                    let push = |m: &mut TriMesh, a: u32, b: u32, cc: u32| {
                        if a == b || b == cc || a == cc {
                            return;
                        }
                        let (pa, pb, pc) = (m.pos[a as usize], m.pos[b as usize], m.pos[cc as usize]);
                        let g = m.nrm[a as usize] + m.nrm[b as usize] + m.nrm[cc as usize];
                        if (pb - pa).cross(pc - pa).dot(g) < 0.0 {
                            m.tri(a, cc, b);
                        } else {
                            m.tri(a, b, cc);
                        }
                    };
                    match inside.len() {
                        1 => {
                            let s = inside[0];
                            let (a, b, cc) = (ev(&mut m, s, outside[0]), ev(&mut m, s, outside[1]), ev(&mut m, s, outside[2]));
                            push(&mut m, a, b, cc);
                        }
                        3 => {
                            let s = outside[0];
                            let (a, b, cc) = (ev(&mut m, s, inside[0]), ev(&mut m, s, inside[1]), ev(&mut m, s, inside[2]));
                            push(&mut m, a, b, cc);
                        }
                        2 => {
                            let (p, q) = (inside[0], inside[1]);
                            let (r, s) = (outside[0], outside[1]);
                            let a = ev(&mut m, p, r);
                            let b = ev(&mut m, p, s);
                            let cc = ev(&mut m, q, s);
                            let d = ev(&mut m, q, r);
                            push(&mut m, a, b, cc);
                            push(&mut m, a, cc, d);
                        }
                        _ => {}
                    }
                }
            }
        }
    }
    m
}

// --------------------------------------------------------------- quadrature

/// ∫ₐᵇ f by adaptive Gauss–Kronrod (7, 15), to an absolute tolerance near
/// 1e-12 of the scale of the answer.
pub fn integrate(f: impl Fn(f64) -> f64, a: f64, b: f64) -> f64 {
    fn gk(f: &dyn Fn(f64) -> f64, a: f64, b: f64) -> (f64, f64) {
        const XGK: [f64; 8] = [
            0.991_455_371_120_812_6,
            0.949_107_912_342_758_5,
            0.864_864_423_359_769_1,
            0.741_531_185_599_394_4,
            0.586_087_235_467_691_1,
            0.405_845_151_377_397_2,
            0.207_784_955_007_898_5,
            0.0,
        ];
        const WGK: [f64; 8] = [
            0.022_935_322_010_529_22,
            0.063_092_092_629_978_55,
            0.104_790_010_322_250_18,
            0.140_653_259_715_525_92,
            0.169_004_726_639_267_9,
            0.190_350_578_064_785_4,
            0.204_432_940_075_298_9,
            0.209_482_141_084_727_83,
        ];
        const WG: [f64; 4] = [0.129_484_966_168_869_7, 0.279_705_391_489_276_7, 0.381_830_050_505_118_9, 0.417_959_183_673_469_4];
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
    /// An interval waiting to be split, ordered by its error estimate.
    struct Piece(f64, f64, f64, f64);
    impl PartialEq for Piece {
        fn eq(&self, o: &Self) -> bool {
            self.3.total_cmp(&o.3).is_eq()
        }
    }
    impl Eq for Piece {}
    impl PartialOrd for Piece {
        fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> {
            Some(self.cmp(o))
        }
    }
    impl Ord for Piece {
        fn cmp(&self, o: &Self) -> std::cmp::Ordering {
            self.3.total_cmp(&o.3)
        }
    }
    if a == b {
        return 0.0;
    }
    // Globally adaptive: always split the piece with the largest error, so the
    // work goes where the integrand is hard, and stop after a fixed budget so a
    // singular or noisy integrand cannot run away.
    let (whole, err) = gk(&f, a, b);
    let mut heap = std::collections::BinaryHeap::new();
    heap.push(Piece(a, b, whole, err));
    let (mut total, mut total_err) = (whole, err);
    for _ in 0..4000 {
        let tol = 1e-13 * total.abs().max(1e-3);
        if total_err <= tol {
            break;
        }
        let Some(Piece(lo, hi, v, e)) = heap.pop() else { break };
        if (hi - lo).abs() <= 1e-14 * (1.0 + lo.abs()) {
            heap.push(Piece(lo, hi, v, 0.0));
            total_err -= e;
            continue;
        }
        let m = 0.5 * (lo + hi);
        let (l, el) = gk(&f, lo, m);
        let (r, er) = gk(&f, m, hi);
        total += l + r - v;
        total_err += el + er - e;
        heap.push(Piece(lo, m, l, el));
        heap.push(Piece(m, hi, r, er));
    }
    // Sum the pieces afresh: the running total collects rounding.
    heap.into_iter().map(|p| p.2).sum()
}

/// Length of a smooth curve `c(t)` for `t` in `[a, b]`, from its derivative.
pub fn arc_length(dc: impl Fn(f64) -> DVec3, a: f64, b: f64) -> f64 {
    integrate(|t| dc(t).length(), a, b)
}

/// Sample `f` at `n + 1` evenly spaced values of `t` in `[a, b]`.
pub fn sample(f: impl Fn(f64) -> DVec3, a: f64, b: f64, n: usize) -> Vec<DVec3> {
    let n = n.max(1);
    (0..=n).map(|i| f(a + (b - a) * i as f64 / n as f64)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::PI;

    #[test]
    fn quadrature_is_exact_to_machine_precision() {
        assert!((integrate(f64::sin, 0.0, PI) - 2.0).abs() < 1e-13);
        assert!((integrate(|x| x.powi(7), 0.0, 1.0) - 0.125).abs() < 1e-14);
        assert!((integrate(|x| (1.0 - x * x).sqrt(), -1.0, 1.0) - PI / 2.0).abs() < 1e-9);
        // Ellipse perimeter with a = 2, b = 1 (Ramanujan's series value).
        let p = arc_length(|t| DVec3::new(-2.0 * t.sin(), t.cos(), 0.0), 0.0, 2.0 * PI);
        assert!((p - 9.688_448_220_547_675).abs() < 1e-10, "{p}");
    }

    #[test]
    fn quadrature_stops_on_hard_integrands() {
        let t = std::time::Instant::now();
        // An endpoint singularity converges, slowly; a jumpy integrand just has to finish.
        assert!((integrate(|x| 1.0 / x.sqrt(), 0.0, 1.0) - 2.0).abs() < 1e-6);
        let v = integrate(|x| (1.0 / x).sin(), 1e-9, 1.0);
        assert!(v.is_finite());
        assert!(t.elapsed().as_secs_f64() < 2.0);
    }

    #[test]
    fn revolved_sphere_is_closed_and_measures_right() {
        let mut m = TriMesh::new();
        let profile: Vec<DVec2> = (0..=200).map(|i| {
            let a = -PI / 2.0 + PI * i as f64 / 200.0;
            DVec2::new(a.cos().max(0.0), a.sin())
        }).collect();
        revolve(&mut m, &profile, 400);
        assert_eq!(m.boundary_edges(), 0);
        assert!((m.volume() - 4.0 / 3.0 * PI).abs() < 1e-3, "{}", m.volume());
        assert!((m.area() - 4.0 * PI).abs() < 1e-3);
    }

    #[test]
    fn implicit_sphere_faces_out() {
        let m = implicit(|p| p.length() - 1.0, DVec3::splat(-1.3), DVec3::splat(1.3), 48);
        assert!(m.volume() > 0.0);
        assert!((m.volume() - 4.0 / 3.0 * PI).abs() < 0.03, "{}", m.volume());
        let mut w = m.clone();
        w.weld(1e-9);
        assert_eq!(w.boundary_edges(), 0);
    }

    #[test]
    fn closed_tube_has_no_seam_gap() {
        let path: Vec<DVec3> = (0..240).map(|i| {
            let t = std::f64::consts::TAU * i as f64 / 240.0;
            // A trefoil: its frame twists, which the closing correction must absorb.
            DVec3::new(t.sin() + 2.0 * (2.0 * t).sin(), t.cos() - 2.0 * (2.0 * t).cos(), -(3.0 * t).sin())
        }).collect();
        let mut m = TriMesh::new();
        tube(&mut m, &path, true, 0.2, 16);
        assert_eq!(m.boundary_edges(), 0);
        assert!(m.volume() > 0.0);
        // Neighbouring rings stay close: no twisted seam.
        let ring = |i: usize| m.pos[i * 16];
        assert!((ring(239) - ring(0)).length() < 0.3);
    }

    #[test]
    fn cube_polyhedron_facts() {
        let v: Vec<DVec3> = (0..8).map(|i| DVec3::new((i & 1) as f64, ((i >> 1) & 1) as f64, ((i >> 2) & 1) as f64)).collect();
        let faces = vec![vec![0, 2, 3, 1], vec![4, 5, 7, 6], vec![0, 1, 5, 4], vec![2, 6, 7, 3], vec![0, 4, 6, 2], vec![1, 3, 7, 5]];
        let p = Polyhedron::new(v, faces);
        assert_eq!(p.euler(), 2);
        assert!((p.volume() - 1.0).abs() < 1e-12);
        assert!((p.area() - 6.0).abs() < 1e-12);
        let mut m = TriMesh::new();
        p.mesh(&mut m);
        assert!((m.volume() - 1.0).abs() < 1e-12);
    }

    #[test]
    fn region_with_hole() {
        let ring = |r: f64, n: usize| (0..n).map(|i| {
            let a = std::f64::consts::TAU * i as f64 / n as f64;
            DVec2::new(r * a.cos(), r * a.sin())
        }).collect::<Vec<_>>();
        let mut m = TriMesh::new();
        m.region(&ring(2.0, 64), &[ring(1.0, 64)], 0.0);
        let want = polygon_area(&ring(2.0, 64)) - polygon_area(&ring(1.0, 64));
        assert!((m.area() - want).abs() < 1e-9);
        assert!(m.nrm.iter().all(|n| (*n - DVec3::Z).length() < 1e-12));
    }
}
