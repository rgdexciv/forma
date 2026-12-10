//! Theorem precondition checks. A formula is only offered while its
//! assumptions hold; when they stop holding the check says why and names the
//! formula that still applies.

use glam::DVec2;
use serde::Serialize;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Check {
    pub theorem: &'static str,
    pub holds: bool,
    /// Index of the vertex whose angle was tested.
    pub vertex: usize,
    /// Measured angle at that vertex, degrees.
    pub angle_deg: f64,
    /// Side lengths: `a` and `b` meet at the vertex, `c` is opposite it.
    pub a: f64,
    pub b: f64,
    pub c: f64,
    pub lhs: f64,
    pub rhs: f64,
    pub message: String,
    /// Formula to switch to when the assumption fails.
    pub alternative: Option<&'static str>,
}

pub fn angle_at(p: DVec2, q: DVec2, r: DVec2) -> f64 {
    let u = q - p;
    let v = r - p;
    let cos = (u.dot(v) / (u.length() * v.length())).clamp(-1.0, 1.0);
    cos.acos()
}

/// `c` from two sides and the included angle (radians).
pub fn law_of_cosines(a: f64, b: f64, angle_c: f64) -> f64 {
    (a * a + b * b - 2.0 * a * b * angle_c.cos()).max(0.0).sqrt()
}

/// Does `a² + b² = c²` apply to this triangle? Tests the vertex whose angle is
/// closest to 90° unless `vertex` pins one.
pub fn pythagorean(pts: [DVec2; 3], vertex: Option<usize>, tol_deg: f64) -> Check {
    let angles = [
        angle_at(pts[0], pts[1], pts[2]),
        angle_at(pts[1], pts[2], pts[0]),
        angle_at(pts[2], pts[0], pts[1]),
    ];
    let half_pi = std::f64::consts::FRAC_PI_2;
    let v = vertex.filter(|&i| i < 3).unwrap_or_else(|| {
        let mut best = 0;
        for i in 1..3 {
            if (angles[i] - half_pi).abs() < (angles[best] - half_pi).abs() {
                best = i;
            }
        }
        best
    });
    let p = pts[v];
    let q = pts[(v + 1) % 3];
    let r = pts[(v + 2) % 3];
    let a = (q - p).length();
    let b = (r - p).length();
    let c = (r - q).length();
    let angle_deg = angles[v].to_degrees();
    let holds = (angle_deg - 90.0).abs() <= tol_deg;
    let lhs = a * a + b * b;
    let rhs = c * c;
    let message = if holds {
        format!("The angle between a and b is 90\u{00B0}, so a\u{00B2} + b\u{00B2} = c\u{00B2} holds: {lhs:.2} = {rhs:.2}.")
    } else {
        format!(
            "The angle between a and b is {angle_deg:.1}\u{00B0}, not 90\u{00B0}. a\u{00B2} + b\u{00B2} = {lhs:.2} but c\u{00B2} = {rhs:.2}, so a\u{00B2} + b\u{00B2} = c\u{00B2} no longer holds. The Law of Cosines works for any angle C: c\u{00B2} = a\u{00B2} + b\u{00B2} \u{2212} 2ab\u{00B7}cos(C)."
        )
    };
    Check {
        theorem: "pythagorean",
        holds,
        vertex: v,
        angle_deg,
        a,
        b,
        c,
        lhs,
        rhs,
        message,
        alternative: if holds { None } else { Some("c^2 = a^2 + b^2 - 2*a*b*cos(C)") },
    }
}

/// Three lengths form a triangle only when each is shorter than the other two together.
pub fn triangle_inequality(a: f64, b: f64, c: f64) -> bool {
    a > 0.0 && b > 0.0 && c > 0.0 && a + b > c && a + c > b && b + c > a
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn right_triangle_holds() {
        let c = pythagorean([DVec2::new(0.0, 0.0), DVec2::new(4.0, 0.0), DVec2::new(0.0, 3.0)], None, 0.5);
        assert!(c.holds);
        assert_eq!(c.vertex, 0);
        assert!((c.c - 5.0).abs() < 1e-12);
        assert!(c.alternative.is_none());
    }

    #[test]
    fn skewed_triangle_fails_and_offers_cosines() {
        let pts = [DVec2::new(0.0, 0.0), DVec2::new(4.0, 0.0), DVec2::new(1.0, 3.0)];
        let c = pythagorean(pts, Some(0), 0.5);
        assert!(!c.holds);
        assert!(c.message.contains("no longer holds"));
        assert_eq!(c.alternative, Some("c^2 = a^2 + b^2 - 2*a*b*cos(C)"));
        // The alternative really does give the third side.
        let third = law_of_cosines(c.a, c.b, c.angle_deg.to_radians());
        assert!((third - c.c).abs() < 1e-9);
    }

    #[test]
    fn picks_the_vertex_nearest_ninety() {
        let c = pythagorean([DVec2::new(4.0, 0.0), DVec2::new(0.0, 3.0), DVec2::new(0.0, 0.0)], None, 0.5);
        assert_eq!(c.vertex, 2);
        assert!(c.holds);
    }

    #[test]
    fn inequality() {
        assert!(triangle_inequality(3.0, 4.0, 5.0));
        assert!(!triangle_inequality(1.0, 2.0, 3.0));
        assert!(!triangle_inequality(1.0, 1.0, 5.0));
    }
}
