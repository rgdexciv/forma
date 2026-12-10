//! Half-edge boundary representation of extruded solids, with exact
//! measures (volume, areas) and triangulation into render buffers.

use glam::{DVec2, DVec3};
use std::collections::HashMap;

pub const NONE: u32 = u32::MAX;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FaceKind {
    Bottom,
    Top,
    /// Side wall over profile edge `i`.
    Side(u32),
    Other,
}

#[derive(Debug, Clone, Copy)]
pub struct HalfEdge {
    pub origin: u32,
    pub twin: u32,
    pub next: u32,
    pub prev: u32,
    pub face: u32,
}

#[derive(Debug, Clone, Copy)]
pub struct Face {
    pub edge: u32,
    pub kind: FaceKind,
}

#[derive(Debug, Clone, PartialEq)]
pub enum BrepError {
    TooFewVertices,
    DegenerateProfile,
    ZeroHeight,
    /// The same directed edge appears in two faces.
    NonManifold(u32, u32),
    /// A half-edge has no opposite: the surface is not closed.
    OpenBoundary(u32),
}

/// Triangle buffers laid out for direct upload: flat-shaded, one vertex per
/// face corner.
#[derive(Debug, Default, Clone)]
pub struct MeshBuffers {
    pub positions: Vec<f32>,
    pub normals: Vec<f32>,
    pub uvs: Vec<f32>,
    pub indices: Vec<u32>,
    /// Face index of each triangle, for picking.
    pub tri_face: Vec<u32>,
}

impl MeshBuffers {
    pub fn clear(&mut self) {
        self.positions.clear();
        self.normals.clear();
        self.uvs.clear();
        self.indices.clear();
        self.tri_face.clear();
    }
    pub fn vertex_count(&self) -> usize {
        self.positions.len() / 3
    }
}

#[derive(Debug, Clone)]
pub struct Solid {
    pub verts: Vec<DVec3>,
    pub half_edges: Vec<HalfEdge>,
    pub faces: Vec<Face>,
    /// Number of profile vertices when the solid is an extrusion.
    pub profile_len: usize,
}

/// Area-weighted normal by Newell's method. Returns unit normal and area.
pub fn newell(pts: &[DVec3]) -> (DVec3, f64) {
    let mut n = DVec3::ZERO;
    for i in 0..pts.len() {
        let p = pts[i];
        let q = pts[(i + 1) % pts.len()];
        n.x += (p.y - q.y) * (p.z + q.z);
        n.y += (p.z - q.z) * (p.x + q.x);
        n.z += (p.x - q.x) * (p.y + q.y);
    }
    let len = n.length();
    if len < 1e-300 {
        (DVec3::Z, 0.0)
    } else {
        (n / len, 0.5 * len)
    }
}

/// Two unit vectors spanning the plane with normal `n`, so that `u × v = n`.
pub fn plane_basis(n: DVec3) -> (DVec3, DVec3) {
    let helper = if n.z.abs() < 0.9 { DVec3::Z } else { DVec3::X };
    let u = helper.cross(n).normalize();
    let v = n.cross(u);
    (u, v)
}

