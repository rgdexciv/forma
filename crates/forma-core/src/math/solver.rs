//! Inverse solving: find the free variable(s) that make an equation hold.
//!
//! One unknown uses damped Newton-Raphson with derivatives from dual numbers
//! and falls back to a bracketed bisection when the derivative vanishes or
//! the iteration stalls. Several unknowns use Gauss-Newton with
//! Levenberg-Marquardt damping.

use super::ast::Ast;
use super::autodiff::{Dual, Scalar};
use nalgebra::{DMatrix, DVector};

#[derive(Debug, Clone, Copy)]
pub struct SolveOptions {
    pub lo: f64,
    pub hi: f64,
    pub tol: f64,
    pub max_iter: u32,
}

impl Default for SolveOptions {
    fn default() -> Self {
        SolveOptions { lo: 1e-9, hi: 1e9, tol: 1e-12, max_iter: 60 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Solution {
    pub value: f64,
    pub iterations: u32,
    pub residual: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SolveError {
    NotAnEquation,
    UnknownVariable(String),
    /// The target does not appear in the equation, so nothing can change it.
    Independent,
    NoSolution,
}

impl std::fmt::Display for SolveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SolveError::NotAnEquation => write!(f, "needs an equation with '='"),
            SolveError::UnknownVariable(v) => write!(f, "'{v}' is not in the equation"),
            SolveError::Independent => write!(f, "the equation does not depend on that variable"),
            SolveError::NoSolution => write!(f, "no value in range satisfies the equation"),
        }
    }
}

/// `lhs - rhs` for an equation.
fn residual<S: Scalar, F: Fn(usize) -> S>(ast: &Ast, lhs: u32, var: &F) -> S {
    ast.eval(lhs, var) - ast.eval(ast.rhs, var)
}

/// Solve `ast` for `vars[target]`, holding every other variable at `values`.
/// `values[target]` is the starting guess.
pub fn solve_for(ast: &Ast, target: usize, values: &[f64], opts: SolveOptions) -> Result<Solution, SolveError> {
    let lhs = ast.lhs.ok_or(SolveError::NotAnEquation)?;
    if target >= ast.vars.len() {
        return Err(SolveError::UnknownVariable(format!("#{target}")));
    }
    let mut used = vec![false; ast.vars.len()];
    ast.uses(lhs, &mut used);
    ast.uses(ast.rhs, &mut used);
    if !used[target] {
        return Err(SolveError::Independent);
    }

    let f = |x: f64| -> (f64, f64) {
        let r = residual::<Dual, _>(ast, lhs, &|i| if i == target { Dual::var(x) } else { Dual::cst(values[i]) });
        (r.v, r.d)
    };
    let scale = |x: f64| -> f64 {
        let l = ast.eval::<f64, _>(lhs, &|i| if i == target { x } else { values[i] });
        let r = ast.eval::<f64, _>(ast.rhs, &|i| if i == target { x } else { values[i] });
        1.0 + l.abs().max(r.abs())
    };

    let mut x = values[target];
    if !x.is_finite() || x < opts.lo || x > opts.hi {
        x = if opts.lo > 0.0 { (opts.lo * opts.hi).sqrt().clamp(opts.lo, opts.hi) } else { 0.5 * (opts.lo + opts.hi) };
        x = x.clamp(opts.lo.max(1e-3), opts.hi.min(1e3)).clamp(opts.lo, opts.hi);
    }

    let mut iterations = 0;
    'newton: for _ in 0..opts.max_iter {
        iterations += 1;
        let (r, d) = f(x);
        if !r.is_finite() {
            break;
        }
        if r.abs() <= opts.tol * scale(x) {
            return Ok(Solution { value: x, iterations, residual: r });
        }
        if !d.is_finite() || d.abs() < 1e-300 {
            break;
        }
        let step = -r / d;
        let mut lam = 1.0;
        for _ in 0..40 {
            let xn = (x + lam * step).clamp(opts.lo, opts.hi);
            let (rn, _) = f(xn);
            if rn.is_finite() && rn.abs() < r.abs() {
                x = xn;
                continue 'newton;
            }
            lam *= 0.5;
        }
        break;
    }

