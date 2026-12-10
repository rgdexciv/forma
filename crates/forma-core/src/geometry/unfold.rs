//! Hinged unfolding of a solid into a flat net. Faces form a tree; each face
//! swings about the edge it shares with its parent until the two are
//! coplanar. A parameter `t` from 0 to 1 plays the motion.

use super::brep::{FaceKind, MeshBuffers, Solid};
use super::ribbon::Ribbon;
use glam::{DAffine3, DVec3};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NetStyle {
    /// Walls chained side to side and unrolled as one strip.
    Strip,
    /// Every wall hinged to the base, like petals.
    Star,
}

/// `parent[f]` is the face that `f` hangs from; the base has none.
pub fn tree(solid: &Solid, style: NetStyle) -> Vec<Option<u32>> {
    let n = solid.faces.len();
    let mut parent = vec![None; n];
    let side_of = |i: u32| -> Option<u32> { solid.faces.iter().position(|f| f.kind == FaceKind::Side(i)).map(|f| f as u32) };
    let bottom = solid.faces.iter().position(|f| f.kind == FaceKind::Bottom).unwrap_or(0) as u32;
    let sides = solid.profile_len as u32;
    for f in 0..n {
        match solid.faces[f].kind {
            FaceKind::Bottom => {}
            FaceKind::Top => parent[f] = side_of(0),
            FaceKind::Side(i) => {
                parent[f] = if i == 0 || style == NetStyle::Star { Some(bottom) } else { side_of((i + sides - 1) % sides) };
            }
            FaceKind::Other => parent[f] = Some(bottom),
        }
    }
    parent
}

/// Rigid motion of every face at unfold parameter `t`.
pub fn transforms(solid: &Solid, parent: &[Option<u32>], t: f64) -> Vec<DAffine3> {
    let n = solid.faces.len();
    let normals: Vec<DVec3> = (0..n).map(|f| solid.face_normal_area(f).0).collect();
    let mut local: Vec<DAffine3> = vec![DAffine3::IDENTITY; n];
    for f in 0..n {
        let Some(p) = parent[f] else { continue };
        // The half-edge of `f` whose twin lies on the parent is the hinge.
        let start = solid.faces[f].edge;
        let mut e = start;
        let mut hinge = None;
        loop {
            let he = solid.half_edges[e as usize];
            if solid.half_edges[he.twin as usize].face == p {
                hinge = Some(he);
                break;
            }
            e = he.next;
            if e == start {
                break;
            }
        }
        let Some(he) = hinge else { continue };
        let a = solid.verts[he.origin as usize];
        let b = solid.verts[solid.half_edges[he.next as usize].origin as usize];
        let axis = (b - a).normalize();
        let (nf, np) = (normals[f], normals[p as usize]);
        let angle = axis.dot(nf.cross(np)).atan2(nf.dot(np));
        local[f] = DAffine3::from_translation(a) * DAffine3::from_axis_angle(axis, angle * t) * DAffine3::from_translation(-a);
    }
    // Compose down the tree.
    let mut world: Vec<Option<DAffine3>> = vec![None; n];
    fn resolve(f: usize, parent: &[Option<u32>], local: &[DAffine3], world: &mut Vec<Option<DAffine3>>) -> DAffine3 {
        if let Some(w) = world[f] {
            return w;
        }
        let w = match parent[f] {
            Some(p) => resolve(p as usize, parent, local, world) * local[f],
            None => DAffine3::IDENTITY,
        };
        world[f] = Some(w);
        w
    }
    (0..n).map(|f| resolve(f, parent, &local, &mut world)).collect()
}

/// Triangles and outlines of the net at parameter `t`.
pub fn unfold(solid: &Solid, style: NetStyle, t: f64, mesh: &mut MeshBuffers, outline: &mut Ribbon) {
    let parent = tree(solid, style);
    let xf = transforms(solid, &parent, t.clamp(0.0, 1.0));
    solid.triangulate_with(mesh, |f, p| xf[f].transform_point3(p));
    outline.clear();
    for f in 0..solid.faces.len() {
        let pts: Vec<DVec3> = solid.face_points(f).into_iter().map(|p| xf[f].transform_point3(p)).collect();
        outline.polyline(&pts, true);
    }
}

#[cfg(test)]
mod tests {
    use super::super::sketch::{circle_profile, rect_profile, regular_profile};
    use super::*;