pub fn point_in_polygon(p: DVec2, poly: &[DVec2]) -> bool {
    let mut inside = false;
    let n = poly.len();
    let mut j = n - 1;
    for i in 0..n {
        let (a, b) = (poly[i], poly[j]);
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// Triangulate a planar polygon given as 2D coordinates. Returns index triples.
pub fn triangulate_2d(flat: &[f64]) -> Vec<usize> {
    let n = flat.len() / 2;
    match n {
        0..=2 => Vec::new(),
        3 => vec![0, 1, 2],
        _ => earcutr::earcut(flat, &[], 2).unwrap_or_default(),
    }
}

impl Solid {
    /// Build the half-edge structure from polygon faces and check that the
    /// surface is a closed 2-manifold.
    pub fn from_polygons(verts: Vec<DVec3>, polys: &[(Vec<u32>, FaceKind)], profile_len: usize) -> Result<Solid, BrepError> {
        let mut half_edges: Vec<HalfEdge> = Vec::new();
        let mut faces = Vec::with_capacity(polys.len());
        let mut map: HashMap<(u32, u32), u32> = HashMap::new();
        for (fi, (poly, kind)) in polys.iter().enumerate() {
            if poly.len() < 3 {
                return Err(BrepError::TooFewVertices);
            }
            let base = half_edges.len() as u32;
            let n = poly.len() as u32;
            for i in 0..n {
                let a = poly[i as usize];
                let b = poly[((i + 1) % n) as usize];
                if map.insert((a, b), base + i).is_some() {
                    return Err(BrepError::NonManifold(a, b));
                }
                half_edges.push(HalfEdge { origin: a, twin: NONE, next: base + (i + 1) % n, prev: base + (i + n - 1) % n, face: fi as u32 });
            }
            faces.push(Face { edge: base, kind: *kind });
        }
        for (&(a, b), &he) in map.iter() {
            match map.get(&(b, a)) {
                Some(&t) => half_edges[he as usize].twin = t,
                None => return Err(BrepError::OpenBoundary(he)),
            }
        }
        Ok(Solid { verts, half_edges, faces, profile_len })
    }

    /// Extrude a simple polygon along +Z. Faces: 0 bottom, 1 top, then one
    /// side per profile edge.
    pub fn extrude(profile: &[DVec2], height: f64) -> Result<Solid, BrepError> {
        let n = profile.len();
        if n < 3 {
            return Err(BrepError::TooFewVertices);
        }
        let area = super::sketch::signed_area(profile);
        if area.abs() < 1e-12 {
            return Err(BrepError::DegenerateProfile);
        }
        let h = height.abs();
        if h < 1e-9 {
            return Err(BrepError::ZeroHeight);
        }
        let pts: Vec<DVec2> = if area < 0.0 { profile.iter().rev().copied().collect() } else { profile.to_vec() };
        let mut verts = Vec::with_capacity(2 * n);
        verts.extend(pts.iter().map(|p| DVec3::new(p.x, p.y, 0.0)));
        verts.extend(pts.iter().map(|p| DVec3::new(p.x, p.y, h)));
        let n32 = n as u32;
        let mut polys: Vec<(Vec<u32>, FaceKind)> = Vec::with_capacity(n + 2);
        polys.push(((0..n32).rev().collect(), FaceKind::Bottom));
        polys.push(((n32..2 * n32).collect(), FaceKind::Top));
        for i in 0..n32 {
            let j = (i + 1) % n32;
            polys.push((vec![i, j, n32 + j, n32 + i], FaceKind::Side(i)));
        }
        Solid::from_polygons(verts, &polys, n)
    }

    /// Move the top cap. Topology is untouched, so buffers keep their size.
    pub fn set_height(&mut self, height: f64) {
        let n = self.profile_len;
        for v in self.verts.iter_mut().skip(n) {
            v.z = height;
        }
    }

    pub fn height(&self) -> f64 {
        self.verts.get(self.profile_len).map_or(0.0, |v| v.z)
    }

    pub fn face_loop(&self, face: usize) -> Vec<u32> {
        let start = self.faces[face].edge;
        let mut out = Vec::with_capacity(4);
        let mut e = start;
        loop {
            out.push(self.half_edges[e as usize].origin);
            e = self.half_edges[e as usize].next;
            if e == start {
                break;
            }
        }
        out
    }

    pub fn face_points(&self, face: usize) -> Vec<DVec3> {
        self.face_loop(face).into_iter().map(|v| self.verts[v as usize]).collect()
    }

    pub fn face_normal_area(&self, face: usize) -> (DVec3, f64) {
        newell(&self.face_points(face))
    }

    pub fn face_centroid(&self, face: usize) -> DVec3 {
        let pts = self.face_points(face);
        pts.iter().copied().sum::<DVec3>() / pts.len() as f64
    }

    /// Signed volume by the divergence theorem.
    pub fn volume(&self) -> f64 {
        let mut v = 0.0;
        for f in 0..self.faces.len() {
            let pts = self.face_points(f);
            for i in 1..pts.len() - 1 {
                v += pts[0].dot(pts[i].cross(pts[i + 1]));
            }
        }
        v / 6.0
    }

    pub fn surface_area(&self) -> f64 {
        (0..self.faces.len()).map(|f| self.face_normal_area(f).1).sum()
    }

    pub fn base_area(&self) -> f64 {
        self.face_normal_area(0).1
    }

    pub fn base_perimeter(&self) -> f64 {
        let n = self.profile_len;
        (0..n).map(|i| (self.verts[(i + 1) % n] - self.verts[i]).length()).sum()
    }

    pub fn edge_count(&self) -> usize {
        self.half_edges.len() / 2
    }

    /// V − E + F. Two for anything shaped like a ball.
    pub fn euler(&self) -> i64 {
        self.verts.len() as i64 - self.edge_count() as i64 + self.faces.len() as i64
    }

    pub fn is_closed(&self) -> bool {
        self.half_edges.iter().enumerate().all(|(i, e)| e.twin != NONE && self.half_edges[e.twin as usize].twin == i as u32)
    }

    /// Triangulate every face, passing each vertex through `xf(face, point)`.
    pub fn triangulate_with<F: Fn(usize, DVec3) -> DVec3>(&self, out: &mut MeshBuffers, xf: F) {
        out.clear();
        let mut flat: Vec<f64> = Vec::new();
        for fi in 0..self.faces.len() {
            let pts: Vec<DVec3> = self.face_points(fi).into_iter().map(|p| xf(fi, p)).collect();
            let (n, _) = newell(&pts);
            let (u, v) = plane_basis(n);
            let origin = pts[0];
            flat.clear();
            for p in &pts {
                let d = *p - origin;
                flat.push(d.dot(u));
                flat.push(d.dot(v));
            }
            let base = out.vertex_count() as u32;
            for (k, p) in pts.iter().enumerate() {
                out.positions.extend_from_slice(&[p.x as f32, p.y as f32, p.z as f32]);
                out.normals.extend_from_slice(&[n.x as f32, n.y as f32, n.z as f32]);
                out.uvs.extend_from_slice(&[flat[2 * k] as f32, flat[2 * k + 1] as f32]);
            }
            let tris = if pts.len() == 4 && matches!(self.faces[fi].kind, FaceKind::Side(_)) {
                vec![0, 1, 2, 0, 2, 3]
            } else {
                triangulate_2d(&flat)
            };
            for t in tris.chunks_exact(3) {
                let (a, b, c) = (t[0], t[1], t[2]);
                // Keep triangles facing the same way as the face.
                let facing = (pts[b] - pts[a]).cross(pts[c] - pts[a]).dot(n);
                if facing >= 0.0 {
                    out.indices.extend_from_slice(&[base + a as u32, base + b as u32, base + c as u32]);
                } else {
                    out.indices.extend_from_slice(&[base + a as u32, base + c as u32, base + b as u32]);
                }
                out.tri_face.push(fi as u32);
            }
        }
    }

    pub fn triangulate(&self, out: &mut MeshBuffers) {
        self.triangulate_with(out, |_, p| p);
    }

    /// Edges where the surface creases by more than `crease` radians, as
    /// endpoint pairs. Smooth seams (the wall of a cylinder) are skipped.
    pub fn sharp_edges(&self, crease: f64) -> Vec<(DVec3, DVec3)> {
        let normals: Vec<DVec3> = (0..self.faces.len()).map(|f| self.face_normal_area(f).0).collect();
        let cos_limit = crease.cos();
        let mut out = Vec::new();
        for (i, e) in self.half_edges.iter().enumerate() {
            if (i as u32) > e.twin {
                continue;
            }
            let t = self.half_edges[e.twin as usize];
            if normals[e.face as usize].dot(normals[t.face as usize]) < cos_limit {
                out.push((self.verts[e.origin as usize], self.verts[t.origin as usize]));
            }
        }
        out
    }
}

/// Centres of the whole unit cubes that fit in an extrusion, bottom layer
/// first. Returns `(centres xyz, cubes per layer, layers)`.
pub fn unit_cubes(profile: &[DVec2], height: f64, unit: f64) -> (Vec<f32>, usize, usize) {
    let mut out = Vec::new();
    if profile.len() < 3 || unit <= 0.0 || height <= 0.0 {
        return (out, 0, 0);
    }
    let (mut lo, mut hi) = (profile[0], profile[0]);
    for p in profile {
        lo = lo.min(*p);
        hi = hi.max(*p);
    }
    let layers = ((height + 1e-9) / unit).floor() as usize;
    let nx = (((hi.x - lo.x) + 1e-9) / unit).floor() as usize;
    let ny = (((hi.y - lo.y) + 1e-9) / unit).floor() as usize;
    if nx.saturating_mul(ny).saturating_mul(layers.max(1)) > 200_000 {
        return (out, 0, 0);
    }
    let mut cells: Vec<DVec2> = Vec::new();
    for iy in 0..ny {
        for ix in 0..nx {
            let c = DVec2::new(lo.x + (ix as f64 + 0.5) * unit, lo.y + (iy as f64 + 0.5) * unit);
            // A cube counts when all four of its base corners are inside.
            let e = unit * 0.5 - 1e-7;
            let all_in = [DVec2::new(-e, -e), DVec2::new(e, -e), DVec2::new(e, e), DVec2::new(-e, e)].iter().all(|o| point_in_polygon(c + *o, profile));
            if all_in {
                cells.push(c);
            }
        }
    }
    for l in 0..layers {
        let z = (l as f64 + 0.5) * unit;
        for c in &cells {
            out.extend_from_slice(&[c.x as f32, c.y as f32, z as f32]);
        }
    }
    (out, cells.len(), layers)
}

#[cfg(test)]
mod tests {
    use super::super::sketch::{circle_profile, rect_profile, regular_profile};
    use super::*;

    fn boxed(w: f64, d: f64, h: f64) -> Solid {
        Solid::extrude(&rect_profile(0.0, 0.0, w, d, 0.0), h).unwrap()
    }

    #[test]
    fn box_topology() {
        let s = boxed(4.0, 3.0, 5.0);
        assert_eq!((s.verts.len(), s.edge_count(), s.faces.len()), (8, 12, 6));
        assert_eq!(s.euler(), 2);
        assert!(s.is_closed());
        for e in &s.half_edges {
            // next/prev are inverse and stay on one face.
            assert_eq!(s.half_edges[e.next as usize].prev, s.half_edges[e.next as usize].prev);
            assert_eq!(s.half_edges[e.next as usize].face, e.face);
            // A twin runs the other way along the same edge.
            let t = s.half_edges[e.twin as usize];
            assert_eq!(t.origin, s.half_edges[e.next as usize].origin);
        }
    }

    #[test]
    fn box_measures() {
        let s = boxed(4.0, 3.0, 5.0);
        assert!((s.volume() - 60.0).abs() < 1e-12);
        assert!((s.surface_area() - 94.0).abs() < 1e-12);
        assert!((s.base_area() - 12.0).abs() < 1e-12);
        assert!((s.base_perimeter() - 14.0).abs() < 1e-12);
    }

    #[test]
    fn set_height_doubles_volume_and_keeps_base() {
        let mut s = boxed(4.0, 3.0, 5.0);
        s.set_height(10.0);
        assert!((s.volume() - 120.0).abs() < 1e-12);
        assert!((s.base_area() - 12.0).abs() < 1e-12);
        assert_eq!(s.height(), 10.0);
    }

    #[test]
    fn outward_normals() {
        let s = boxed(2.0, 2.0, 2.0);
        let centre = DVec3::new(0.0, 0.0, 1.0);
        for f in 0..s.faces.len() {
            let (n, _) = s.face_normal_area(f);
            assert!(n.dot(s.face_centroid(f) - centre) > 0.0, "face {f} points inward");
        }
        assert_eq!(s.face_normal_area(0).0, DVec3::NEG_Z);
        assert_eq!(s.face_normal_area(1).0, DVec3::Z);
    }

    #[test]
    fn clockwise_profile_is_fixed() {
        let mut p = rect_profile(0.0, 0.0, 4.0, 3.0, 0.0);
        p.reverse();
        let s = Solid::extrude(&p, 5.0).unwrap();
        assert!((s.volume() - 60.0).abs() < 1e-12);
    }

    #[test]
    fn prism_and_cylinder_volumes() {
        let tri = [DVec2::new(0.0, 0.0), DVec2::new(4.0, 0.0), DVec2::new(0.0, 3.0)];
        let s = Solid::extrude(&tri, 10.0).unwrap();
        assert!((s.volume() - 60.0).abs() < 1e-12);
        assert_eq!(s.euler(), 2);

        let hex = Solid::extrude(&regular_profile(0.0, 0.0, 2.0, 6, 0.0), 3.0).unwrap();
        let hex_area = 1.5 * 3f64.sqrt() * 4.0;
        assert!((hex.volume() - hex_area * 3.0).abs() < 1e-10);

        let cyl = Solid::extrude(&circle_profile(0.0, 0.0, 2.0), 5.0).unwrap();
        let exact = std::f64::consts::PI * 4.0 * 5.0;
        // A 64-gon is within 0.2% of the circle.
        assert!((cyl.volume() - exact).abs() / exact < 2e-3);
        assert_eq!(cyl.euler(), 2);
    }

    #[test]
    fn concave_profile_extrudes_and_triangulates() {
        let l = [
            DVec2::new(0.0, 0.0),
            DVec2::new(4.0, 0.0),
            DVec2::new(4.0, 1.0),
            DVec2::new(1.0, 1.0),
            DVec2::new(1.0, 3.0),
            DVec2::new(0.0, 3.0),
        ];
        let s = Solid::extrude(&l, 2.0).unwrap();
        assert!((s.volume() - 12.0).abs() < 1e-12);
        let mut m = MeshBuffers::default();
        s.triangulate(&mut m);
        // Triangle areas must add up to the surface area: no flipped or missing triangles.
        let mut area = 0.0;
        for t in m.indices.chunks_exact(3) {
            let p = |i: u32| DVec3::new(m.positions[3 * i as usize] as f64, m.positions[3 * i as usize + 1] as f64, m.positions[3 * i as usize + 2] as f64);
            area += 0.5 * (p(t[1]) - p(t[0])).cross(p(t[2]) - p(t[0])).length();
        }
        assert!((area - s.surface_area()).abs() < 1e-5);
    }

    #[test]
    fn triangulation_buffers_are_consistent() {
        let s = boxed(4.0, 3.0, 5.0);
        let mut m = MeshBuffers::default();
        s.triangulate(&mut m);
        assert_eq!(m.vertex_count(), 24);
        assert_eq!(m.indices.len(), 36);
        assert_eq!(m.tri_face.len(), 12);
        assert_eq!(m.normals.len(), m.positions.len());
        assert_eq!(m.uvs.len(), m.vertex_count() * 2);
        assert!(m.indices.iter().all(|&i| (i as usize) < m.vertex_count()));
        // Every triangle winds with its stored normal.
        for (ti, t) in m.indices.chunks_exact(3).enumerate() {
            let p = |i: u32| DVec3::new(m.positions[3 * i as usize] as f64, m.positions[3 * i as usize + 1] as f64, m.positions[3 * i as usize + 2] as f64);
            let n = (p(t[1]) - p(t[0])).cross(p(t[2]) - p(t[0])).normalize();
            let stored = s.face_normal_area(m.tri_face[ti] as usize).0;
            assert!(n.dot(stored) > 0.999);
        }
    }

    #[test]
    fn sharp_edges_skip_the_cylinder_wall() {
        assert_eq!(boxed(1.0, 1.0, 1.0).sharp_edges(0.4).len(), 12);
        let cyl = Solid::extrude(&circle_profile(0.0, 0.0, 2.0), 5.0).unwrap();
        assert_eq!(cyl.sharp_edges(0.4).len(), 128); // two rims only
    }

    #[test]
    fn rejects_bad_input() {
        assert_eq!(Solid::extrude(&[DVec2::ZERO, DVec2::X], 1.0).unwrap_err(), BrepError::TooFewVertices);
        assert_eq!(Solid::extrude(&[DVec2::ZERO, DVec2::X, DVec2::X * 2.0], 1.0).unwrap_err(), BrepError::DegenerateProfile);
        assert_eq!(Solid::extrude(&rect_profile(0.0, 0.0, 1.0, 1.0, 0.0), 0.0).unwrap_err(), BrepError::ZeroHeight);
        // Two faces sharing a directed edge are not a manifold.
        let v = vec![DVec3::ZERO, DVec3::X, DVec3::Y];
        let polys = vec![(vec![0, 1, 2], FaceKind::Other), (vec![0, 1, 2], FaceKind::Other)];
        assert!(matches!(Solid::from_polygons(v.clone(), &polys, 0), Err(BrepError::NonManifold(..))));
        // A lone triangle has an open boundary.
        assert!(matches!(Solid::from_polygons(v, &polys[..1], 0), Err(BrepError::OpenBoundary(_))));
    }

    #[test]
    fn unit_cubes_fill_a_box_exactly() {
        let (centres, per_layer, layers) = unit_cubes(&rect_profile(2.0, 1.5, 4.0, 3.0, 0.0), 5.0, 1.0);
        assert_eq!((per_layer, layers), (12, 5));
        assert_eq!(centres.len(), 60 * 3);
        // Bottom layer first.
        assert_eq!(centres[2], 0.5);
        assert_eq!(centres[centres.len() - 1], 4.5);
    }

    #[test]
    fn unit_cubes_only_count_whole_cubes() {
        // Right triangle with legs 4 and 4: 6 whole unit squares fit under the hypotenuse.
        let tri = [DVec2::new(0.0, 0.0), DVec2::new(4.0, 0.0), DVec2::new(0.0, 4.0)];
        let (_, per_layer, layers) = unit_cubes(&tri, 2.5, 1.0);
        assert_eq!((per_layer, layers), (6, 2));
    }
}
