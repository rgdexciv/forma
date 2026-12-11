//! A plane through a closed triangle mesh: the section's outline, its filled
//! region (holes and all) and its properties as a plane figure: area,
//! perimeter, centroid and second moments of area.
//!
//! Each triangle the plane crosses gives one segment, turned so the solid
//! lies on its left (seen along the plane's normal). Chained end to end, outer
//! outlines run counter-clockwise and holes clockwise, so the shoelace sums
//! count a hole as negative area without being told which is which.

use super::brep::{plane_basis, point_in_polygon, MeshBuffers};
use glam::{DVec2, DVec3};
use serde::Serialize;
use std::collections::HashMap;

#[derive(Debug, Clone, Default)]
pub struct MeshSection {
    /// Closed outlines: outer ones counter-clockwise about the normal, holes clockwise.
    pub loops: Vec<Vec<DVec3>>,
    /// Chains that did not close (a mesh that is not closed where the plane meets it).
    pub open: Vec<Vec<DVec3>>,
    pub props: SectionProps,
}

/// The cut as a plane figure, in the basis `u`, `v` of the plane (`u × v = n`).
#[derive(Debug, Clone, Default, Serialize)]
pub struct SectionProps {
    pub area: f64,
    pub perimeter: f64,
    pub loops: usize,
    pub holes: usize,
    pub open: usize,
    pub centroid: [f64; 3],
    /// Second moments of area about the centroid: about the u axis, the v axis, and the product.
    pub iu: f64,
    pub iv: f64,
    pub iuv: f64,
    /// Principal second moments, larger first, and the angle of the first from u, radians.
    pub i1: f64,
    pub i2: f64,
    pub angle: f64,
    pub u: [f64; 3],
    pub v: [f64; 3],
}