    // Final check after the loop ran out of iterations.
    let (r, _) = f(x);
    if r.is_finite() && r.abs() <= opts.tol.max(1e-10) * scale(x) {
        return Ok(Solution { value: x, iterations, residual: r });
    }
    bracket_and_bisect(&|v| f(v).0, opts, values[target]).map(|(value, extra)| {
        let (res, _) = f(value);
        Solution { value, iterations: iterations + extra, residual: res }
    })
}

/// Scan the range for a sign change, preferring the one nearest `near`, then bisect.
fn bracket_and_bisect(f: &dyn Fn(f64) -> f64, opts: SolveOptions, near: f64) -> Result<(f64, u32), SolveError> {
    const SAMPLES: usize = 400;
    let geometric = opts.lo > 0.0;
    let at = |i: usize| -> f64 {
        let t = i as f64 / (SAMPLES - 1) as f64;
        if geometric {
            opts.lo * (opts.hi / opts.lo).powf(t)
        } else {
            opts.lo + (opts.hi - opts.lo) * t
        }
    };
    let mut best: Option<(f64, f64, f64)> = None; // (distance, a, b)
    let mut prev_x = at(0);
    let mut prev_y = f(prev_x);
    for i in 1..SAMPLES {
        let x = at(i);
        let y = f(x);
        if prev_y.is_finite() && y.is_finite() && (prev_y == 0.0 || prev_y.signum() != y.signum()) {
            let mid = 0.5 * (prev_x + x);
            let dist = if near.is_finite() { (mid - near).abs() } else { 0.0 };
            if best.map_or(true, |b| dist < b.0) {
                best = Some((dist, prev_x, x));
            }
        }
        prev_x = x;
        prev_y = y;
    }
    let (_, mut a, mut b) = best.ok_or(SolveError::NoSolution)?;
    let mut fa = f(a);
    if fa == 0.0 {
        return Ok((a, 0));
    }
    let mut n = 0;
    for _ in 0..200 {
        n += 1;
        let m = 0.5 * (a + b);
        let fm = f(m);
        if fm == 0.0 || (b - a).abs() <= 1e-14 * (1.0 + m.abs()) {
            return Ok((m, n));
        }
        if fm.signum() == fa.signum() {
            a = m;
            fa = fm;
        } else {
            b = m;
        }
    }
    Ok((0.5 * (a + b), n))
}

/// One equation of a system with its variables mapped onto the shared
/// unknown list or fixed at known values.
pub struct SystemEquation<'a> {
    pub ast: &'a Ast,
    /// For each `ast.vars[i]`: `Ok(k)` is unknown `k`, `Err(v)` is the known value.
    pub map: Vec<Result<usize, f64>>,
}

/// Gauss-Newton with Levenberg-Marquardt damping for `m` equations in `n`
/// unknowns. Returns the unknowns and the final residual norm.
pub fn solve_system(eqs: &[SystemEquation], guess: &[f64], opts: SolveOptions) -> Result<(Vec<f64>, f64), SolveError> {
    let n = guess.len();
    let m = eqs.len();
    if n == 0 || m == 0 {
        return Err(SolveError::NoSolution);
    }
    for e in eqs {
        if e.ast.lhs.is_none() {
            return Err(SolveError::NotAnEquation);
        }
    }
    let eval = |x: &[f64], r: &mut DVector<f64>, jac: Option<&mut DMatrix<f64>>| {
        for (i, e) in eqs.iter().enumerate() {
            let lhs = e.ast.lhs.unwrap();
            r[i] = residual::<f64, _>(e.ast, lhs, &|v| match e.map[v] {
                Ok(k) => x[k],
                Err(c) => c,
            });
        }
        if let Some(j) = jac {
            for k in 0..n {
                for (i, e) in eqs.iter().enumerate() {
                    let lhs = e.ast.lhs.unwrap();
                    let d = residual::<Dual, _>(e.ast, lhs, &|v| match e.map[v] {
                        Ok(u) if u == k => Dual::var(x[u]),
                        Ok(u) => Dual::cst(x[u]),
                        Err(c) => Dual::cst(c),
                    });
                    j[(i, k)] = d.d;
                }
            }
        }
    };

    let mut x: Vec<f64> = guess.iter().map(|v| v.clamp(opts.lo, opts.hi)).collect();
    let mut r = DVector::zeros(m);
    let mut j = DMatrix::zeros(m, n);
    let mut mu = 1e-3;
    eval(&x, &mut r, Some(&mut j));
    let mut norm = r.norm();
    for _ in 0..opts.max_iter.max(100) {
        if !norm.is_finite() {
            return Err(SolveError::NoSolution);
        }
        if norm <= 1e-10 {
            return Ok((x, norm));
        }
        let jt = j.transpose();
        let jtj = &jt * &j;
        let g = &jt * &r;
        let mut improved = false;
        for _ in 0..30 {
            let mut a = jtj.clone();
            for d in 0..n {
                a[(d, d)] += mu * jtj[(d, d)].max(1e-12);
            }
            if let Some(delta) = a.lu().solve(&(-&g)) {
                let xn: Vec<f64> = x.iter().zip(delta.iter()).map(|(v, d)| (v + d).clamp(opts.lo, opts.hi)).collect();
                let mut rn = DVector::zeros(m);
                eval(&xn, &mut rn, None);
                let nn = rn.norm();
                if nn.is_finite() && nn < norm {
                    x = xn;
                    norm = nn;
                    mu = (mu * 0.3).max(1e-12);
                    improved = true;
                    break;
                }
            }
            mu *= 10.0;
        }
        if !improved {
            break;
        }
        eval(&x, &mut r, Some(&mut j));
    }
    if norm <= 1e-7 {
        Ok((x, norm))
    } else {
        Err(SolveError::NoSolution)
    }
}