    fn mesh_area(m: &MeshBuffers) -> f64 {
        let p = |i: u32| DVec3::new(m.positions[3 * i as usize] as f64, m.positions[3 * i as usize + 1] as f64, m.positions[3 * i as usize + 2] as f64);
        m.indices.chunks_exact(3).map(|t| 0.5 * (p(t[1]) - p(t[0])).cross(p(t[2]) - p(t[0])).length()).sum()
    }

    fn flat_and_whole(solid: &Solid, style: NetStyle) {
        let mut m = MeshBuffers::default();
        let mut r = Ribbon::default();
        unfold(solid, style, 1.0, &mut m, &mut r);
        let max_z = m.positions.chunks_exact(3).map(|p| p[2].abs()).fold(0.0f32, f32::max);
        assert!(max_z < 1e-4, "net is not flat: {max_z}");
        let sa = solid.surface_area();
        assert!((mesh_area(&m) - sa).abs() / sa < 1e-5);
    }

    #[test]
    fn folded_state_is_the_solid() {
        let s = Solid::extrude(&rect_profile(0.0, 0.0, 4.0, 3.0, 0.0), 5.0).unwrap();
        let mut folded = MeshBuffers::default();
        let mut r = Ribbon::default();
        unfold(&s, NetStyle::Strip, 0.0, &mut folded, &mut r);
        let mut plain = MeshBuffers::default();
        s.triangulate(&mut plain);
        assert_eq!(folded.positions, plain.positions);
    }

    #[test]
    fn box_nets_lie_flat_and_keep_their_area() {
        let s = Solid::extrude(&rect_profile(0.0, 0.0, 4.0, 3.0, 0.0), 5.0).unwrap();
        flat_and_whole(&s, NetStyle::Strip);
        flat_and_whole(&s, NetStyle::Star);
    }

    #[test]
    fn prism_and_cylinder_nets() {
        flat_and_whole(&Solid::extrude(&regular_profile(0.0, 0.0, 2.0, 6, 0.0), 3.0).unwrap(), NetStyle::Strip);
        flat_and_whole(&Solid::extrude(&regular_profile(0.0, 0.0, 2.0, 3, 0.4), 3.0).unwrap(), NetStyle::Star);
        flat_and_whole(&Solid::extrude(&circle_profile(1.0, 1.0, 2.0), 5.0).unwrap(), NetStyle::Strip);
    }

    #[test]
    fn strip_net_of_a_box_does_not_overlap() {
        // Unrolled walls of a 4 x 3 x 5 box span 14 units in a row.
        let s = Solid::extrude(&rect_profile(0.0, 0.0, 4.0, 3.0, 0.0), 5.0).unwrap();
        let mut m = MeshBuffers::default();
        let mut r = Ribbon::default();
        unfold(&s, NetStyle::Strip, 1.0, &mut m, &mut r);
        let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
        for p in m.positions.chunks_exact(3) {
            for k in 0..2 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
        let extent = [(hi[0] - lo[0]) as f64, (hi[1] - lo[1]) as f64];
        let long = extent[0].max(extent[1]);
        let short = extent[0].min(extent[1]);
        assert!((long - 14.0).abs() < 1e-4, "{extent:?}");
        // Base (3) + wall (5) + top (3) stack across the strip.
        assert!((short - 11.0).abs() < 1e-4, "{extent:?}");
        // No overlap: bounding area is at least the net area.
        assert!(long * short >= s.surface_area() - 1e-6);
    }

    #[test]
    fn halfway_is_between_folded_and_flat() {
        let s = Solid::extrude(&rect_profile(0.0, 0.0, 2.0, 2.0, 0.0), 2.0).unwrap();
        let mut m = MeshBuffers::default();
        let mut r = Ribbon::default();
        unfold(&s, NetStyle::Star, 0.5, &mut m, &mut r);
        let max_z = m.positions.chunks_exact(3).map(|p| p[2]).fold(0.0f32, f32::max);
        // Walls lean out at 45 degrees and the lid, hinged to one wall, stands
        // upright on top of it: 2 * sin(45) + 2.
        assert!((max_z as f64 - (2f64.sqrt() + 2.0)).abs() < 1e-5, "{max_z}");
        assert_eq!(r.segment_count(), 24);
    }
}
