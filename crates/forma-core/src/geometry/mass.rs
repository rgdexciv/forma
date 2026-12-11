//! Mass properties of a closed, outward-facing triangle surface by the
//! divergence theorem. Each triangle and a reference point span a signed
//! tetrahedron whose volume, first and second moments have closed forms;
//! summed over the whole surface they give the solid's volume, centroid and
//! inertia tensor exactly. For a polyhedron the answer is exact; for a curved
//! shape it is exact for the mesh that is drawn.
//!
//! Everything is per unit density: multiply mass and inertia by the density.

use glam::DVec3;
use nalgebra::{Matrix3, SymmetricEigen};
use serde::Serialize;

/// Running sums over the triangles.
#[derive(Debug, Clone)]
pub struct Moments {
    /// Point the tetrahedra are taken from: the middle of the bounds, which
    /// keeps the sums small and their rounding low.
    origin: DVec3,
    volume: f64,
    first: DVec3,
    /// `∫ xᵢ xⱼ dV`, about `origin`.
    second: [[f64; 3]; 3],
    area: f64,
    lo: DVec3,
    hi: DVec3,
    triangles: usize,
}

impl Moments {
    pub fn new(origin: DVec3) -> Moments {
        Moments {
            origin,
            volume: 0.0,
            first: DVec3::ZERO,
            second: [[0.0; 3]; 3],
            area: 0.0,
            lo: DVec3::splat(f64::INFINITY),
            hi: DVec3::splat(f64::NEG_INFINITY),
            triangles: 0,
        }
    }

    /// Add one triangle, counter-clockwise seen from outside.
    pub fn add(&mut self, a: DVec3, b: DVec3, c: DVec3) {
        for p in [a, b, c] {
            self.lo = self.lo.min(p);
            self.hi = self.hi.max(p);
        }
        self.area += 0.5 * (b - a).cross(c - a).length();
        self.triangles += 1;
        let (a, b, c) = (a - self.origin, b - self.origin, c - self.origin);
        let det = a.dot(b.cross(c));
        let s = a + b + c;
        // Tetrahedron (0, a, b, c): V = det/6, ∫x dV = V (a+b+c)/4,
        // ∫xᵢxⱼ dV = V/20 (Σ pᵢpⱼ over the corners + sᵢsⱼ).
        self.volume += det / 6.0;
        self.first += s * (det / 24.0);
        let k = det / 120.0;
        for i in 0..3 {
            for j in i..3 {
                let v = k * (a[i] * a[j] + b[i] * b[j] + c[i] * c[j] + s[i] * s[j]);
                self.second[i][j] += v;
                if i != j {
                    self.second[j][i] += v;
                }
            }
        }
    }