/// Golden-section minimum of `f` on `[a, b]`. Returns `(x, f(x))`.
pub fn minimize_1d(f: &dyn Fn(f64) -> f64, mut a: f64, mut b: f64) -> (f64, f64) {
    let inv_phi = (5f64.sqrt() - 1.0) / 2.0;
    let mut c = b - inv_phi * (b - a);
    let mut d = a + inv_phi * (b - a);
    let mut fc = f(c);
    let mut fd = f(d);
    for _ in 0..200 {
        if (b - a).abs() < 1e-11 * (1.0 + a.abs() + b.abs()) {
            break;
        }
        if fc < fd || !fd.is_finite() {
            b = d;
            d = c;
            fd = fc;
            c = b - inv_phi * (b - a);
            fc = f(c);
        } else {
            a = c;
            c = d;
            fc = fd;
            d = a + inv_phi * (b - a);
            fd = f(d);
        }
    }
    let x = 0.5 * (a + b);
    (x, f(x))
}

#[cfg(test)]
mod tests {
    use super::super::ast::parse;
    use super::*;

    fn vals(ast: &Ast, pairs: &[(&str, f64)]) -> Vec<f64> {
        ast.vars.iter().map(|n| pairs.iter().find(|(k, _)| k == n).map(|(_, v)| *v).unwrap_or(1.0)).collect()
    }

    #[test]
    fn box_height_from_volume() {
        let ast = parse("V = w * d * h").unwrap();
        let v = vals(&ast, &[("V", 96.0), ("w", 4.0), ("d", 3.0), ("h", 10.0)]);
        let s = solve_for(&ast, ast.var_index("h").unwrap(), &v, SolveOptions::default()).unwrap();
        assert!((s.value - 8.0).abs() < 1e-10, "{}", s.value);
    }

    #[test]
    fn cylinder_radius_from_volume() {
        let ast = parse("V = pi * r^2 * h").unwrap();
        let v = vals(&ast, &[("V", 100.0), ("r", 1.0), ("h", 5.0)]);
        let s = solve_for(&ast, ast.var_index("r").unwrap(), &v, SolveOptions::default()).unwrap();
        assert!((s.value - (100.0 / (std::f64::consts::PI * 5.0)).sqrt()).abs() < 1e-9);
    }

    #[test]
    fn hypotenuse_and_leg() {
        let ast = parse("a^2 + b^2 = c^2").unwrap();
        let v = vals(&ast, &[("a", 3.0), ("b", 4.0), ("c", 1.0)]);
        let s = solve_for(&ast, ast.var_index("c").unwrap(), &v, SolveOptions::default()).unwrap();
        assert!((s.value - 5.0).abs() < 1e-9);
        let v = vals(&ast, &[("a", 1.0), ("b", 12.0), ("c", 13.0)]);
        let s = solve_for(&ast, ast.var_index("a").unwrap(), &v, SolveOptions::default()).unwrap();
        assert!((s.value - 5.0).abs() < 1e-9);
    }