/// Cut `pos`/`tris` with the plane through `point` with normal `normal`.
pub fn cut(pos: &[DVec3], tris: &[[u32; 3]], point: DVec3, normal: DVec3) -> MeshSection {
    let n = normal.normalize_or_zero();
    if n == DVec3::ZERO || pos.is_empty() {
        return MeshSection::default();
    }
    let (mut lo, mut hi) = (pos[0], pos[0]);
    for p in pos {
        lo = lo.min(*p);
        hi = hi.max(*p);
    }
    let size = (hi - lo).max_element().max(1e-9);
    let eps = size * 1e-12;
    // Points closer than this are one point.
    let grain = size * 1e-9;
    let key = |p: DVec3| ((p.x / grain).round() as i64, (p.y / grain).round() as i64, (p.z / grain).round() as i64);

    // A vertex on the plane counts as above it, so every triangle agrees and
    // the outline stays closed through it.
    let dist: Vec<f64> = pos.iter().map(|p| (*p - point).dot(n)).collect();
    let above = |d: f64| d > -eps;
    // Where the edge pq crosses: always worked out from the same end, so two
    // triangles sharing the edge find the very same point.
    let cross = |p: DVec3, dp: f64, q: DVec3, dq: f64| {
        let (p, dp, q, dq) = if (p.x, p.y, p.z) <= (q.x, q.y, q.z) { (p, dp, q, dq) } else { (q, dq, p, dp) };
        let t = if (dp - dq).abs() < 1e-300 { 0.0 } else { (dp / (dp - dq)).clamp(0.0, 1.0) };
        p + (q - p) * t
    };

    let mut segs: Vec<(DVec3, DVec3)> = Vec::new();
    for t in tris {
        let ix = t.map(|i| i as usize);
        let up = ix.map(|i| above(dist[i]));
        if up[0] == up[1] && up[1] == up[2] {
            continue;
        }
        let mut hits = [DVec3::ZERO; 2];
        let mut k = 0;
        for e in 0..3 {
            let (a, b) = (ix[e], ix[(e + 1) % 3]);
            if up[e] != up[(e + 1) % 3] && k < 2 {
                hits[k] = cross(pos[a], dist[a], pos[b], dist[b]);
                k += 1;
            }
        }
        if k < 2 || (hits[0] - hits[1]).length_squared() <= grain * grain {
            continue;
        }
        let face = (pos[ix[1]] - pos[ix[0]]).cross(pos[ix[2]] - pos[ix[0]]);
        // Solid on the left: run along n × (outward normal).
        let (a, b) = if (hits[1] - hits[0]).dot(n.cross(face)) >= 0.0 { (hits[0], hits[1]) } else { (hits[1], hits[0]) };
        segs.push((a, b));
    }

    // Chain head to tail; fall back to a reversed segment where the mesh's
    // facing is not consistent.
    let mut starts: HashMap<(i64, i64, i64), Vec<usize>> = HashMap::new();
    let mut ends: HashMap<(i64, i64, i64), Vec<usize>> = HashMap::new();
    for (i, (a, b)) in segs.iter().enumerate() {
        starts.entry(key(*a)).or_default().push(i);
        ends.entry(key(*b)).or_default().push(i);
    }
    let mut used = vec![false; segs.len()];
    let mut out = MeshSection::default();
    for first in 0..segs.len() {
        if used[first] {
            continue;
        }
        used[first] = true;
        let head = key(segs[first].0);
        let mut chain = vec![segs[first].0];
        let mut cur = segs[first].1;
        let mut closed = false;
        loop {
            if key(cur) == head {
                closed = true;
                break;
            }
            chain.push(cur);
            let k = key(cur);
            let fwd = starts.get(&k).and_then(|v| v.iter().copied().find(|&i| !used[i]));
            match fwd {
                Some(i) => {
                    used[i] = true;
                    cur = segs[i].1;
                }
                None => match ends.get(&k).and_then(|v| v.iter().copied().find(|&i| !used[i])) {
                    Some(i) => {
                        used[i] = true;
                        cur = segs[i].0;
                    }
                    None => break,
                },
            }
        }
        if closed && chain.len() >= 3 {
            out.loops.push(chain);
        } else if chain.len() >= 2 {
            out.open.push(chain);
        }
    }

    // The figure in the plane's own coordinates.
    let (u, v) = plane_basis(n);
    let flat = |p: DVec3| DVec2::new((p - point).dot(u), (p - point).dot(v));
    let (mut a, mut sx, mut sy, mut ixx, mut iyy, mut ixy, mut per) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    let mut signed: Vec<f64> = Vec::with_capacity(out.loops.len());
    for lp in &out.loops {
        let m = lp.len();
        let mut la = 0.0;
        for i in 0..m {
            let (p, q) = (flat(lp[i]), flat(lp[(i + 1) % m]));
            let c = p.x * q.y - q.x * p.y;
            la += c;
            sx += c * (p.x + q.x);
            sy += c * (p.y + q.y);
            ixx += c * (p.y * p.y + p.y * q.y + q.y * q.y);
            iyy += c * (p.x * p.x + p.x * q.x + q.x * q.x);
            ixy += c * (p.x * q.y + 2.0 * p.x * p.y + 2.0 * q.x * q.y + q.x * p.y);
            per += (lp[(i + 1) % m] - lp[i]).length();
        }
        a += la / 2.0;
        signed.push(la / 2.0);
    }
    // A mesh facing inward turns every loop round: undo it as a whole.
    let flip = if a < 0.0 { -1.0 } else { 1.0 };
    a *= flip;
    let mut p = SectionProps { perimeter: per, loops: out.loops.len(), open: out.open.len(), u: u.to_array(), v: v.to_array(), centroid: point.to_array(), ..Default::default() };
    if a > grain * grain {
        let (cx, cy) = (flip * sx / (6.0 * a), flip * sy / (6.0 * a));
        let iu = flip * ixx / 12.0 - a * cy * cy;
        let iv = flip * iyy / 12.0 - a * cx * cx;
        let iuv = flip * ixy / 24.0 - a * cx * cy;
        let mid = (iu + iv) / 2.0;
        let r = (((iu - iv) / 2.0).powi(2) + iuv * iuv).sqrt();
        let c3 = point + u * cx + v * cy;
        p = SectionProps { area: a, iu, iv, iuv, i1: mid + r, i2: mid - r, angle: 0.5 * (-2.0 * iuv).atan2(iu - iv), centroid: c3.to_array(), ..p };
    }
    p.holes = signed.iter().filter(|s| **s * flip < 0.0).count();
    out.props = p;
    // Store the loops in the sense the sums used: outer outlines counter-clockwise.
    if flip < 0.0 {
        for lp in out.loops.iter_mut() {
            lp.reverse();
        }
    }
    out
}

