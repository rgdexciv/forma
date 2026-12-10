//! Calculus on fields and surfaces: 3D vector fields with RK4 flow particles,
//! divergence, curl and flux integrals, and surfaces `z = f(x, y)` with
//! gradient descent. All derivatives come from dual numbers.

use crate::geometry::brep::{plane_basis, MeshBuffers};
use crate::math::ast::{parse, Ast};
use crate::math::autodiff::{Dual, Scalar};
use glam::DVec3;

/// An expression whose variables are bound to fixed slots (`x`, `y`, `z`, `t`).
#[derive(Debug, Clone)]
pub struct Bound {
    pub ast: Ast,
    slots: Vec<usize>,
}

impl Bound {
    /// Parse `src` and bind its variables to `allowed` by position. For an
    /// equation such as `z = x^2 + y^2` the right side is used.
    pub fn new(src: &str, allowed: &[&str]) -> Result<Bound, String> {
        let ast = parse(src).map_err(|e| format!("{} (at {})", e.msg, e.pos))?;
        let mut used = vec![false; ast.vars.len()];
        ast.uses(ast.rhs, &mut used);
        let mut slots = Vec::with_capacity(ast.vars.len());
        for (i, name) in ast.vars.iter().enumerate() {
            match allowed.iter().position(|a| a == name) {
                Some(s) => slots.push(s),
                None if !used[i] => slots.push(0),
                None => return Err(format!("unknown variable '{name}' (use {})", allowed.join(", "))),
            }
        }
        Ok(Bound { ast, slots })
    }

    pub fn eval<S: Scalar>(&self, vals: &[S]) -> S {
        self.ast.eval(self.ast.rhs, &|i| vals[self.slots[i]])
    }
}

// ------------------------------------------------------------ vector field --

#[derive(Debug, Clone)]
pub struct VectorField {
    c: [Bound; 3],
}

const XYZT: [&str; 4] = ["x", "y", "z", "t"];

impl VectorField {
    pub fn new(fx: &str, fy: &str, fz: &str) -> Result<VectorField, String> {
        Ok(VectorField {
            c: [
                Bound::new(fx, &XYZT).map_err(|e| format!("Fx: {e}"))?,
                Bound::new(fy, &XYZT).map_err(|e| format!("Fy: {e}"))?,
                Bound::new(fz, &XYZT).map_err(|e| format!("Fz: {e}"))?,
            ],
        })
    }

    pub fn eval(&self, p: DVec3, t: f64) -> DVec3 {
        let v = [p.x, p.y, p.z, t];
        DVec3::new(self.c[0].eval(&v), self.c[1].eval(&v), self.c[2].eval(&v))
    }

    /// `j[i][k] = ∂F_i / ∂x_k`.
    pub fn jacobian(&self, p: DVec3, t: f64) -> [[f64; 3]; 3] {
        let base = [p.x, p.y, p.z, t];
        let mut j = [[0.0; 3]; 3];
        for k in 0..3 {
            let mut v = [Dual::cst(base[0]), Dual::cst(base[1]), Dual::cst(base[2]), Dual::cst(base[3])];
            v[k] = Dual::var(base[k]);
            for i in 0..3 {
                j[i][k] = self.c[i].eval(&v).d;
            }
        }
        j
    }

    pub fn divergence(&self, p: DVec3, t: f64) -> f64 {
        let j = self.jacobian(p, t);
        j[0][0] + j[1][1] + j[2][2]
    }

    pub fn curl(&self, p: DVec3, t: f64) -> DVec3 {
        let j = self.jacobian(p, t);
        DVec3::new(j[2][1] - j[1][2], j[0][2] - j[2][0], j[1][0] - j[0][1])
    }

    /// One classical Runge-Kutta step along the flow.
    pub fn rk4(&self, p: DVec3, t: f64, dt: f64) -> DVec3 {
        let k1 = self.eval(p, t);
        let k2 = self.eval(p + k1 * (dt * 0.5), t + dt * 0.5);
        let k3 = self.eval(p + k2 * (dt * 0.5), t + dt * 0.5);
        let k4 = self.eval(p + k3 * dt, t + dt);
        p + (k1 + 2.0 * k2 + 2.0 * k3 + k4) * (dt / 6.0)
    }