    pub fn finish(&self) -> MassProps {
        let mut out = MassProps { triangles: self.triangles, area: self.area, ..Default::default() };
        if self.triangles > 0 {
            out.bounds = [self.lo.x, self.lo.y, self.lo.z, self.hi.x, self.hi.y, self.hi.z];
        }
        // A surface facing inward gives everything with the opposite sign.
        let sign = if self.volume < 0.0 { -1.0 } else { 1.0 };
        let v = self.volume * sign;
        let size = (self.hi - self.lo).max_element().max(0.0);
        if !(v > 1e-12 * size.powi(3).max(1e-300)) || !v.is_finite() {
            return out;
        }
        let c = self.first * (sign / v);
        // Second moments about the centroid: S − V c cᵀ.
        let mut sc = [[0.0; 3]; 3];
        for i in 0..3 {
            for j in 0..3 {
                sc[i][j] = self.second[i][j] * sign - v * c[i] * c[j];
            }
        }
        let tr = sc[0][0] + sc[1][1] + sc[2][2];
        let mut inertia = [0.0; 9];
        for i in 0..3 {
            for j in 0..3 {
                inertia[i * 3 + j] = if i == j { tr - sc[i][j] } else { -sc[i][j] };
            }
        }
        // Round-off below the size of the numbers is zero.
        let scale = inertia.iter().fold(0.0f64, |m, x| m.max(x.abs()));
        for x in inertia.iter_mut() {
            if x.abs() < scale * 1e-12 {
                *x = 0.0;
            }
        }
        let m = Matrix3::from_row_slice(&inertia);
        let eig = SymmetricEigen::new(m);
        let mut order: Vec<usize> = (0..3).collect();
        order.sort_by(|&p, &q| eig.eigenvalues[p].total_cmp(&eig.eigenvalues[q]));
        let mut principal = [0.0; 3];
        let mut axes = [[0.0; 3]; 3];
        for (k, &i) in order.iter().enumerate() {
            let col = eig.eigenvectors.column(i);
            let mut a = DVec3::new(col[0], col[1], col[2]).normalize_or(DVec3::X);
            // The larger component points the positive way, so the same body always reads the same.
            let big = if a.x.abs() >= a.y.abs() && a.x.abs() >= a.z.abs() { a.x } else if a.y.abs() >= a.z.abs() { a.y } else { a.z };
            if big < 0.0 {
                a = -a;
            }
            for x in [&mut a.x, &mut a.y, &mut a.z] {
                if x.abs() < 1e-12 {
                    *x = 0.0;
                }
            }
            principal[k] = eig.eigenvalues[i].max(0.0);
            axes[k] = [a.x, a.y, a.z];
        }
        let o = self.origin + c;
        out.ok = true;
        out.volume = v;
        out.centroid = [o.x, o.y, o.z];
        out.inertia = inertia;
        out.principal = principal;
        out.axes = axes;
        out.gyration = principal.map(|i| (i / v).sqrt());
        out
    }
}

/// The answer, per unit density: mass equals volume.
#[derive(Debug, Clone, Default, Serialize)]
pub struct MassProps {
    pub ok: bool,
    pub volume: f64,
    pub area: f64,
    pub centroid: [f64; 3],
    /// Inertia tensor about the centroid, row-major: `Ixx −Ixy −Ixz / …`.
    pub inertia: [f64; 9],
    /// Principal moments, smallest first.
    pub principal: [f64; 3],
    /// Unit axis of each principal moment.
    pub axes: [[f64; 3]; 3],
    /// Radius of gyration about each principal axis.
    pub gyration: [f64; 3],
    /// Axis-aligned bounds: min xyz, then max xyz.
    pub bounds: [f64; 6],
    pub triangles: usize,
}

fn middle(pts: impl Iterator<Item = DVec3>) -> DVec3 {
    let mut lo = DVec3::splat(f64::INFINITY);
    let mut hi = DVec3::splat(f64::NEG_INFINITY);
    for p in pts {
        lo = lo.min(p);
        hi = hi.max(p);
    }
    if lo.x.is_finite() {
        (lo + hi) * 0.5
    } else {
        DVec3::ZERO
    }
}

/// Mass properties of an indexed triangle mesh.
pub fn of_mesh(pos: &[DVec3], tris: &[[u32; 3]]) -> MassProps {
    let mut m = Moments::new(middle(pos.iter().copied()));
    for t in tris {
        let [a, b, c] = t.map(|i| pos[i as usize]);
        m.add(a, b, c);
    }
    m.finish()
}

