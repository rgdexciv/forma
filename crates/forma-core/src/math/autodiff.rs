//! Forward-mode automatic differentiation with dual numbers.
//!
//! `Scalar` is the numeric interface the AST evaluator is generic over, so the
//! same expression tree evaluates to a plain `f64` or to a value plus its
//! derivative without a second code path.

use std::ops::{Add, Div, Mul, Neg, Sub};

pub trait Scalar:
    Copy
    + Add<Output = Self>
    + Sub<Output = Self>
    + Mul<Output = Self>
    + Div<Output = Self>
    + Neg<Output = Self>
{
    fn cst(v: f64) -> Self;
    fn val(self) -> f64;
    fn sin(self) -> Self;
    fn cos(self) -> Self;
    fn tan(self) -> Self;
    fn asin(self) -> Self;
    fn acos(self) -> Self;
    fn atan(self) -> Self;
    fn sqrt(self) -> Self;
    fn abs(self) -> Self;
    fn exp(self) -> Self;
    fn ln(self) -> Self;
    /// Power with a constant exponent. Valid for negative bases.
    fn powc(self, n: f64) -> Self;
    fn powf(self, o: Self) -> Self;
    fn atan2(self, o: Self) -> Self;
    fn min(self, o: Self) -> Self;
    fn max(self, o: Self) -> Self;
}

impl Scalar for f64 {
    fn cst(v: f64) -> Self {
        v
    }
    fn val(self) -> f64 {
        self
    }
    fn sin(self) -> Self {
        f64::sin(self)
    }
    fn cos(self) -> Self {
        f64::cos(self)
    }
    fn tan(self) -> Self {
        f64::tan(self)
    }
    fn asin(self) -> Self {
        f64::asin(self)
    }
    fn acos(self) -> Self {
        f64::acos(self)
    }
    fn atan(self) -> Self {
        f64::atan(self)
    }
    fn sqrt(self) -> Self {
        f64::sqrt(self)
    }
    fn abs(self) -> Self {
        f64::abs(self)
    }
    fn exp(self) -> Self {
        f64::exp(self)
    }
    fn ln(self) -> Self {
        f64::ln(self)
    }
    fn powc(self, n: f64) -> Self {
        pow_const(self, n)
    }
    fn powf(self, o: Self) -> Self {
        f64::powf(self, o)
    }
    fn atan2(self, o: Self) -> Self {
        f64::atan2(self, o)
    }
    fn min(self, o: Self) -> Self {
        f64::min(self, o)
    }
    fn max(self, o: Self) -> Self {
        f64::max(self, o)
    }
}

/// `x^n` using integer powers when `n` is a whole number, so `(-2)^2 = 4`.
fn pow_const(x: f64, n: f64) -> f64 {
    if n.fract() == 0.0 && n.abs() <= 64.0 {
        x.powi(n as i32)
    } else {
        x.powf(n)
    }
}

/// A value and its derivative with respect to one seeded variable.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Dual {
    pub v: f64,
    pub d: f64,
}

impl Dual {
    pub const fn new(v: f64, d: f64) -> Self {
        Dual { v, d }
    }
    /// The variable being differentiated: derivative 1.
    pub const fn var(v: f64) -> Self {
        Dual { v, d: 1.0 }
    }
}

impl Add for Dual {
    type Output = Dual;
    fn add(self, o: Dual) -> Dual {
        Dual::new(self.v + o.v, self.d + o.d)
    }
}
impl Sub for Dual {
    type Output = Dual;
    fn sub(self, o: Dual) -> Dual {
        Dual::new(self.v - o.v, self.d - o.d)
    }
}
impl Mul for Dual {
    type Output = Dual;
    fn mul(self, o: Dual) -> Dual {
        Dual::new(self.v * o.v, self.d * o.v + self.v * o.d)
    }
}
impl Div for Dual {
    type Output = Dual;
    fn div(self, o: Dual) -> Dual {
        Dual::new(self.v / o.v, (self.d * o.v - self.v * o.d) / (o.v * o.v))
    }
}
impl Neg for Dual {
    type Output = Dual;
    fn neg(self) -> Dual {
        Dual::new(-self.v, -self.d)
    }
}

