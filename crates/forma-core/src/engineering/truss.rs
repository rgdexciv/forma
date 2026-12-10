//! Truss statics by the direct stiffness method, in 2D or 3D. Members carry
//! axial force only: tension is positive, compression negative.

use super::linalg::{conjugate_gradient, Csr};
use nalgebra::{DMatrix, DVector};
use serde::{Deserialize, Serialize};

fn default_e() -> f64 {
    210e6 // steel, kN/m²
}
fn default_area() -> f64 {
    0.002 // m²
}
fn default_capacity() -> f64 {
    250e3 // yield stress, kN/m²
}

#[derive(Debug, Clone, Deserialize)]
pub struct Member {
    pub a: usize,
    pub b: usize,
    #[serde(default = "default_e")]
    pub e: f64,
    #[serde(default = "default_area")]
    pub area: f64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Support {
    pub node: usize,
    /// Which world axes are held. A pin holds all of them, a roller one.
    pub fixed: [bool; 3],
}

#[derive(Debug, Clone, Deserialize)]
pub struct Load {
    pub node: usize,
    pub force: [f64; 3],
}

#[derive(Debug, Clone, Deserialize)]
pub struct TrussModel {
    /// World axes that carry degrees of freedom: `[0, 2]` for a plane truss
    /// standing in XZ, `[0, 1, 2]` for a space truss.
    pub axes: Vec<usize>,
    pub nodes: Vec<[f64; 3]>,
    pub members: Vec<Member>,
    #[serde(default)]
    pub supports: Vec<Support>,
    #[serde(default)]
    pub loads: Vec<Load>,
    /// Stress at which a member counts as fully used.
    #[serde(default = "default_capacity")]
    pub capacity_stress: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Reaction {
    pub node: usize,
    pub force: [f64; 3],
}

#[derive(Debug, Clone, Serialize)]
pub struct TrussResult {
    /// Axial force per member, tension positive.
    pub forces: Vec<f64>,
    /// Force over capacity, clamped to -1..1. -1 is peak compression.
    pub utilization: Vec<f64>,
    pub displacements: Vec<[f64; 3]>,
    pub reactions: Vec<Reaction>,
    pub max_tension: f64,
    pub max_compression: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TrussError {
    BadAxes,
    BadIndex(String),
    ZeroLengthMember(usize),
    NoSupports,
    /// The structure can move without stretching any member.
    Unstable,
}

impl std::fmt::Display for TrussError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TrussError::BadAxes => write!(f, "axes must list two or three distinct world axes"),
            TrussError::BadIndex(what) => write!(f, "{what} refers to a node that does not exist"),
            TrussError::ZeroLengthMember(i) => write!(f, "member {i} has zero length"),
            TrussError::NoSupports => write!(f, "add a support so the truss cannot drift"),
            TrussError::Unstable => write!(f, "the truss is a mechanism: add a member or a support"),
        }
    }
}

const SPARSE_THRESHOLD: usize = 64;