    /// Flux through a flat square of half-width `half` centred at `centre`
    /// with unit normal along `normal`: midpoint rule on an `n × n` grid.
    pub fn flux_square(&self, centre: DVec3, normal: DVec3, half: f64, n: usize, t: f64) -> f64 {
        let nrm = normal.normalize_or_zero();
        if nrm == DVec3::ZERO || n == 0 {
            return 0.0;
        }
        let (u, v) = plane_basis(nrm);
        let h = 2.0 * half / n as f64;
        let mut sum = 0.0;
        for i in 0..n {
            for j in 0..n {
                let a = -half + (i as f64 + 0.5) * h;
                let b = -half + (j as f64 + 0.5) * h;
                sum += self.eval(centre + u * a + v * b, t).dot(nrm);
            }
        }
        sum * h * h
    }

    /// Outward flux through a sphere.
    pub fn flux_sphere(&self, centre: DVec3, radius: f64, n: usize, t: f64) -> f64 {
        let nt = n.max(2);
        let np = 2 * nt;
        let dth = std::f64::consts::PI / nt as f64;
        let dph = std::f64::consts::TAU / np as f64;
        let mut sum = 0.0;
        for i in 0..nt {
            let th = (i as f64 + 0.5) * dth;
            let (st, ct) = th.sin_cos();
            // Exact area of the latitude band, so a constant field sums to zero error.
            let band = radius * radius * (((i as f64) * dth).cos() - ((i as f64 + 1.0) * dth).cos()) * dph;
            for j in 0..np {
                let ph = (j as f64 + 0.5) * dph;
                let dir = DVec3::new(st * ph.cos(), st * ph.sin(), ct);
                sum += self.eval(centre + dir * radius, t).dot(dir) * band;
            }
        }
        sum
    }
}

/// Small deterministic generator for seeding particles.
#[derive(Debug, Clone)]
pub struct Rng(pub u64);

impl Rng {
    pub fn unit(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
    fn in_cube(&mut self, half: f64) -> DVec3 {
        DVec3::new(self.unit() * 2.0 - 1.0, self.unit() * 2.0 - 1.0, self.unit() * 2.0 - 1.0) * half
    }
}

/// Flow particles stored as packed buffers ready for the GPU.
#[derive(Debug, Clone)]
pub struct Particles {
    pub positions: Vec<f32>,
    /// Speed of each particle, for colouring.
    pub speeds: Vec<f32>,
    ages: Vec<f32>,
    life: Vec<f32>,
    pub half: f64,
    rng: Rng,
}

impl Particles {
    pub fn new(count: usize, half: f64, seed: u64) -> Particles {
        let mut rng = Rng(seed | 1);
        let mut positions = Vec::with_capacity(count * 3);
        let mut ages = Vec::with_capacity(count);
        let mut life = Vec::with_capacity(count);
        for _ in 0..count {
            let p = rng.in_cube(half);
            positions.extend_from_slice(&[p.x as f32, p.y as f32, p.z as f32]);
            let l = 2.0 + rng.unit() * 4.0;
            life.push(l as f32);
            ages.push((rng.unit() * l) as f32);
        }
        Particles { positions, speeds: vec![0.0; count], ages, life, half, rng }
    }

    pub fn len(&self) -> usize {
        self.ages.len()
    }

    pub fn is_empty(&self) -> bool {
        self.ages.is_empty()
    }

