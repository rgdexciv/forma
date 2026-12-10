//! Plane-solid intersection: the cross-section polygon with its area and
//! perimeter, for any plane and any closed solid.

use super::brep::{plane_basis, triangulate_2d, MeshBuffers, Solid};
use glam::DVec3;
use std::collections::HashMap;

#[derive(Debug, Clone, Default)]
pub struct CrossSection {
    pub loops: Vec<Vec<DVec3>>,
    pub area: f64,
    pub perimeter: f64,
    pub centroid: DVec3,
}

fn key(p: DVec3) -> (i64, i64, i64) {
    const Q: f64 = 1e6;
    ((p.x * Q).round() as i64, (p.y * Q).round() as i64, (p.z * Q).round() as i64)
}

pub fn slice(solid: &Solid, point: DVec3, normal: DVec3) -> CrossSection {
    let n = normal.normalize_or_zero();
    if n == DVec3::ZERO {
        return CrossSection::default();
    }
    // Signed distance per vertex. A vertex on the plane (within tolerance)
    // counts as above it, so every face agrees and the loop stays closed.
    // Crossings still interpolate with the true distances, so a cut through
    // a vertex lands exactly on it.
    let dist: Vec<f64> = solid.verts.iter().map(|v| (*v - point).dot(n)).collect();
    let above: Vec<bool> = dist.iter().map(|d| *d > -1e-9).collect();

    let mut segments: Vec<(DVec3, DVec3)> = Vec::new();
    for f in 0..solid.faces.len() {
        let lp = solid.face_loop(f);
        let mut hits: Vec<DVec3> = Vec::new();
        for i in 0..lp.len() {
            let a = lp[i] as usize;
            let b = lp[(i + 1) % lp.len()] as usize;
            let (da, db) = (dist[a], dist[b]);
            if above[a] != above[b] {
                let t = if (da - db).abs() < 1e-300 { 0.0 } else { (da / (da - db)).clamp(0.0, 1.0) };
                hits.push(solid.verts[a] + (solid.verts[b] - solid.verts[a]) * t);
            }
        }
        if hits.len() < 2 {
            continue;
        }
        if hits.len() > 2 {
            // A concave face is cut in several pieces: pair the crossings in
            // order along the cut line.
            let fnorm = solid.face_normal_area(f).0;
            let dir = fnorm.cross(n);
            hits.sort_by(|p, q| p.dot(dir).total_cmp(&q.dot(dir)));
        }
        for pair in hits.chunks_exact(2) {
            if (pair[0] - pair[1]).length_squared() > 1e-18 {
                segments.push((pair[0], pair[1]));
            }
        }
    }

    // Chain segments end to end.
    let mut ends: HashMap<(i64, i64, i64), Vec<(usize, bool)>> = HashMap::new();
    for (i, (a, b)) in segments.iter().enumerate() {
        ends.entry(key(*a)).or_default().push((i, false));
        ends.entry(key(*b)).or_default().push((i, true));
    }
    let mut used = vec![false; segments.len()];
    let mut loops: Vec<Vec<DVec3>> = Vec::new();
    for start in 0..segments.len() {
        if used[start] {
            continue;
        }
        used[start] = true;
        let mut lp = vec![segments[start].0];
        let mut cur = segments[start].1;
        loop {
            lp.push(cur);
            let next = ends.get(&key(cur)).and_then(|v| v.iter().find(|(i, _)| !used[*i]).copied());
            match next {
                Some((i, at_end)) => {
                    used[i] = true;
                    cur = if at_end { segments[i].0 } else { segments[i].1 };
                }
                None => break,
            }
        }
        if lp.len() > 2 && key(lp[0]) == key(*lp.last().unwrap()) {
            lp.pop();
        }
        if lp.len() >= 3 {
            loops.push(lp);
        }
    }

    let (u, v) = plane_basis(n);
    let mut area = 0.0;
    let mut perimeter = 0.0;
    let mut weighted = DVec3::ZERO;
    for lp in loops.iter_mut() {
        let m = lp.len();
        let mut a2 = 0.0;
        for i in 0..m {
            let p = lp[i] - point;
            let q = lp[(i + 1) % m] - point;
            a2 += p.dot(u) * q.dot(v) - q.dot(u) * p.dot(v);
            perimeter += (lp[(i + 1) % m] - lp[i]).length();
        }
        if a2 < 0.0 {
            lp.reverse();
        }
        let a = 0.5 * a2.abs();
        area += a;
        weighted += lp.iter().copied().sum::<DVec3>() / m as f64 * a;
    }
    let centroid = if area > 0.0 { weighted / area } else { point };
    CrossSection { loops, area, perimeter, centroid }
}