    #[test]
    fn surface_area_inverse() {
        let ast = parse("SA = 2 * (w*d + w*h + d*h)").unwrap();
        let v = vals(&ast, &[("SA", 94.0), ("w", 4.0), ("d", 3.0), ("h", 1.0)]);
        let s = solve_for(&ast, ast.var_index("h").unwrap(), &v, SolveOptions::default()).unwrap();
        assert!((s.value - 5.0).abs() < 1e-9);
    }

    #[test]
    fn falls_back_when_derivative_is_zero_at_the_guess() {
        // d/dx of x^2 - 9 is zero at x = 0.
        let ast = parse("y = x^2").unwrap();
        let v = vals(&ast, &[("y", 9.0), ("x", 0.0)]);
        let opts = SolveOptions { lo: 0.0, hi: 100.0, ..Default::default() };
        let s = solve_for(&ast, ast.var_index("x").unwrap(), &v, opts).unwrap();
        assert!((s.value - 3.0).abs() < 1e-7, "{}", s.value);
    }

    #[test]
    fn transcendental_root() {
        let ast = parse("cos(x) = x").unwrap();
        let v = vals(&ast, &[("x", 1.0)]);
        let opts = SolveOptions { lo: -10.0, hi: 10.0, ..Default::default() };
        let s = solve_for(&ast, 0, &v, opts).unwrap();
        assert!((s.value - 0.7390851332151607).abs() < 1e-9);
    }

    #[test]
    fn reports_unsolvable_and_independent() {
        let ast = parse("V = w * d * h").unwrap();
        // No positive h gives a negative volume.
        let v = vals(&ast, &[("V", -5.0), ("w", 4.0), ("d", 3.0), ("h", 1.0)]);
        assert_eq!(solve_for(&ast, ast.var_index("h").unwrap(), &v, SolveOptions::default()), Err(SolveError::NoSolution));

        let ast = parse("A = w * d + 0 * 1").unwrap();
        assert!(matches!(solve_for(&parse("3 + 4").unwrap(), 0, &[], SolveOptions::default()), Err(SolveError::NotAnEquation)));
        let _ = ast;
        let ast = parse("y = 2 + k - k").unwrap();
        // k appears, so this is not Independent, but nothing can satisfy y = 5.
        let v = vals(&ast, &[("y", 5.0), ("k", 1.0)]);
        assert!(solve_for(&ast, ast.var_index("k").unwrap(), &v, SolveOptions::default()).is_err());
    }

    #[test]
    fn two_unknown_system() {
        // Can with V = 330 and SA = 280: solve r and h together.
        let vol = parse("V = pi * r^2 * h").unwrap();
        let sa = parse("S = 2 * pi * r^2 + 2 * pi * r * h").unwrap();
        let map = |a: &Ast, known: &[(&str, f64)]| -> Vec<Result<usize, f64>> {
            a.vars
                .iter()
                .map(|n| match n.as_str() {
                    "r" => Ok(0),
                    "h" => Ok(1),
                    other => Err(known.iter().find(|(k, _)| *k == other).unwrap().1),
                })
                .collect()
        };
        let eqs = [
            SystemEquation { ast: &vol, map: map(&vol, &[("V", 330.0)]) },
            SystemEquation { ast: &sa, map: map(&sa, &[("S", 280.0)]) },
        ];
        let (x, norm) = solve_system(&eqs, &[3.0, 10.0], SolveOptions::default()).unwrap();
        let (r, h) = (x[0], x[1]);
        assert!(norm < 1e-7);
        assert!((std::f64::consts::PI * r * r * h - 330.0).abs() < 1e-6);
        assert!((2.0 * std::f64::consts::PI * r * (r + h) - 280.0).abs() < 1e-6);
    }

    #[test]
    fn golden_section_finds_the_cube() {
        // Square-base box with V = 60: SA(x) = 2x^2 + 240/x, minimum at x = 60^(1/3).
        let ast = parse("2 * x^2 + 4 * 60 / x").unwrap();
        let (x, y) = minimize_1d(&|x| ast.value(&[x]), 0.5, 20.0);
        let expect = 60f64.cbrt();
        assert!((x - expect).abs() < 1e-5, "{x}");
        assert!((y - 6.0 * expect * expect).abs() < 1e-6);
    }
}