impl Scalar for Dual {
    fn cst(v: f64) -> Self {
        Dual::new(v, 0.0)
    }
    fn val(self) -> f64 {
        self.v
    }
    fn sin(self) -> Self {
        Dual::new(self.v.sin(), self.d * self.v.cos())
    }
    fn cos(self) -> Self {
        Dual::new(self.v.cos(), -self.d * self.v.sin())
    }
    fn tan(self) -> Self {
        let c = self.v.cos();
        Dual::new(self.v.tan(), self.d / (c * c))
    }
    fn asin(self) -> Self {
        Dual::new(self.v.asin(), self.d / (1.0 - self.v * self.v).sqrt())
    }
    fn acos(self) -> Self {
        Dual::new(self.v.acos(), -self.d / (1.0 - self.v * self.v).sqrt())
    }
    fn atan(self) -> Self {
        Dual::new(self.v.atan(), self.d / (1.0 + self.v * self.v))
    }
    fn sqrt(self) -> Self {
        let s = self.v.sqrt();
        Dual::new(s, self.d / (2.0 * s))
    }
    fn abs(self) -> Self {
        Dual::new(self.v.abs(), self.d * self.v.signum())
    }
    fn exp(self) -> Self {
        let e = self.v.exp();
        Dual::new(e, self.d * e)
    }
    fn ln(self) -> Self {
        Dual::new(self.v.ln(), self.d / self.v)
    }
    fn powc(self, n: f64) -> Self {
        if n == 0.0 {
            return Dual::new(1.0, 0.0);
        }
        Dual::new(pow_const(self.v, n), n * pow_const(self.v, n - 1.0) * self.d)
    }
    fn powf(self, o: Self) -> Self {
        if o.d == 0.0 {
            return self.powc(o.v);
        }
        let p = self.v.powf(o.v);
        Dual::new(p, p * (o.d * self.v.ln() + o.v * self.d / self.v))
    }
    fn atan2(self, o: Self) -> Self {
        let den = self.v * self.v + o.v * o.v;
        Dual::new(self.v.atan2(o.v), (self.d * o.v - self.v * o.d) / den)
    }
    fn min(self, o: Self) -> Self {
        if self.v <= o.v {
            self
        } else {
            o
        }
    }
    fn max(self, o: Self) -> Self {
        if self.v >= o.v {
            self
        } else {
            o
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9 * (1.0 + b.abs())
    }

    #[test]
    fn product_rule() {
        let x = Dual::var(3.0);
        let y = x * x * x; // x^3 -> 3x^2 = 27
        assert!(close(y.v, 27.0) && close(y.d, 27.0));
    }

    #[test]
    fn quotient_and_chain() {
        // d/dx sin(x)/x at x = 2
        let x = Dual::var(2.0);
        let y = x.sin() / x;
        let expect = (2.0 * 2f64.cos() - 2f64.sin()) / 4.0;
        assert!(close(y.d, expect));
    }

    #[test]
    fn constant_power_of_negative_base() {
        let x = Dual::var(-2.0);
        let y = x.powc(2.0);
        assert!(close(y.v, 4.0) && close(y.d, -4.0));
    }

    #[test]
    fn general_power() {
        // d/dx x^x = x^x (ln x + 1)
        let x = Dual::var(1.5);
        let y = x.powf(x);
        assert!(close(y.d, 1.5f64.powf(1.5) * (1.5f64.ln() + 1.0)));
    }

    #[test]
    fn transcendental_derivatives() {
        let x = Dual::var(0.4);
        assert!(close(x.exp().d, 0.4f64.exp()));
        assert!(close(x.ln().d, 2.5));
        assert!(close(x.sqrt().d, 0.5 / 0.4f64.sqrt()));
        assert!(close(x.atan().d, 1.0 / 1.16));
        assert!(close(x.tan().d, 1.0 / 0.4f64.cos().powi(2)));
    }
}