/// Fill triangles for the section: each outer outline with the holes inside it.
pub fn fill(section: &MeshSection, point: DVec3, normal: DVec3, out: &mut MeshBuffers) {
    out.clear();
    let n = normal.normalize_or_zero();
    if n == DVec3::ZERO {
        return;
    }
    let (u, v) = plane_basis(n);
    let flat = |p: DVec3| DVec2::new((p - point).dot(u), (p - point).dot(v));
    let rings: Vec<Vec<DVec2>> = section.loops.iter().map(|l| l.iter().map(|p| flat(*p)).collect()).collect();
    let area = |r: &[DVec2]| 0.5 * (0..r.len()).map(|i| r[i].perp_dot(r[(i + 1) % r.len()])).sum::<f64>();
    let areas: Vec<f64> = rings.iter().map(|r| area(r)).collect();
    let outers: Vec<usize> = (0..rings.len()).filter(|&i| areas[i] > 0.0).collect();
    let mut holes_of: Vec<Vec<usize>> = vec![Vec::new(); rings.len()];
    let mut lone: Vec<usize> = Vec::new();
    for h in (0..rings.len()).filter(|&i| areas[i] <= 0.0) {
        // The smallest outline that holds it.
        let host = outers.iter().copied().filter(|&o| point_in_polygon(rings[h][0], &rings[o])).min_by(|&p, &q| areas[p].total_cmp(&areas[q]));
        match host {
            Some(o) => holes_of[o].push(h),
            None => lone.push(h),
        }
    }
    let mut emit = |ring_ids: &[usize]| {
        let mut flat2: Vec<f64> = Vec::new();
        let mut starts = Vec::new();
        let mut pts3: Vec<DVec3> = Vec::new();
        for (k, &i) in ring_ids.iter().enumerate() {
            if k > 0 {
                starts.push(flat2.len() / 2);
            }
            for (j, p) in rings[i].iter().enumerate() {
                flat2.extend_from_slice(&[p.x, p.y]);
                pts3.push(section.loops[i][j]);
            }
        }
        let base = out.vertex_count() as u32;
        for (k, p) in pts3.iter().enumerate() {
            out.positions.extend_from_slice(&[p.x as f32, p.y as f32, p.z as f32]);
            out.normals.extend_from_slice(&[n.x as f32, n.y as f32, n.z as f32]);
            out.uvs.extend_from_slice(&[flat2[2 * k] as f32, flat2[2 * k + 1] as f32]);
        }
        for i in earcutr::earcut(&flat2, &starts, 2).unwrap_or_default() {
            out.indices.push(base + i as u32);
        }
    };
    for &o in &outers {
        let mut ids = vec![o];
        ids.extend_from_slice(&holes_of[o]);
        emit(&ids);
    }
    // A clockwise outline with nothing around it (a mesh with mixed facing): fill it as it is.
    for h in lone {
        emit(&[h]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Twelve outward triangles of the box from `lo` to `hi`, each face with its own corners.
    fn box_mesh(lo: DVec3, hi: DVec3) -> (Vec<DVec3>, Vec<[u32; 3]>) {
        let p = |i: u32| DVec3::new(if i & 1 == 0 { lo.x } else { hi.x }, if i & 2 == 0 { lo.y } else { hi.y }, if i & 4 == 0 { lo.z } else { hi.z });
        let quads = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]];
        let (mut pos, mut tris) = (Vec::new(), Vec::new());
        for q in quads {
            let b = pos.len() as u32;
            pos.extend(q.iter().map(|&i| p(i)));
            tris.push([b, b + 1, b + 2]);
            tris.push([b, b + 2, b + 3]);
        }
        (pos, tris)
    }

    #[test]
    fn level_cut_of_a_box() {
        let (pos, tris) = box_mesh(DVec3::new(-2.0, -1.5, 0.0), DVec3::new(2.0, 1.5, 5.0));
        let s = cut(&pos, &tris, DVec3::new(0.0, 0.0, 2.0), DVec3::Z);
        assert_eq!(s.loops.len(), 1);
        let p = &s.props;
        assert!((p.area - 12.0).abs() < 1e-9, "{}", p.area);
        assert!((p.perimeter - 14.0).abs() < 1e-9);
        assert!((DVec3::from(p.centroid) - DVec3::new(0.0, 0.0, 2.0)).length() < 1e-9);
        // b h³ / 12 about each centre line, in some order.
        let mut m = [p.iu, p.iv];
        m.sort_by(f64::total_cmp);
        assert!((m[0] - 4.0 * 27.0 / 12.0).abs() < 1e-9 && (m[1] - 3.0 * 64.0 / 12.0).abs() < 1e-9, "{m:?}");
        assert!((p.i1 - 16.0).abs() < 1e-9 && (p.i2 - 9.0).abs() < 1e-9);
        let mut f = MeshBuffers::default();
        fill(&s, DVec3::new(0.0, 0.0, 2.0), DVec3::Z, &mut f);
        assert!(!f.indices.is_empty() && f.indices.len() % 3 == 0);
    }

    #[test]
    fn cut_through_the_top_face_and_a_miss() {
        let (pos, tris) = box_mesh(DVec3::ZERO, DVec3::new(2.0, 2.0, 2.0));
        let top = cut(&pos, &tris, DVec3::new(1.0, 1.0, 2.0), DVec3::Z);
        assert!((top.props.area - 4.0).abs() < 1e-9);
        let miss = cut(&pos, &tris, DVec3::new(0.0, 0.0, 3.0), DVec3::Z);
        assert!(miss.loops.is_empty() && miss.props.area == 0.0);
    }

    #[test]
    fn diagonal_cut_of_a_cube_is_a_regular_hexagon() {
        let (pos, tris) = box_mesh(DVec3::ZERO, DVec3::new(2.0, 2.0, 2.0));
        let s = cut(&pos, &tris, DVec3::ONE, DVec3::ONE);
        assert_eq!(s.loops.len(), 1);
        assert!((s.props.area - 3.0 * 3f64.sqrt()).abs() < 1e-9);
        assert!((s.props.perimeter - 6.0 * 2f64.sqrt()).abs() < 1e-9);
        // A regular hexagon has the same second moment about every axis in its plane.
        assert!((s.props.i1 - s.props.i2).abs() < 1e-9);
    }

    #[test]
    fn a_hole_counts_against_the_area() {
        // A square tube: a 4 × 4 box with a 2 × 2 hole through it, as a closed surface.
        let (o, i) = (2.0, 1.0);
        let h = 3.0;
        let mut pos: Vec<DVec3> = Vec::new();
        let mut tris: Vec<[u32; 3]> = Vec::new();
        let mut quad = |a: DVec3, b: DVec3, c: DVec3, d: DVec3| {
            let k = pos.len() as u32;
            pos.extend([a, b, c, d]);
            tris.push([k, k + 1, k + 2]);
            tris.push([k, k + 2, k + 3]);
        };
        let ring = |r: f64| [DVec3::new(-r, -r, 0.0), DVec3::new(r, -r, 0.0), DVec3::new(r, r, 0.0), DVec3::new(-r, r, 0.0)];
        let (out, inn) = (ring(o), ring(i));
        let up = DVec3::new(0.0, 0.0, h);
        for k in 0..4 {
            let j = (k + 1) % 4;
            quad(out[k], out[j], out[j] + up, out[k] + up); // outer wall, facing out
            quad(inn[j], inn[k], inn[k] + up, inn[j] + up); // inner wall, facing the hole
            quad(out[k] + up, out[j] + up, inn[j] + up, inn[k] + up); // top
            quad(out[j], out[k], inn[k], inn[j]); // bottom
        }
        let s = cut(&pos, &tris, DVec3::new(0.0, 0.0, 1.0), DVec3::Z);
        assert_eq!(s.loops.len(), 2);
        assert_eq!(s.props.holes, 1);
        assert!((s.props.area - 12.0).abs() < 1e-9, "{}", s.props.area);
        assert!((s.props.perimeter - 24.0).abs() < 1e-9);
        // (4⁴ − 2⁴) / 12 about either axis.
        assert!((s.props.iu - 20.0).abs() < 1e-9, "{}", s.props.iu);
        let mut f = MeshBuffers::default();
        fill(&s, DVec3::new(0.0, 0.0, 1.0), DVec3::Z, &mut f);
        let filled: f64 = f
            .indices
            .chunks_exact(3)
            .map(|t| {
                let p = |i: u32| DVec3::new(f.positions[3 * i as usize] as f64, f.positions[3 * i as usize + 1] as f64, f.positions[3 * i as usize + 2] as f64);
                0.5 * (p(t[1]) - p(t[0])).cross(p(t[2]) - p(t[0])).length()
            })
            .sum();
        assert!((filled - 12.0).abs() < 1e-5, "{filled}");
    }
}