/// Mass properties of a solid given as planar polygon faces, each fanned
/// from its first corner (exact for any simple polygon, convex or not).
pub fn of_polygons<'a>(faces: impl Iterator<Item = &'a [DVec3]> + Clone) -> MassProps {
    let mut m = Moments::new(middle(faces.clone().flat_map(|f| f.iter().copied())));
    for f in faces {
        for i in 1..f.len().saturating_sub(1) {
            m.add(f[0], f[i], f[i + 1]);
        }
    }
    m.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::DQuat;

    /// Twelve outward triangles of the box from `lo` to `hi`.
    fn box_mesh(lo: DVec3, hi: DVec3) -> (Vec<DVec3>, Vec<[u32; 3]>) {
        let p = |i: u32| DVec3::new(if i & 1 == 0 { lo.x } else { hi.x }, if i & 2 == 0 { lo.y } else { hi.y }, if i & 4 == 0 { lo.z } else { hi.z });
        let pos: Vec<DVec3> = (0..8).map(p).collect();
        // Quads counter-clockwise from outside.
        let quads = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]];
        let tris = quads.iter().flat_map(|q| [[q[0], q[1], q[2]], [q[0], q[2], q[3]]]).collect();
        (pos, tris)
    }

    fn close(a: f64, b: f64, tol: f64) -> bool {
        (a - b).abs() <= tol * (1.0 + b.abs())
    }

    #[test]
    fn unit_cube_about_its_centre() {
        let (pos, tris) = box_mesh(DVec3::ZERO, DVec3::ONE);
        let m = of_mesh(&pos, &tris);
        assert!(m.ok);
        assert!(close(m.volume, 1.0, 1e-12));
        assert!(close(m.area, 6.0, 1e-12));
        for i in 0..3 {
            assert!(close(m.centroid[i], 0.5, 1e-12));
            // Unit mass: a²/6 about each axis through the centre.
            assert!(close(m.principal[i], 1.0 / 6.0, 1e-12), "{:?}", m.principal);
            assert!(close(m.gyration[i], (1.0f64 / 6.0).sqrt(), 1e-12));
        }
        for (k, x) in m.inertia.iter().enumerate() {
            let want = if k % 4 == 0 { 1.0 / 6.0 } else { 0.0 };
            assert!((x - want).abs() < 1e-12, "{:?}", m.inertia);
        }
        assert_eq!(m.bounds, [0.0, 0.0, 0.0, 1.0, 1.0, 1.0]);
    }

    #[test]
    fn cuboid_moments() {
        let (a, b, c) = (4.0, 3.0, 5.0);
        let (pos, tris) = box_mesh(DVec3::new(-2.0, -1.5, 0.0), DVec3::new(2.0, 1.5, 5.0));
        let m = of_mesh(&pos, &tris);
        let mass = a * b * c;
        assert!(close(m.volume, mass, 1e-12));
        assert!(close(m.centroid[2], 2.5, 1e-12));
        assert!(close(m.inertia[0], mass * (b * b + c * c) / 12.0, 1e-12));
        assert!(close(m.inertia[4], mass * (a * a + c * c) / 12.0, 1e-12));
        assert!(close(m.inertia[8], mass * (a * a + b * b) / 12.0, 1e-12));
        assert!(m.inertia[1].abs() < 1e-9 && m.inertia[5].abs() < 1e-9);
        // Smallest first: about the long side (z), largest about y.
        assert!(close(m.principal[0], mass * (a * a + b * b) / 12.0, 1e-12));
        assert!(close(m.principal[2], mass * (a * a + c * c) / 12.0, 1e-12));
        assert!((DVec3::from(m.axes[0]).dot(DVec3::Z).abs() - 1.0).abs() < 1e-9);
    }

    #[test]
    fn moved_and_turned_box_keeps_its_principal_moments() {
        let (pos, tris) = box_mesh(DVec3::new(-1.0, -2.0, -3.0), DVec3::new(1.0, 2.0, 3.0));
        let q = DQuat::from_axis_angle(DVec3::new(1.0, 2.0, 0.5).normalize(), 0.7);
        let t = DVec3::new(10.0, -4.0, 7.5);
        let moved: Vec<DVec3> = pos.iter().map(|p| q * *p + t).collect();
        let m = of_mesh(&moved, &tris);
        let (a, b, c) = (2.0, 4.0, 6.0);
        let mass = a * b * c;
        assert!(close(m.volume, mass, 1e-12));
        for i in 0..3 {
            assert!(close(m.centroid[i], t[i], 1e-12), "{:?}", m.centroid);
        }
        let want = [mass * (a * a + b * b) / 12.0, mass * (a * a + c * c) / 12.0, mass * (b * b + c * c) / 12.0];
        for i in 0..3 {
            assert!(close(m.principal[i], want[i], 1e-10), "{:?} {:?}", m.principal, want);
        }
        // The axis of the smallest moment is the box's long side, turned.
        let long = q * DVec3::Z;
        assert!((DVec3::from(m.axes[0]).dot(long).abs() - 1.0).abs() < 1e-9);
        // The tensor itself is no longer diagonal.
        assert!(m.inertia[1].abs() > 1.0);
    }

    #[test]
    fn inward_surface_reads_the_same() {
        let (pos, mut tris) = box_mesh(DVec3::ZERO, DVec3::new(2.0, 1.0, 1.0));
        for t in &mut tris {
            t.swap(1, 2);
        }
        let m = of_mesh(&pos, &tris);
        assert!(close(m.volume, 2.0, 1e-12));
        assert!(close(m.centroid[0], 1.0, 1e-12));
        assert!(m.principal.iter().all(|&p| p > 0.0));
    }

    #[test]
    fn sphere_mesh_converges_to_two_fifths() {
        let r = 1.5;
        let mut last = f64::INFINITY;
        for n in [16usize, 48, 160] {
            let (mut pos, mut tris) = (Vec::new(), Vec::new());
            let rings = n;
            let segs = 2 * n;
            pos.push(DVec3::new(0.0, 0.0, r));
            for i in 1..rings {
                let th = std::f64::consts::PI * i as f64 / rings as f64;
                for j in 0..segs {
                    let ph = std::f64::consts::TAU * j as f64 / segs as f64;
                    pos.push(DVec3::new(r * th.sin() * ph.cos(), r * th.sin() * ph.sin(), r * th.cos()));
                }
            }
            pos.push(DVec3::new(0.0, 0.0, -r));
            let south = (pos.len() - 1) as u32;
            let at = |i: usize, j: usize| (1 + (i - 1) * segs + j % segs) as u32;
            for j in 0..segs {
                tris.push([0, at(1, j), at(1, j + 1)]);
                tris.push([south, at(rings - 1, j + 1), at(rings - 1, j)]);
            }
            for i in 1..rings - 1 {
                for j in 0..segs {
                    tris.push([at(i, j), at(i + 1, j), at(i + 1, j + 1)]);
                    tris.push([at(i, j), at(i + 1, j + 1), at(i, j + 1)]);
                }
            }
            let m = of_mesh(&pos, &tris);
            assert!(m.ok);
            // Per unit mass: I / m = 2/5 r².
            let ratio = m.principal[0] / m.volume / (0.4 * r * r);
            let err = (ratio - 1.0).abs();
            assert!(err < last, "{n}: {err} after {last}");
            last = err;
            assert!(m.centroid.iter().all(|c| c.abs() < 1e-9));
            assert!((m.principal[2] - m.principal[0]).abs() / m.principal[0] < 0.02);
        }
        assert!(last < 1e-3, "{last}");
    }

    #[test]
    fn concave_polygon_faces_fan_exactly() {
        // An L-shaped prism: profile area 3, height 2.
        let l = [DVec3::new(0.0, 0.0, 0.0), DVec3::new(2.0, 0.0, 0.0), DVec3::new(2.0, 1.0, 0.0), DVec3::new(1.0, 1.0, 0.0), DVec3::new(1.0, 2.0, 0.0), DVec3::new(0.0, 2.0, 0.0)];
        let h = DVec3::new(0.0, 0.0, 2.0);
        let mut faces: Vec<Vec<DVec3>> = vec![l.iter().rev().copied().collect(), l.iter().map(|p| *p + h).collect()];
        for i in 0..l.len() {
            let j = (i + 1) % l.len();
            faces.push(vec![l[i], l[j], l[j] + h, l[i] + h]);
        }
        let m = of_polygons(faces.iter().map(|f| f.as_slice()));
        assert!(close(m.volume, 6.0, 1e-12));
        // A 2 × 1 bar and a 1 × 1 square: x = y = (2 · 1 + 1 · 0.5) / 3.
        assert!(close(m.centroid[0], 5.0 / 6.0, 1e-12) && close(m.centroid[1], 5.0 / 6.0, 1e-12) && close(m.centroid[2], 1.0, 1e-12));
    }
}