pub fn solve(model: &TrussModel) -> Result<TrussResult, TrussError> {
    let dim = model.axes.len();
    if !(2..=3).contains(&dim) || model.axes.iter().any(|a| *a > 2) || (1..dim).any(|i| model.axes[..i].contains(&model.axes[i])) {
        return Err(TrussError::BadAxes);
    }
    let nn = model.nodes.len();
    for (i, m) in model.members.iter().enumerate() {
        if m.a >= nn || m.b >= nn {
            return Err(TrussError::BadIndex(format!("member {i}")));
        }
    }
    if let Some(s) = model.supports.iter().find(|s| s.node >= nn) {
        return Err(TrussError::BadIndex(format!("support on node {}", s.node)));
    }
    if let Some(l) = model.loads.iter().find(|l| l.node >= nn) {
        return Err(TrussError::BadIndex(format!("load on node {}", l.node)));
    }
    if model.supports.is_empty() {
        return Err(TrussError::NoSupports);
    }

    let ndof = nn * dim;
    let mut fixed = vec![false; ndof];
    for s in &model.supports {
        for (k, axis) in model.axes.iter().enumerate() {
            if s.fixed[*axis] {
                fixed[s.node * dim + k] = true;
            }
        }
    }
    let mut force = vec![0.0; ndof];
    for l in &model.loads {
        for (k, axis) in model.axes.iter().enumerate() {
            force[l.node * dim + k] += l.force[*axis];
        }
    }

    // Per member: direction cosines and stiffness EA/L.
    let mut geo: Vec<([f64; 3], f64)> = Vec::with_capacity(model.members.len());
    for (i, m) in model.members.iter().enumerate() {
        let mut c = [0.0; 3];
        let mut len2 = 0.0;
        for (k, axis) in model.axes.iter().enumerate() {
            c[k] = model.nodes[m.b][*axis] - model.nodes[m.a][*axis];
            len2 += c[k] * c[k];
        }
        let len = len2.sqrt();
        if len < 1e-12 {
            return Err(TrussError::ZeroLengthMember(i));
        }
        for v in c.iter_mut() {
            *v /= len;
        }
        geo.push((c, m.e * m.area / len));
    }

    let free: Vec<usize> = (0..ndof).filter(|d| !fixed[*d]).collect();
    let mut index = vec![usize::MAX; ndof];
    for (i, d) in free.iter().enumerate() {
        index[*d] = i;
    }
    let nf = free.len();

    // Element contributions (global dof i, global dof j, value).
    let mut entries: Vec<(usize, usize, f64)> = Vec::with_capacity(model.members.len() * 4 * dim * dim);
    for (m, (c, k)) in model.members.iter().zip(&geo) {
        for p in 0..dim {
            for q in 0..dim {
                let v = k * c[p] * c[q];
                let (ap, aq, bp, bq) = (m.a * dim + p, m.a * dim + q, m.b * dim + p, m.b * dim + q);
                entries.push((ap, aq, v));
                entries.push((bp, bq, v));
                entries.push((ap, bq, -v));
                entries.push((bp, aq, -v));
            }
        }
    }

    let mut u = vec![0.0; ndof];
    if nf > 0 {
        let rhs: Vec<f64> = free.iter().map(|d| force[*d]).collect();
        let reduced: Vec<(usize, usize, f64)> =
            entries.iter().filter(|(i, j, _)| !fixed[*i] && !fixed[*j]).map(|(i, j, v)| (index[*i], index[*j], *v)).collect();
        let kmax = reduced.iter().filter(|(i, j, _)| i == j).map(|e| e.2.abs()).fold(0.0, f64::max);
        if kmax <= 0.0 {
            return Err(TrussError::Unstable);
        }
        let solution: Vec<f64> = if nf > SPARSE_THRESHOLD {
            let csr = Csr::from_triplets(nf, reduced);
            conjugate_gradient(&csr, &rhs, 1e-12, 20 * nf).ok_or(TrussError::Unstable)?
        } else {
            let mut k = DMatrix::<f64>::zeros(nf, nf);
            for (i, j, v) in reduced {
                k[(i, j)] += v;
            }
            let chol = k.cholesky().ok_or(TrussError::Unstable)?;
            // A near-zero pivot means a mechanism that rounding let through.
            let l = chol.l();
            let (mut lo, mut hi) = (f64::MAX, 0.0f64);
            for i in 0..nf {
                lo = lo.min(l[(i, i)]);
                hi = hi.max(l[(i, i)]);
            }
            if !(lo > 1e-6 * hi) {
                return Err(TrussError::Unstable);
            }
            chol.solve(&DVector::from_vec(rhs)).iter().copied().collect()
        };
        if solution.iter().any(|v| !v.is_finite()) {
            return Err(TrussError::Unstable);
        }
        for (i, d) in free.iter().enumerate() {
            u[*d] = solution[i];
        }
    }

    // Member forces from the stretch along each axis.
    let mut forces = Vec::with_capacity(model.members.len());
    let mut utilization = Vec::with_capacity(model.members.len());
    for (m, (c, k)) in model.members.iter().zip(&geo) {
        let stretch: f64 = (0..dim).map(|p| c[p] * (u[m.b * dim + p] - u[m.a * dim + p])).sum();
        let n = k * stretch;
        forces.push(n);
        let capacity = model.capacity_stress * m.area;
        utilization.push(if capacity > 0.0 { (n / capacity).clamp(-1.0, 1.0) } else { 0.0 });
    }

    // Reactions: K u - F at the held degrees of freedom.
    let mut ku = vec![0.0; ndof];
    for (i, j, v) in &entries {
        ku[*i] += v * u[*j];
    }
    let mut reactions = Vec::new();
    for s in &model.supports {
        let mut r = [0.0; 3];
        for (k, axis) in model.axes.iter().enumerate() {
            let d = s.node * dim + k;
            if fixed[d] {
                r[*axis] = ku[d] - force[d];
            }
        }
        reactions.push(Reaction { node: s.node, force: r });
    }

    let mut displacements = vec![[0.0; 3]; nn];
    for (n, d) in displacements.iter_mut().enumerate() {
        for (k, axis) in model.axes.iter().enumerate() {
            d[*axis] = u[n * dim + k];
        }
    }
    let max_tension = forces.iter().copied().fold(0.0, f64::max);
    let max_compression = forces.iter().copied().fold(0.0, f64::min).abs();
    Ok(TrussResult { forces, utilization, displacements, reactions, max_tension, max_compression })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn member(a: usize, b: usize) -> Member {
        Member { a, b, e: default_e(), area: default_area() }
    }

    /// Triangle in the XZ plane: pin at the left foot, roller at the right,
    /// load `p` (kN, negative is down) on the apex at height `h`.
    pub fn triangle(h: f64, p: f64) -> TrussModel {
        TrussModel {
            axes: vec![0, 2],
            nodes: vec![[0.0, 0.0, 0.0], [4.0, 0.0, 0.0], [2.0, 0.0, h]],
            members: vec![member(0, 1), member(0, 2), member(1, 2)],
            supports: vec![Support { node: 0, fixed: [true, true, true] }, Support { node: 1, fixed: [false, false, true] }],
            loads: vec![Load { node: 2, force: [0.0, 0.0, p] }],
            capacity_stress: default_capacity(),
        }
    }

    #[test]
    fn triangle_forces_match_hand_statics() {
        let r = solve(&triangle(3.0, -10.0)).unwrap();
        // Each foot carries half. Rafters: -5 / sin(theta), tie: 5 / tan(theta).
        let sin = 3.0 / 13f64.sqrt();
        let tan = 1.5;
        assert!((r.forces[1] + 5.0 / sin).abs() < 1e-9, "{}", r.forces[1]);
        assert!((r.forces[2] + 5.0 / sin).abs() < 1e-9);
        assert!((r.forces[0] - 5.0 / tan).abs() < 1e-9);
        assert!((r.reactions[0].force[2] - 5.0).abs() < 1e-9);
        assert!((r.reactions[1].force[2] - 5.0).abs() < 1e-9);
        assert!(r.reactions[0].force[0].abs() < 1e-9);
        assert!((r.max_compression - 5.0 / sin).abs() < 1e-9);
    }

    #[test]
    fn flatter_truss_carries_more_compression() {
        let tall = solve(&triangle(3.0, -500.0)).unwrap();
        let flat = solve(&triangle(1.5, -500.0)).unwrap();
        assert!(flat.max_compression > tall.max_compression);
        // The heatmap scalar moves toward -1 (peak red).
        assert!(flat.utilization[1] < tall.utilization[1]);
        assert!(flat.utilization[1] >= -1.0 && tall.utilization[1] < 0.0);
        // Tie stays in tension.
        assert!(tall.utilization[0] > 0.0);
    }

    #[test]
    fn equilibrium_at_every_node() {
        let m = triangle(2.2, -37.0);
        let r = solve(&m).unwrap();
        let total: f64 = r.reactions.iter().map(|x| x.force[2]).sum();
        assert!((total - 37.0).abs() < 1e-9);
        // Apex: vertical components of the two rafters balance the load.
        let len = (4.0 + 2.2f64 * 2.2).sqrt();
        let up = -(r.forces[1] + r.forces[2]) * 2.2 / len;
        assert!((up - 37.0).abs() < 1e-9);
    }

    #[test]
    fn displacement_matches_bar_theory() {
        // One vertical bar, 2 m, pulled by 100 kN: stretch = PL / EA.
        let m = TrussModel {
            axes: vec![0, 2],
            nodes: vec![[0.0, 0.0, 0.0], [0.0, 0.0, 2.0]],
            members: vec![member(0, 1)],
            supports: vec![Support { node: 0, fixed: [true, true, true] }, Support { node: 1, fixed: [true, false, false] }],
            loads: vec![Load { node: 1, force: [0.0, 0.0, 100.0] }],
            capacity_stress: default_capacity(),
        };
        let r = solve(&m).unwrap();
        assert!((r.forces[0] - 100.0).abs() < 1e-9);
        assert!((r.displacements[1][2] - 100.0 * 2.0 / (default_e() * default_area())).abs() < 1e-15);
        assert!((r.utilization[0] - 0.2).abs() < 1e-12);
    }

    #[test]
    fn space_tripod() {
        // Three legs from a triangle on the ground to an apex, load straight down.
        let r3 = 3f64.sqrt();
        let m = TrussModel {
            axes: vec![0, 1, 2],
            nodes: vec![[1.0, 0.0, 0.0], [-0.5, r3 / 2.0, 0.0], [-0.5, -r3 / 2.0, 0.0], [0.0, 0.0, 2.0]],
            members: vec![member(0, 3), member(1, 3), member(2, 3)],
            supports: (0..3).map(|n| Support { node: n, fixed: [true, true, true] }).collect(),
            loads: vec![Load { node: 3, force: [0.0, 0.0, -90.0] }],
            capacity_stress: default_capacity(),
        };
        let r = solve(&m).unwrap();
        let cos = 2.0 / 5f64.sqrt();
        for f in &r.forces {
            assert!((f + 30.0 / cos).abs() < 1e-8, "{f}");
        }
        let total: f64 = r.reactions.iter().map(|x| x.force[2]).sum();
        assert!((total - 90.0).abs() < 1e-8);
    }

    #[test]
    fn mechanisms_and_bad_input_are_reported() {
        // Square frame without a diagonal racks sideways.
        let mut m = TrussModel {
            axes: vec![0, 2],
            nodes: vec![[0.0, 0.0, 0.0], [2.0, 0.0, 0.0], [2.0, 0.0, 2.0], [0.0, 0.0, 2.0]],
            members: vec![member(0, 1), member(1, 2), member(2, 3), member(3, 0)],
            supports: vec![Support { node: 0, fixed: [true, true, true] }, Support { node: 1, fixed: [false, false, true] }],
            loads: vec![Load { node: 3, force: [10.0, 0.0, 0.0] }],
            capacity_stress: default_capacity(),
        };
        assert_eq!(solve(&m).unwrap_err(), TrussError::Unstable);
        // A diagonal fixes it.
        m.members.push(member(0, 2));
        assert!(solve(&m).is_ok());

        let mut bad = triangle(3.0, -1.0);
        bad.supports.clear();
        assert_eq!(solve(&bad).unwrap_err(), TrussError::NoSupports);
        let mut bad = triangle(3.0, -1.0);
        bad.members.push(member(0, 9));
        assert!(matches!(solve(&bad).unwrap_err(), TrussError::BadIndex(_)));
        let mut bad = triangle(3.0, -1.0);
        bad.nodes[2] = bad.nodes[0];
        assert!(matches!(solve(&bad).unwrap_err(), TrussError::ZeroLengthMember(_)));
        let mut bad = triangle(3.0, -1.0);
        bad.axes = vec![0, 0];
        assert_eq!(solve(&bad).unwrap_err(), TrussError::BadAxes);
    }

    #[test]
    fn long_bridge_uses_the_sparse_path_and_agrees_with_statics() {
        // Warren truss with 24 panels: more than 64 free degrees of freedom.
        let panels = 24;
        let mut nodes = Vec::new();
        for i in 0..=panels {
            nodes.push([i as f64 * 2.0, 0.0, 0.0]);
        }
        for i in 0..panels {
            nodes.push([i as f64 * 2.0 + 1.0, 0.0, 2.0]);
        }
        let top = panels + 1;
        let mut members = Vec::new();
        for i in 0..panels {
            members.push(member(i, i + 1));
            members.push(member(i, top + i));
            members.push(member(top + i, i + 1));
            if i + 1 < panels {
                members.push(member(top + i, top + i + 1));
            }
        }
        let mid = panels / 2;
        let m = TrussModel {
            axes: vec![0, 2],
            nodes,
            members,
            supports: vec![Support { node: 0, fixed: [true, true, true] }, Support { node: panels, fixed: [false, false, true] }],
            loads: vec![Load { node: mid, force: [0.0, 0.0, -100.0] }],
            capacity_stress: default_capacity(),
        };
        let r = solve(&m).unwrap();
        assert!((r.reactions[0].force[2] - 50.0).abs() < 1e-5);
        assert!((r.reactions[1].force[2] - 50.0).abs() < 1e-5);
        // Midspan bending moment M = PL/4 is carried by the chords: N = M / depth.
        let moment = 100.0 * (panels as f64 * 2.0) / 4.0;
        assert!((r.max_tension - moment / 2.0).abs() / (moment / 2.0) < 0.05, "{}", r.max_tension);
    }

    #[test]
    fn model_deserializes_with_defaults() {
        let json = r#"{"axes":[0,2],"nodes":[[0,0,0],[4,0,0],[2,0,3]],
            "members":[{"a":0,"b":1},{"a":0,"b":2},{"a":1,"b":2}],
            "supports":[{"node":0,"fixed":[true,true,true]},{"node":1,"fixed":[false,false,true]}],
            "loads":[{"node":2,"force":[0,0,-10]}]}"#;
        let m: TrussModel = serde_json::from_str(json).unwrap();
        assert_eq!(m.members[0].e, default_e());
        assert!(solve(&m).is_ok());
    }
}