    /// Advance every particle by `dt`. Particles that leave the box, grow
    /// old or go non-finite start again somewhere random.
    pub fn step(&mut self, field: &VectorField, t: f64, dt: f64) {
        for i in 0..self.len() {
            let p = DVec3::new(self.positions[3 * i] as f64, self.positions[3 * i + 1] as f64, self.positions[3 * i + 2] as f64);
            let mut q = field.rk4(p, t, dt);
            self.ages[i] += dt.abs() as f32;
            let outside = q.abs().max_element() > self.half;
            if !q.is_finite() || outside || self.ages[i] > self.life[i] {
                q = self.rng.in_cube(self.half);
                self.ages[i] = 0.0;
            }
            let speed = field.eval(q, t).length();
            self.speeds[i] = if speed.is_finite() { speed as f32 } else { 0.0 };
            self.positions[3 * i] = q.x as f32;
            self.positions[3 * i + 1] = q.y as f32;
            self.positions[3 * i + 2] = q.z as f32;
        }
    }
}

/// Arrows on a regular lattice: `(position xyz, vector xyz)` per sample.
/// Returns the largest magnitude seen.
pub fn arrows(field: &VectorField, per_axis: usize, half: f64, t: f64, out: &mut Vec<f32>) -> f64 {
    out.clear();
    let n = per_axis.max(2);
    let mut max = 0.0f64;
    for ix in 0..n {
        for iy in 0..n {
            for iz in 0..n {
                let f = |i: usize| -half + 2.0 * half * i as f64 / (n - 1) as f64;
                let p = DVec3::new(f(ix), f(iy), f(iz));
                let mut v = field.eval(p, t);
                if !v.is_finite() {
                    v = DVec3::ZERO;
                }
                max = max.max(v.length());
                out.extend_from_slice(&[p.x as f32, p.y as f32, p.z as f32, v.x as f32, v.y as f32, v.z as f32]);
            }
        }
    }
    max
}

// ---------------------------------------------------------------- surface --

#[derive(Debug, Clone)]
pub struct Surface {
    f: Bound,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SurfaceStats {
    pub z_min: f64,
    pub z_max: f64,
    pub grad_max: f64,
}

impl Surface {
    pub fn new(src: &str) -> Result<Surface, String> {
        Ok(Surface { f: Bound::new(src, &["x", "y", "t"])? })
    }

    pub fn height(&self, x: f64, y: f64, t: f64) -> f64 {
        self.f.eval(&[x, y, t])
    }

    pub fn gradient(&self, x: f64, y: f64, t: f64) -> (f64, f64) {
        let gx = self.f.eval(&[Dual::var(x), Dual::cst(y), Dual::cst(t)]).d;
        let gy = self.f.eval(&[Dual::cst(x), Dual::var(y), Dual::cst(t)]).d;
        (gx, gy)
    }

    /// Follow `-∇f` from `(x, y)`. Writes the path as xyz triples (z is the
    /// true height) and returns the number of points.
    pub fn descend(&self, x: f64, y: f64, t: f64, rate: f64, steps: usize, half: f64, out: &mut Vec<f32>) -> usize {
        out.clear();
        let (mut px, mut py) = (x, y);
        for _ in 0..=steps {
            let z = self.height(px, py, t);
            if !z.is_finite() {
                break;
            }
            out.extend_from_slice(&[px as f32, py as f32, z as f32]);
            let (gx, gy) = self.gradient(px, py, t);
            if !gx.is_finite() || !gy.is_finite() || gx.hypot(gy) < 1e-7 {
                break;
            }
            px = (px - rate * gx).clamp(-half, half);
            py = (py - rate * gy).clamp(-half, half);
        }
        out.len() / 3
    }