/// Fill triangles for the section, lifted slightly along the normal so they
/// do not fight the faces they touch.
pub fn fill(section: &CrossSection, normal: DVec3, out: &mut MeshBuffers) {
    out.clear();
    let n = normal.normalize_or_zero();
    let (u, v) = plane_basis(n);
    for lp in &section.loops {
        let origin = lp[0];
        let mut flat = Vec::with_capacity(lp.len() * 2);
        for p in lp {
            let d = *p - origin;
            flat.push(d.dot(u));
            flat.push(d.dot(v));
        }
        let base = out.vertex_count() as u32;
        for (k, p) in lp.iter().enumerate() {
            out.positions.extend_from_slice(&[p.x as f32, p.y as f32, p.z as f32]);
            out.normals.extend_from_slice(&[n.x as f32, n.y as f32, n.z as f32]);
            out.uvs.extend_from_slice(&[flat[2 * k] as f32, flat[2 * k + 1] as f32]);
        }
        for t in triangulate_2d(&flat).chunks_exact(3) {
            out.indices.extend_from_slice(&[base + t[0] as u32, base + t[1] as u32, base + t[2] as u32]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::sketch::{circle_profile, rect_profile};
    use super::*;
    use glam::DVec2;

    #[test]
    fn level_cut_of_a_box_is_its_base() {
        let s = Solid::extrude(&rect_profile(0.0, 0.0, 4.0, 3.0, 0.0), 5.0).unwrap();
        let c = slice(&s, DVec3::new(0.0, 0.0, 2.0), DVec3::Z);
        assert_eq!(c.loops.len(), 1);
        assert_eq!(c.loops[0].len(), 4);
        assert!((c.area - 12.0).abs() < 1e-9);
        assert!((c.perimeter - 14.0).abs() < 1e-9);
        assert!((c.centroid - DVec3::new(0.0, 0.0, 2.0)).length() < 1e-9);
    }

    #[test]
    fn tilted_cut_of_a_cube_is_a_longer_rectangle() {
        let s = Solid::extrude(&rect_profile(0.0, 0.0, 2.0, 2.0, 0.0), 2.0).unwrap();
        let c = slice(&s, DVec3::new(0.0, 0.0, 1.0), DVec3::new(1.0, 0.0, 1.0));
        // 2 wide by 2*sqrt(2) along the diagonal.
        assert!((c.area - 4.0 * 2f64.sqrt()).abs() < 1e-9, "{}", c.area);
        assert!((c.perimeter - (4.0 + 4.0 * 2f64.sqrt())).abs() < 1e-9);
    }

    #[test]
    fn corner_cut_of_a_cube_is_a_triangle_and_hexagon() {
        let s = Solid::extrude(&rect_profile(1.0, 1.0, 2.0, 2.0, 0.0), 2.0).unwrap();
        let n = DVec3::new(1.0, 1.0, 1.0);
        // Near the origin corner: an equilateral triangle with side sqrt(2).
        let c = slice(&s, DVec3::new(1.0, 0.0, 0.0), n);
        assert_eq!(c.loops[0].len(), 3);
        assert!((c.area - 3f64.sqrt() / 2.0).abs() < 1e-9);
        // Through the centre: a regular hexagon with side sqrt(2).
        let c = slice(&s, DVec3::new(1.0, 1.0, 1.0), n);
        assert_eq!(c.loops[0].len(), 6);
        assert!((c.area - 3.0 * 3f64.sqrt()).abs() < 1e-9);
    }

    #[test]
    fn cut_through_vertices_and_faces_stays_closed() {
        let s = Solid::extrude(&rect_profile(0.0, 0.0, 4.0, 3.0, 0.0), 5.0).unwrap();
        // Exactly on the top face.
        let c = slice(&s, DVec3::new(0.0, 0.0, 5.0), DVec3::Z);
        assert!((c.area - 12.0).abs() < 1e-6);
        // Diagonal plane through four vertices.
        let c = slice(&s, DVec3::new(-2.0, -1.5, 0.0), DVec3::new(3.0, -4.0, 0.0));
        assert_eq!(c.loops.len(), 1);
        assert!((c.area - 25.0).abs() < 1e-5, "{}", c.area);
    }

    #[test]
    fn plane_that_misses_gives_nothing() {
        let s = Solid::extrude(&rect_profile(0.0, 0.0, 4.0, 3.0, 0.0), 5.0).unwrap();
        let c = slice(&s, DVec3::new(0.0, 0.0, 9.0), DVec3::Z);
        assert!(c.loops.is_empty());
        assert_eq!(c.area, 0.0);
        assert!(slice(&s, DVec3::ZERO, DVec3::ZERO).loops.is_empty());
    }

    #[test]
    fn concave_solid_cut_into_two_pieces() {
        // U-shaped channel cut across its arms gives two separate rectangles.
        let u = [
            DVec2::new(0.0, 0.0),
            DVec2::new(5.0, 0.0),
            DVec2::new(5.0, 3.0),
            DVec2::new(4.0, 3.0),
            DVec2::new(4.0, 1.0),
            DVec2::new(1.0, 1.0),
            DVec2::new(1.0, 3.0),
            DVec2::new(0.0, 3.0),
        ];
        let s = Solid::extrude(&u, 2.0).unwrap();
        let c = slice(&s, DVec3::new(0.0, 2.0, 0.0), DVec3::Y);
        assert_eq!(c.loops.len(), 2);
        assert!((c.area - 4.0).abs() < 1e-9); // two 1 x 2 rectangles
        let mut m = MeshBuffers::default();
        fill(&c, DVec3::Y, &mut m);
        assert_eq!(m.indices.len(), 12);
    }

    #[test]
    fn vertical_cut_of_a_cylinder_is_a_rectangle() {
        let s = Solid::extrude(&circle_profile(0.0, 0.0, 2.0), 5.0).unwrap();
        let c = slice(&s, DVec3::ZERO, DVec3::Y);
        assert!((c.area - 20.0).abs() < 1e-6);
        let level = slice(&s, DVec3::new(0.0, 0.0, 1.0), DVec3::Z);
        assert!((level.area - std::f64::consts::PI * 4.0).abs() / (std::f64::consts::PI * 4.0) < 2e-3);
    }
}
