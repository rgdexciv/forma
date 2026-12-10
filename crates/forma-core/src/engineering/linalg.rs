//! 3x3 linear maps: eigenvalues (real and complex), eigenvectors, singular
//! values and point warping. Plus a compressed sparse row matrix with a
//! conjugate-gradient solver for large symmetric systems.

use nalgebra::Matrix3;
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Complex {
    pub re: f64,
    pub im: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct EigenSpace {
    pub value: f64,
    /// How many times the eigenvalue repeats as a root.
    pub multiplicity: usize,
    /// Unit vectors spanning the invariant directions.
    pub vectors: Vec<[f64; 3]>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Eigen3 {
    pub values: [Complex; 3],
    pub real: Vec<EigenSpace>,
    pub det: f64,
    pub trace: f64,
    pub singular: [f64; 3],
}

/// Roots of `x³ + a x² + b x + c`.
pub fn cubic_roots(a: f64, b: f64, c: f64) -> [Complex; 3] {
    let shift = a / 3.0;
    let p = b - a * a / 3.0;
    let q = 2.0 * a * a * a / 27.0 - a * b / 3.0 + c;
    let scale = 1.0 + a.abs().powi(3) + b.abs().powf(1.5) + c.abs();
    let disc = q * q / 4.0 + p * p * p / 27.0;
    let real = |x: f64| Complex { re: x, im: 0.0 };
    let poly = |x: f64| ((x + a) * x + b) * x + c;
    let dpoly = |x: f64| (3.0 * x + 2.0 * a) * x + b;
    let polish = |mut x: f64| {
        for _ in 0..6 {
            let d = dpoly(x);
            if d.abs() < 1e-14 * scale {
                break;
            }
            let step = poly(x) / d;
            if !step.is_finite() {
                break;
            }
            x -= step;
        }
        x
    };

    if disc > 1e-13 * scale * scale {
        let s = disc.sqrt();
        let u = (-q / 2.0 + s).cbrt();
        let v = (-q / 2.0 - s).cbrt();
        let x = polish(u + v - shift);
        // Deflate to the remaining quadratic x² + m x + n.
        let m = a + x;
        let n = b + x * m;
        let d = m * m - 4.0 * n;
        if d >= 0.0 {
            let r = d.sqrt();
            return [real(x), real((-m + r) / 2.0), real((-m - r) / 2.0)];
        }
        let im = (-d).sqrt() / 2.0;
        return [real(x), Complex { re: -m / 2.0, im }, Complex { re: -m / 2.0, im: -im }];
    }
    if p.abs() < 1e-12 * scale {
        let x = -shift;
        return [real(x), real(x), real(x)];
    }
    let r = 2.0 * (-p / 3.0).max(0.0).sqrt();
    let arg = (3.0 * q / (p * r)).clamp(-1.0, 1.0);
    let phi = arg.acos() / 3.0;
    let mut out = [0.0; 3];
    for (k, o) in out.iter_mut().enumerate() {
        *o = polish(r * (phi - std::f64::consts::TAU * k as f64 / 3.0).cos() - shift);
    }
    out.sort_by(|x, y| y.total_cmp(x));
    [real(out[0]), real(out[1]), real(out[2])]
}

fn canonical(mut v: [f64; 3]) -> [f64; 3] {
    // Largest component positive, so results do not flip sign between calls.
    let mut k = 0;
    for i in 1..3 {
        if v[i].abs() > v[k].abs() + 1e-12 {
            k = i;
        }
    }
    if v[k] < 0.0 {
        v = [-v[0], -v[1], -v[2]];
    }
    for x in v.iter_mut() {
        if x.abs() < 1e-9 {
            *x = 0.0;
        }
    }
    v
}

/// Unit vectors spanning the null space of `m`, at least `want` of them.
fn null_space(m: &Matrix3<f64>, want: usize) -> Vec<[f64; 3]> {
    let svd = m.svd(false, true);
    let vt = svd.v_t.expect("v_t requested");
    let mut order: Vec<usize> = (0..3).collect();
    order.sort_by(|&i, &j| svd.singular_values[i].total_cmp(&svd.singular_values[j]));
    let top = svd.singular_values.iter().cloned().fold(0.0, f64::max).max(1.0);
    let mut out = Vec::new();
    for (rank, &i) in order.iter().enumerate() {
        let small = svd.singular_values[i] < 1e-7 * top;
        if small || rank < want.min(1) {
            out.push(canonical([vt[(i, 0)], vt[(i, 1)], vt[(i, 2)]]));
        }
    }
    out
}

/// Full eigen-analysis of a row-major 3x3 matrix.
pub fn eigen3(m: [f64; 9]) -> Eigen3 {
    let a = Matrix3::new(m[0], m[1], m[2], m[3], m[4], m[5], m[6], m[7], m[8]);
    let trace = a.trace();
    let det = a.determinant();
    let minors = m[0] * m[4] - m[1] * m[3] + m[0] * m[8] - m[2] * m[6] + m[4] * m[8] - m[5] * m[7];
    let values = cubic_roots(-trace, minors, -det);

    let mut real: Vec<EigenSpace> = Vec::new();
    for v in values.iter().filter(|v| v.im == 0.0) {
        let tol = 1e-6 * (1.0 + v.re.abs());
        if let Some(space) = real.iter_mut().find(|s| (s.value - v.re).abs() < tol) {
            space.multiplicity += 1;
            continue;
        }
        real.push(EigenSpace { value: v.re, multiplicity: 1, vectors: Vec::new() });
    }
    // A repeated root is only located to about sqrt(machine epsilon), and
    // the cubic itself is too flat there to refine it. A double root is a
    // simple root of the derivative, a triple root of the second derivative:
    // both have closed forms.
    for space in real.iter_mut().filter(|s| s.multiplicity > 1) {
        if space.multiplicity >= 3 {
            space.value = trace / 3.0;
            continue;
        }
        let disc = (4.0 * trace * trace - 12.0 * minors).max(0.0).sqrt();
        let r1 = (2.0 * trace + disc) / 6.0;
        let r2 = (2.0 * trace - disc) / 6.0;
        space.value = if (r1 - space.value).abs() < (r2 - space.value).abs() { r1 } else { r2 };
    }
    for space in real.iter_mut() {
        let shifted = a - Matrix3::identity() * space.value;
        space.vectors = null_space(&shifted, 1);
        space.vectors.truncate(space.multiplicity.max(1));
    }

    let sv = a.svd(false, false).singular_values;
    let mut singular = [sv[0], sv[1], sv[2]];
    singular.sort_by(|x, y| y.total_cmp(x));
    Eigen3 { values, real, det, trace, singular }
}

/// Blend from the identity (`k = 0`) to `m` (`k = 1`), row-major.
pub fn blend(m: &[f64; 9], k: f64) -> [f64; 9] {
    let id = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
    let mut out = [0.0; 9];
    for i in 0..9 {
        out[i] = id[i] + (m[i] - id[i]) * k;
    }
    out
}

/// Apply a row-major 3x3 matrix to packed xyz points.
pub fn warp_points(m: &[f64; 9], src: &[f32], dst: &mut Vec<f32>) {
    dst.resize(src.len(), 0.0);
    for (s, d) in src.chunks_exact(3).zip(dst.chunks_exact_mut(3)) {
        let (x, y, z) = (s[0] as f64, s[1] as f64, s[2] as f64);
        d[0] = (m[0] * x + m[1] * y + m[2] * z) as f32;
        d[1] = (m[3] * x + m[4] * y + m[5] * z) as f32;
        d[2] = (m[6] * x + m[7] * y + m[8] * z) as f32;
    }
}

// --------------------------------------------------------------- sparse --

/// Compressed sparse row matrix.
#[derive(Debug, Clone)]
pub struct Csr {
    pub n: usize,
    pub row_ptr: Vec<usize>,
    pub col_idx: Vec<usize>,
    pub vals: Vec<f64>,
}

impl Csr {
    /// Build from `(row, col, value)` triplets; duplicates are summed.
    pub fn from_triplets(n: usize, mut t: Vec<(usize, usize, f64)>) -> Csr {
        t.sort_by(|a, b| (a.0, a.1).cmp(&(b.0, b.1)));
        let mut row_ptr = vec![0; n + 1];
        let mut col_idx = Vec::with_capacity(t.len());
        let mut vals: Vec<f64> = Vec::with_capacity(t.len());
        let mut last: Option<(usize, usize)> = None;
        for (r, c, v) in t {
            if last == Some((r, c)) {
                *vals.last_mut().unwrap() += v;
            } else {
                col_idx.push(c);
                vals.push(v);
                row_ptr[r + 1] += 1;
                last = Some((r, c));
            }
        }
        for i in 0..n {
            row_ptr[i + 1] += row_ptr[i];
        }
        Csr { n, row_ptr, col_idx, vals }
    }

    pub fn mul(&self, x: &[f64], y: &mut [f64]) {
        for r in 0..self.n {
            let mut s = 0.0;
            for k in self.row_ptr[r]..self.row_ptr[r + 1] {
                s += self.vals[k] * x[self.col_idx[k]];
            }
            y[r] = s;
        }
    }

    pub fn diagonal(&self) -> Vec<f64> {
        (0..self.n)
            .map(|r| (self.row_ptr[r]..self.row_ptr[r + 1]).find(|&k| self.col_idx[k] == r).map_or(0.0, |k| self.vals[k]))
            .collect()
    }
}

/// Jacobi-preconditioned conjugate gradient for a symmetric positive
/// definite system. `None` when it does not converge (the matrix is not SPD).
pub fn conjugate_gradient(a: &Csr, b: &[f64], tol: f64, max_iter: usize) -> Option<Vec<f64>> {
    let n = a.n;
    let diag = a.diagonal();
    if diag.iter().any(|d| *d <= 0.0 || !d.is_finite()) {
        return None;
    }
    let mut x = vec![0.0; n];
    let mut r = b.to_vec();
    let mut z: Vec<f64> = r.iter().zip(&diag).map(|(r, d)| r / d).collect();
    let mut p = z.clone();
    let mut ap = vec![0.0; n];
    let bnorm = b.iter().map(|v| v * v).sum::<f64>().sqrt();
    if bnorm == 0.0 {
        return Some(x);
    }
    let mut rz: f64 = r.iter().zip(&z).map(|(a, b)| a * b).sum();
    for _ in 0..max_iter {
        a.mul(&p, &mut ap);
        let pap: f64 = p.iter().zip(&ap).map(|(a, b)| a * b).sum();
        if pap <= 0.0 || !pap.is_finite() {
            return None;
        }
        let alpha = rz / pap;
        for i in 0..n {
            x[i] += alpha * p[i];
            r[i] -= alpha * ap[i];
        }
        let rnorm = r.iter().map(|v| v * v).sum::<f64>().sqrt();
        if rnorm <= tol * bnorm {
            return Some(x);
        }
        for i in 0..n {
            z[i] = r[i] / diag[i];
        }
        let rz_new: f64 = r.iter().zip(&z).map(|(a, b)| a * b).sum();
        let beta = rz_new / rz;
        rz = rz_new;
        for i in 0..n {
            p[i] = z[i] + beta * p[i];
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apply(m: &[f64; 9], v: &[f64; 3]) -> [f64; 3] {
        [m[0] * v[0] + m[1] * v[1] + m[2] * v[2], m[3] * v[0] + m[4] * v[1] + m[5] * v[2], m[6] * v[0] + m[7] * v[1] + m[8] * v[2]]
    }

    fn check_pairs(m: [f64; 9]) -> Eigen3 {
        let e = eigen3(m);
        for space in &e.real {
            assert!(!space.vectors.is_empty(), "no vector for {}", space.value);
            for v in &space.vectors {
                let av = apply(&m, v);
                for k in 0..3 {
                    assert!((av[k] - space.value * v[k]).abs() < 1e-6, "A v != lambda v for {:?} {:?}", space.value, v);
                }
                let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
                assert!((len - 1.0).abs() < 1e-9);
            }
        }
        e
    }

    #[test]
    fn cubic_with_three_real_roots() {
        // (x - 1)(x - 2)(x - 3)
        let r = cubic_roots(-6.0, 11.0, -6.0);
        assert!(r.iter().all(|c| c.im == 0.0));
        assert!((r[0].re - 3.0).abs() < 1e-10 && (r[1].re - 2.0).abs() < 1e-10 && (r[2].re - 1.0).abs() < 1e-10);
    }

    #[test]
    fn cubic_with_complex_pair() {
        // (x - 2)(x² + 1)
        let r = cubic_roots(-2.0, 1.0, -2.0);
        assert!((r[0].re - 2.0).abs() < 1e-10 && r[0].im == 0.0);
        assert!(r[1].re.abs() < 1e-10 && (r[1].im - 1.0).abs() < 1e-10);
        assert!((r[2].im + 1.0).abs() < 1e-10);
    }

    #[test]
    fn diagonal_scaling() {
        let e = check_pairs([2.0, 0.0, 0.0, 0.0, 3.0, 0.0, 0.0, 0.0, 0.5]);
        assert_eq!(e.real.len(), 3);
        assert!((e.det - 3.0).abs() < 1e-12);
        let big = e.real.iter().find(|s| (s.value - 3.0).abs() < 1e-9).unwrap();
        assert_eq!(big.vectors[0], [0.0, 1.0, 0.0]);
        assert!((e.singular[0] - 3.0).abs() < 1e-9 && (e.singular[2] - 0.5).abs() < 1e-9);
    }

    #[test]
    fn symmetric_matrix_has_orthogonal_axes() {
        let m = [2.0, 1.0, 0.0, 1.0, 2.0, 0.0, 0.0, 0.0, 1.0];
        let e = check_pairs(m);
        let mut vals: Vec<f64> = e.real.iter().flat_map(|s| std::iter::repeat(s.value).take(s.multiplicity)).collect();
        vals.sort_by(f64::total_cmp);
        assert!((vals[0] - 1.0).abs() < 1e-9 && (vals[1] - 1.0).abs() < 1e-9 && (vals[2] - 3.0).abs() < 1e-9);
        // Repeated eigenvalue 1 spans a plane: two vectors.
        let plane = e.real.iter().find(|s| (s.value - 1.0).abs() < 1e-6).unwrap();
        assert_eq!(plane.multiplicity, 2);
        assert_eq!(plane.vectors.len(), 2);
        let axis = e.real.iter().find(|s| (s.value - 3.0).abs() < 1e-6).unwrap();
        let s = std::f64::consts::FRAC_1_SQRT_2;
        assert!((axis.vectors[0][0] - s).abs() < 1e-9 && (axis.vectors[0][1] - s).abs() < 1e-9);
    }

    #[test]
    fn shear_has_one_direction_despite_a_double_root() {
        // Defective: eigenvalue 1 three times, but x-shear leaves only a plane's worth... one line in xy.
        let e = check_pairs([1.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 2.0]);
        let one = e.real.iter().find(|s| (s.value - 1.0).abs() < 1e-6).unwrap();
        assert_eq!(one.multiplicity, 2);
        assert_eq!(one.vectors.len(), 1);
        assert_eq!(one.vectors[0], [1.0, 0.0, 0.0]);
    }

    #[test]
    fn rotation_keeps_only_its_axis() {
        let (s, c) = 0.7f64.sin_cos();
        let e = check_pairs([c, -s, 0.0, s, c, 0.0, 0.0, 0.0, 1.0]);
        assert_eq!(e.real.len(), 1);
        assert_eq!(e.real[0].vectors[0], [0.0, 0.0, 1.0]);
        let complex: Vec<&Complex> = e.values.iter().filter(|v| v.im != 0.0).collect();
        assert_eq!(complex.len(), 2);
        assert!((complex[0].re - c).abs() < 1e-9 && (complex[0].im.abs() - s).abs() < 1e-9);
        assert!((e.det - 1.0).abs() < 1e-12);
    }

    #[test]
    fn identity_and_singular() {
        let e = check_pairs([1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]);
        assert_eq!(e.real.len(), 1);
        assert_eq!(e.real[0].multiplicity, 3);
        assert_eq!(e.real[0].vectors.len(), 3);

        // Projection onto the xy plane squashes z.
        let e = check_pairs([1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0]);
        assert_eq!(e.det, 0.0);
        assert!(e.real.iter().any(|s| s.value.abs() < 1e-9 && s.vectors[0] == [0.0, 0.0, 1.0]));
    }

    #[test]
    fn general_matrix() {
        check_pairs([4.0, 1.0, 2.0, 0.5, 3.0, 1.0, 2.0, 1.0, 5.0]);
        check_pairs([1.0, 2.0, 3.0, 0.0, 4.0, 5.0, 0.0, 0.0, 6.0]);
    }

    #[test]
    fn warp_and_blend() {
        let m = [2.0, 0.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 1.0];
        let mut out = Vec::new();
        warp_points(&m, &[1.0, 1.0, 1.0, 0.0, 2.0, 3.0], &mut out);
        assert_eq!(out, vec![2.0, 2.0, 1.0, 0.0, 5.0, 3.0]);
        assert_eq!(blend(&m, 0.0), [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]);
        assert_eq!(blend(&m, 1.0), m);
        assert_eq!(blend(&m, 0.5)[0], 1.5);
    }

    #[test]
    fn conjugate_gradient_solves_a_laplacian() {
        // 1D Poisson: tridiagonal [-1, 2, -1].
        let n = 50;
        let mut t = Vec::new();
        for i in 0..n {
            t.push((i, i, 1.0));
            t.push((i, i, 1.0)); // duplicates are summed
            if i > 0 {
                t.push((i, i - 1, -1.0));
            }
            if i + 1 < n {
                t.push((i, i + 1, -1.0));
            }
        }
        let a = Csr::from_triplets(n, t);
        let truth: Vec<f64> = (0..n).map(|i| (i as f64 * 0.3).sin()).collect();
        let mut b = vec![0.0; n];
        a.mul(&truth, &mut b);
        let x = conjugate_gradient(&a, &b, 1e-12, 500).unwrap();
        for i in 0..n {
            assert!((x[i] - truth[i]).abs() < 1e-8);
        }
        // Not positive definite: refuses.
        let bad = Csr::from_triplets(2, vec![(0, 0, 1.0), (1, 1, -1.0)]);
        assert!(conjugate_gradient(&bad, &[1.0, 1.0], 1e-10, 50).is_none());
    }
}