    /// Grid mesh over `[-half, half]²`. The scalar buffer holds the slope
    /// `|∇f|` scaled to 0..1.
    pub fn mesh(&self, n: usize, half: f64, t: f64, mesh: &mut MeshBuffers, scalars: &mut Vec<f32>) -> SurfaceStats {
        mesh.clear();
        scalars.clear();
        let n = n.clamp(2, 400);
        let mut stats = SurfaceStats { z_min: f64::MAX, z_max: f64::MIN, grad_max: 0.0 };
        let limit = 1e4;
        for iy in 0..=n {
            for ix in 0..=n {
                let x = -half + 2.0 * half * ix as f64 / n as f64;
                let y = -half + 2.0 * half * iy as f64 / n as f64;
                let mut z = self.height(x, y, t);
                let (mut gx, mut gy) = self.gradient(x, y, t);
                if !z.is_finite() {
                    z = 0.0;
                }
                if !gx.is_finite() || !gy.is_finite() {
                    gx = 0.0;
                    gy = 0.0;
                }
                let z = z.clamp(-limit, limit);
                stats.z_min = stats.z_min.min(z);
                stats.z_max = stats.z_max.max(z);
                let g = gx.hypot(gy);
                stats.grad_max = stats.grad_max.max(g);
                let nrm = DVec3::new(-gx, -gy, 1.0).normalize();
                mesh.positions.extend_from_slice(&[x as f32, y as f32, z as f32]);
                mesh.normals.extend_from_slice(&[nrm.x as f32, nrm.y as f32, nrm.z as f32]);
                mesh.uvs.extend_from_slice(&[ix as f32 / n as f32, iy as f32 / n as f32]);
                scalars.push(g as f32);
            }
        }
        let inv = if stats.grad_max > 0.0 { 1.0 / stats.grad_max as f32 } else { 0.0 };
        for s in scalars.iter_mut() {
            *s *= inv;
        }
        let row = (n + 1) as u32;
        for iy in 0..n as u32 {
            for ix in 0..n as u32 {
                let a = iy * row + ix;
                mesh.indices.extend_from_slice(&[a, a + 1, a + row + 1, a, a + row + 1, a + row]);
            }
        }
        stats
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn binding_rules() {
        assert!(Bound::new("x^2 + y", &["x", "y"]).is_ok());
        assert!(Bound::new("z = x^2 + y^2", &["x", "y", "t"]).is_ok());
        let err = Bound::new("x + k", &["x", "y"]).unwrap_err();
        assert!(err.contains("unknown variable 'k'"));
        assert!(Bound::new("x +", &["x"]).is_err());
    }

    #[test]
    fn rotation_field_has_curl_and_no_divergence() {
        let f = VectorField::new("-y", "x", "0").unwrap();
        let p = DVec3::new(0.3, -1.2, 0.5);
        assert_eq!(f.eval(p, 0.0), DVec3::new(1.2, 0.3, 0.0));
        assert!(f.divergence(p, 0.0).abs() < 1e-12);
        assert!((f.curl(p, 0.0) - DVec3::new(0.0, 0.0, 2.0)).length() < 1e-12);
    }

    #[test]
    fn rk4_follows_a_circle() {
        let f = VectorField::new("-y", "x", "0").unwrap();
        let mut p = DVec3::new(1.0, 0.0, 0.0);
        let steps = 200;
        let dt = std::f64::consts::TAU / steps as f64;
        for _ in 0..steps {
            p = f.rk4(p, 0.0, dt);
        }
        // One full turn returns to the start; RK4 error is O(dt^4).
        assert!((p - DVec3::X).length() < 1e-6, "{p:?}");
    }

    #[test]
    fn rk4_matches_exponential_decay() {
        let f = VectorField::new("-x", "-2*y", "0").unwrap();
        let mut p = DVec3::new(1.0, 1.0, 0.0);
        for _ in 0..100 {
            p = f.rk4(p, 0.0, 0.01);
        }
        assert!((p.x - (-1f64).exp()).abs() < 1e-9 && (p.y - (-2f64).exp()).abs() < 1e-8);
    }

    #[test]
    fn time_dependent_field() {
        let f = VectorField::new("cos(t)", "0", "0").unwrap();
        let mut p = DVec3::ZERO;
        let mut t = 0.0;
        for _ in 0..100 {
            p = f.rk4(p, t, 0.01);
            t += 0.01;
        }
        assert!((p.x - 1f64.sin()).abs() < 1e-9);
    }

    #[test]
    fn flux_obeys_the_divergence_theorem() {
        // F = (x, y, z): div = 3, so flux through a sphere is 4 pi R^3.
        let f = VectorField::new("x", "y", "z").unwrap();
        let flux = f.flux_sphere(DVec3::new(0.5, -0.2, 0.1), 1.5, 48, 0.0);
        let expect = 4.0 * std::f64::consts::PI * 1.5f64.powi(3);
        assert!((flux - expect).abs() / expect < 1e-3, "{flux} vs {expect}");
        // A rotation has no net flux through a closed surface.
        let rot = VectorField::new("-y", "x", "0").unwrap();
        assert!(rot.flux_sphere(DVec3::ZERO, 2.0, 32, 0.0).abs() < 1e-9);
    }

    #[test]
    fn flux_through_a_square() {
        let f = VectorField::new("0", "0", "z").unwrap();
        // z = 1 plane, 2 x 2 square: integral of 1 dA = 4.
        assert!((f.flux_square(DVec3::new(0.0, 0.0, 1.0), DVec3::Z, 1.0, 16, 0.0) - 4.0).abs() < 1e-12);
        // Flipping the normal flips the sign.
        assert!((f.flux_square(DVec3::new(0.0, 0.0, 1.0), DVec3::NEG_Z, 1.0, 16, 0.0) + 4.0).abs() < 1e-12);
        // Field parallel to the surface: zero.
        assert_eq!(f.flux_square(DVec3::new(0.0, 0.0, 1.0), DVec3::X, 1.0, 16, 0.0), 0.0);
    }

    #[test]
    fn particles_stay_in_the_box_and_respawn() {
        let f = VectorField::new("x", "y", "z").unwrap(); // pushes everything out
        let mut ps = Particles::new(200, 3.0, 42);
        for k in 0..400 {
            ps.step(&f, k as f64 * 0.05, 0.05);
        }
        assert_eq!(ps.len(), 200);
        assert!(ps.positions.iter().all(|v| v.is_finite() && v.abs() <= 3.0));
        assert!(ps.speeds.iter().all(|v| v.is_finite()));
    }

    #[test]
    fn arrows_cover_the_lattice() {
        let f = VectorField::new("1", "0", "0").unwrap();
        let mut out = Vec::new();
        let max = arrows(&f, 4, 2.0, 0.0, &mut out);
        assert_eq!(out.len(), 64 * 6);
        assert_eq!(max, 1.0);
        assert_eq!(&out[0..6], &[-2.0, -2.0, -2.0, 1.0, 0.0, 0.0]);
    }

    #[test]
    fn surface_gradient_and_descent() {
        let s = Surface::new("z = (x - 1)^2 + 2 * (y + 0.5)^2").unwrap();
        assert_eq!(s.height(1.0, -0.5, 0.0), 0.0);
        let (gx, gy) = s.gradient(2.0, 0.5, 0.0);
        assert!((gx - 2.0).abs() < 1e-12 && (gy - 4.0).abs() < 1e-12);
        let mut path = Vec::new();
        let n = s.descend(-2.0, 2.0, 0.0, 0.1, 400, 4.0, &mut path);
        assert!(n > 10);
        let last = &path[path.len() - 3..];
        assert!((last[0] - 1.0).abs() < 1e-3 && (last[1] + 0.5).abs() < 1e-3 && last[2] < 1e-5);
        // Heights fall monotonically at a stable step size.
        let zs: Vec<f32> = path.chunks_exact(3).map(|p| p[2]).collect();
        assert!(zs.windows(2).all(|w| w[1] <= w[0] + 1e-6));
    }

    #[test]
    fn surface_mesh_layout() {
        let s = Surface::new("x^2 - y^2").unwrap();
        let mut m = MeshBuffers::default();
        let mut sc = Vec::new();
        let stats = s.mesh(8, 2.0, 0.0, &mut m, &mut sc);
        assert_eq!(m.vertex_count(), 81);
        assert_eq!(m.indices.len(), 8 * 8 * 6);
        assert_eq!(sc.len(), 81);
        assert_eq!((stats.z_min, stats.z_max), (-4.0, 4.0));
        assert!((stats.grad_max - 32f64.sqrt()).abs() < 1e-12);
        assert!(sc.iter().all(|v| (0.0..=1.0).contains(v)));
        // Saddle point is flat: centre vertex has zero slope and an upright normal.
        assert_eq!(sc[40], 0.0);
        assert_eq!(&m.normals[120..123], &[0.0, 0.0, 1.0]);
    }

    #[test]
    fn surface_survives_singularities() {
        let s = Surface::new("1 / (x * y)").unwrap();
        let mut m = MeshBuffers::default();
        let mut sc = Vec::new();
        s.mesh(4, 1.0, 0.0, &mut m, &mut sc);
        assert!(m.positions.iter().all(|v| v.is_finite()));
        assert!(m.normals.iter().all(|v| v.is_finite()));
        assert!(sc.iter().all(|v| v.is_finite()));
    }
}
