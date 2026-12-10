//! Stroke rationalizer: turns a raw freehand pointer path into an exact
//! shape. Ramer-Douglas-Peucker finds the corners, a least-squares circle fit
//! competes with the corner polygon, and the winner is snapped to the grid
//! and to common angles.

use glam::DVec2;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy)]
pub struct SnapOptions {
    /// Grid pitch in world units. Zero disables grid snapping.
    pub grid: f64,
    /// Angle increment in radians for rotated shapes.
    pub angle_step: f64,
}

impl Default for SnapOptions {
    fn default() -> Self {
        SnapOptions { grid: 1.0, angle_step: 15f64.to_radians() }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Shape {
    Rectangle { cx: f64, cy: f64, w: f64, d: f64, angle: f64 },
    Circle { cx: f64, cy: f64, r: f64 },
    Triangle {
        points: [[f64; 2]; 3],
        #[serde(default)]
        right_at: Option<usize>,
    },
    /// Regular polygon with `sides` corners on a circle of radius `r`.
    Regular { cx: f64, cy: f64, r: f64, sides: u32, rotation: f64 },
    /// Irregular closed polygon with straight edges.
    Polygon { points: Vec<[f64; 2]> },
    /// Smooth curve through control points.
    Spline { points: Vec<[f64; 2]>, closed: bool },
    Line { a: [f64; 2], b: [f64; 2] },
}

#[derive(Debug, Clone, Serialize)]
pub struct Rationalized {
    pub shape: Shape,
    /// Counter-clockwise outline ready to extrude. Empty for open shapes.
    pub profile: Vec<[f64; 2]>,
    pub closed: bool,
}

pub const CIRCLE_SEGMENTS: usize = 64;
/// Hard ceilings on shapes that arrive as data, so a hostile description cannot ask for unbounded memory.
pub const MAX_SIDES: u32 = 256;
pub const MAX_POINTS: usize = 4096;

// ------------------------------------------------------------ utilities --

/// Ramer-Douglas-Peucker simplification. Keeps the first and last points.
pub fn rdp(points: &[DVec2], eps: f64) -> Vec<DVec2> {
    let n = points.len();
    if n < 3 {
        return points.to_vec();
    }
    let mut keep = vec![false; n];
    keep[0] = true;
    keep[n - 1] = true;
    let mut stack = vec![(0usize, n - 1)];
    while let Some((a, b)) = stack.pop() {
        if b <= a + 1 {
            continue;
        }
        let mut worst = 0.0;
        let mut idx = a;
        for i in a + 1..b {
            let d = dist_to_segment(points[i], points[a], points[b]);
            if d > worst {
                worst = d;
                idx = i;
            }
        }
        if worst > eps {
            keep[idx] = true;
            stack.push((a, idx));
            stack.push((idx, b));
        }
    }
    points.iter().zip(keep).filter(|(_, k)| *k).map(|(p, _)| *p).collect()
}

pub fn dist_to_segment(p: DVec2, a: DVec2, b: DVec2) -> f64 {
    let ab = b - a;
    let len2 = ab.length_squared();
    if len2 < 1e-24 {
        return (p - a).length();
    }
    let t = ((p - a).dot(ab) / len2).clamp(0.0, 1.0);
    (p - (a + ab * t)).length()
}

pub fn path_length(points: &[DVec2]) -> f64 {
    points.windows(2).map(|w| (w[1] - w[0]).length()).sum()
}

pub fn signed_area(points: &[DVec2]) -> f64 {
    let n = points.len();
    let mut a = 0.0;
    for i in 0..n {
        let p = points[i];
        let q = points[(i + 1) % n];
        a += p.x * q.y - q.x * p.y;
    }
    0.5 * a
}

fn centroid(points: &[DVec2]) -> DVec2 {
    points.iter().copied().sum::<DVec2>() / points.len() as f64
}

/// Evenly spaced points along the path.
fn resample(points: &[DVec2], count: usize) -> Vec<DVec2> {
    let total = path_length(points);
    if total < 1e-12 || points.len() < 2 {
        return points.to_vec();
    }
    let step = total / (count - 1) as f64;
    let mut out = Vec::with_capacity(count);
    out.push(points[0]);
    let mut acc = 0.0;
    let mut next = step;
    for w in points.windows(2) {
        let seg = (w[1] - w[0]).length();
        while seg > 0.0 && acc + seg >= next && out.len() < count - 1 {
            let t = (next - acc) / seg;
            out.push(w[0] + (w[1] - w[0]) * t);
            next += step;
        }
        acc += seg;
    }
    out.push(*points.last().unwrap());
    out
}

/// Least-squares circle (Kasa fit). Returns centre and radius.
fn fit_circle(points: &[DVec2]) -> Option<(DVec2, f64)> {
    let c0 = centroid(points);
    let (mut sxx, mut sxy, mut syy, mut sxz, mut syz, mut sz) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    for p in points {
        let q = *p - c0;
        let z = q.length_squared();
        sxx += q.x * q.x;
        sxy += q.x * q.y;
        syy += q.y * q.y;
        sxz += q.x * z;
        syz += q.y * z;
        sz += z;
    }
    let det = sxx * syy - sxy * sxy;
    if det.abs() < 1e-18 {
        return None;
    }
    let cx = 0.5 * (sxz * syy - syz * sxy) / det;
    let cy = 0.5 * (syz * sxx - sxz * sxy) / det;
    let r2 = cx * cx + cy * cy + sz / points.len() as f64;
    Some((c0 + DVec2::new(cx, cy), r2.sqrt()))
}

fn snap(v: f64, grid: f64) -> f64 {
    if grid > 0.0 {
        (v / grid).round() * grid
    } else {
        v
    }
}

fn snap_len(v: f64, grid: f64) -> f64 {
    if grid > 0.0 {
        snap(v, grid).max(grid)
    } else {
        v
    }
}

fn snap_pt(p: DVec2, grid: f64) -> DVec2 {
    DVec2::new(snap(p.x, grid), snap(p.y, grid))
}

fn arr(p: DVec2) -> [f64; 2] {
    [p.x, p.y]
}

fn interior_angle(prev: DVec2, at: DVec2, next: DVec2) -> f64 {
    let u = prev - at;
    let v = next - at;
    let c = (u.dot(v) / (u.length() * v.length()).max(1e-18)).clamp(-1.0, 1.0);
    c.acos()
}

fn rms_to_polygon(points: &[DVec2], poly: &[DVec2]) -> f64 {
    let n = poly.len();
    let mut sum = 0.0;
    for p in points {
        let mut best = f64::MAX;
        for i in 0..n {
            best = best.min(dist_to_segment(*p, poly[i], poly[(i + 1) % n]));
        }
        sum += best * best;
    }
    (sum / points.len() as f64).sqrt()
}

/// Closed Catmull-Rom (or open) sampled into a polyline.
pub fn catmull_rom(ctrl: &[DVec2], per_segment: usize, closed: bool) -> Vec<DVec2> {
    let n = ctrl.len();
    if n < 3 {
        return ctrl.to_vec();
    }
    let get = |i: isize| -> DVec2 {
        if closed {
            ctrl[i.rem_euclid(n as isize) as usize]
        } else {
            ctrl[i.clamp(0, n as isize - 1) as usize]
        }
    };
    let segs = if closed { n } else { n - 1 };
    let mut out = Vec::with_capacity(segs * per_segment + 1);
    for s in 0..segs as isize {
        let (p0, p1, p2, p3) = (get(s - 1), get(s), get(s + 1), get(s + 2));
        for k in 0..per_segment {
            let t = k as f64 / per_segment as f64;
            let t2 = t * t;
            let t3 = t2 * t;
            out.push(
                0.5 * ((2.0 * p1) + (p2 - p0) * t + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t2 + (3.0 * p1 - p0 - 3.0 * p2 + p3) * t3),
            );
        }
    }
    if !closed {
        out.push(ctrl[n - 1]);
    }
    out
}

// ------------------------------------------------------ shape profiles --

pub fn rect_profile(cx: f64, cy: f64, w: f64, d: f64, angle: f64) -> Vec<DVec2> {
    let (s, c) = angle.sin_cos();
    let u = DVec2::new(c, s) * (w * 0.5);
    let v = DVec2::new(-s, c) * (d * 0.5);
    let o = DVec2::new(cx, cy);
    vec![o - u - v, o + u - v, o + u + v, o - u + v]
}

pub fn regular_profile(cx: f64, cy: f64, r: f64, sides: u32, rotation: f64) -> Vec<DVec2> {
    (0..sides)
        .map(|i| {
            let a = rotation + std::f64::consts::TAU * i as f64 / sides as f64;
            DVec2::new(cx + r * a.cos(), cy + r * a.sin())
        })
        .collect()
}

pub fn circle_profile(cx: f64, cy: f64, r: f64) -> Vec<DVec2> {
    regular_profile(cx, cy, r, CIRCLE_SEGMENTS as u32, 0.0)
}

pub fn profile_of(shape: &Shape) -> Vec<DVec2> {
    let mut p = match shape {
        Shape::Rectangle { cx, cy, w, d, angle } => rect_profile(*cx, *cy, *w, *d, *angle),
        Shape::Circle { cx, cy, r } => circle_profile(*cx, *cy, *r),
        Shape::Triangle { points, .. } => points.iter().map(|p| DVec2::new(p[0], p[1])).collect(),
        Shape::Regular { cx, cy, r, sides, rotation } => regular_profile(*cx, *cy, *r, (*sides).clamp(3, MAX_SIDES), *rotation),
        Shape::Polygon { points } => points.iter().take(MAX_POINTS).map(|p| DVec2::new(p[0], p[1])).collect(),
        Shape::Spline { points, closed: true } => {
            let ctrl: Vec<DVec2> = points.iter().take(MAX_POINTS / 8).map(|p| DVec2::new(p[0], p[1])).collect();
            catmull_rom(&ctrl, 8, true)
        }
        Shape::Spline { closed: false, .. } | Shape::Line { .. } => Vec::new(),
    };
    if signed_area(&p) < 0.0 {
        p.reverse();
    }
    p
}

// ---------------------------------------------------------- classifier --

/// Classify a raw stroke.
pub fn rationalize(raw: &[DVec2], opts: SnapOptions) -> Option<Rationalized> {
    // Drop repeated samples.
    let mut pts: Vec<DVec2> = Vec::with_capacity(raw.len());
    for p in raw {
        if !p.x.is_finite() || !p.y.is_finite() {
            continue;
        }
        if pts.last().map_or(true, |q| (*p - *q).length_squared() > 1e-18) {
            pts.push(*p);
        }
    }
    if pts.len() < 2 {
        return None;
    }
    let (mut lo, mut hi) = (pts[0], pts[0]);
    for p in &pts {
        lo = lo.min(*p);
        hi = hi.max(*p);
    }
    let diag = (hi - lo).length();
    if diag < 1e-9 {
        return None;
    }
    let length = path_length(&pts);
    let gap = (pts[0] - *pts.last().unwrap()).length();
    let closed = pts.len() >= 4 && gap < 0.22 * diag && length > 1.8 * diag;

    let finish = |shape: Shape| -> Option<Rationalized> {
        let profile: Vec<[f64; 2]> = profile_of(&shape).into_iter().map(arr).collect();
        let closed = !profile.is_empty();
        Some(Rationalized { shape, profile, closed })
    };

    if !closed {
        let simple = rdp(&pts, 0.06 * diag);
        if simple.len() == 2 {
            let a = snap_pt(simple[0], opts.grid);
            let mut b = snap_pt(simple[1], opts.grid);
            if (b - a).length() < 1e-9 {
                b = simple[1];
            }
            return finish(Shape::Line { a: arr(a), b: arr(b) });
        }
        let ctrl = rdp(&pts, 0.012 * diag);
        return finish(Shape::Spline { points: ctrl.into_iter().map(arr).collect(), closed: false });
    }

    let samples = resample(&pts, 128);
    let centre = centroid(&samples);

    // Start the loop at the point farthest from the centroid: a corner if
    // there is one, so RDP does not have to find it.
    let start = samples
        .iter()
        .enumerate()
        .max_by(|a, b| (*a.1 - centre).length_squared().total_cmp(&(*b.1 - centre).length_squared()))
        .map(|(i, _)| i)
        .unwrap();
    let mut looped: Vec<DVec2> = samples[start..].to_vec();
    looped.extend_from_slice(&samples[..start]);
    looped.push(looped[0]);

    let mut corners = rdp(&looped, 0.045 * diag);
    corners.pop();
    merge_corners(&mut corners, diag);

    // Circle against polygon: whichever explains the samples better.
    if let Some((c, r)) = fit_circle(&samples) {
        let err_circle = (samples.iter().map(|p| ((*p - c).length() - r).powi(2)).sum::<f64>() / samples.len() as f64).sqrt();
        let err_poly = if corners.len() >= 3 { rms_to_polygon(&samples, &corners) } else { f64::MAX };
        let round = err_circle / r < 0.09 && err_circle <= err_poly * 1.25;
        if round && (corners.len() >= 5 || corners.len() < 3) {
            let r = snap_len(r, opts.grid * 0.5);
            let c = snap_pt(c, opts.grid * 0.5);
            return finish(Shape::Circle { cx: c.x, cy: c.y, r });
        }
    }

    match corners.len() {
        0..=2 => finish(Shape::Spline { points: rdp(&looped[..looped.len() - 1], 0.02 * diag).into_iter().map(arr).collect(), closed: true }),
        3 => finish(triangle(&corners, opts)),
        4 if is_rectangle(&corners) => finish(rectangle(&corners, opts)),
        n if (5..=12).contains(&n) && is_regular(&corners) => {
            let c = snap_pt(centroid(&corners), opts.grid * 0.5);
            let r = corners.iter().map(|p| (*p - c).length()).sum::<f64>() / n as f64;
            let r = snap_len(r, opts.grid * 0.5);
            // Mean orientation of the corners, folded by the n-fold symmetry.
            let (mut sx, mut sy) = (0.0, 0.0);
            for p in &corners {
                let a = (p.y - c.y).atan2(p.x - c.x) * n as f64;
                sx += a.cos();
                sy += a.sin();
            }
            let mut rotation = sy.atan2(sx) / n as f64;
            let step = opts.angle_step;
            if step > 0.0 {
                let snapped = (rotation / step).round() * step;
                if (snapped - rotation).abs() < 0.5 * step {
                    rotation = snapped;
                }
            }
            finish(Shape::Regular { cx: c.x, cy: c.y, r, sides: n as u32, rotation })
        }
        _ => {
            let fit = rms_to_polygon(&samples, &corners) / diag;
            if fit < 0.02 {
                let mut snapped: Vec<DVec2> = corners.iter().map(|p| snap_pt(*p, opts.grid)).collect();
                snapped.dedup_by(|a, b| (*a - *b).length() < 1e-9);
                if snapped.len() >= 3 && signed_area(&snapped).abs() > 1e-9 {
                    return finish(Shape::Polygon { points: snapped.into_iter().map(arr).collect() });
                }
            }
            let ctrl = rdp(&looped[..looped.len() - 1], 0.02 * diag);
            finish(Shape::Spline { points: ctrl.into_iter().map(arr).collect(), closed: true })
        }
    }
}

/// Remove corners that are nearly straight or nearly on top of a neighbour.
fn merge_corners(c: &mut Vec<DVec2>, diag: f64) {
    loop {
        let n = c.len();
        if n <= 3 {
            return;
        }
        let mut remove = None;
        for i in 0..n {
            let prev = c[(i + n - 1) % n];
            let next = c[(i + 1) % n];
            if (c[i] - prev).length() < 0.1 * diag {
                remove = Some(i);
                break;
            }
            if interior_angle(prev, c[i], next) > 158f64.to_radians() {
                remove = Some(i);
                break;
            }
        }
        match remove {
            Some(i) => {
                c.remove(i);
            }
            None => return,
        }
    }
}

fn is_rectangle(c: &[DVec2]) -> bool {
    (0..4).all(|i| (interior_angle(c[(i + 3) % 4], c[i], c[(i + 1) % 4]).to_degrees() - 90.0).abs() < 24.0)
}

fn is_regular(c: &[DVec2]) -> bool {
    let n = c.len();
    let centre = centroid(c);
    let radii: Vec<f64> = c.iter().map(|p| (*p - centre).length()).collect();
    let sides: Vec<f64> = (0..n).map(|i| (c[(i + 1) % n] - c[i]).length()).collect();
    cv(&radii) < 0.14 && cv(&sides) < 0.28
}

fn cv(v: &[f64]) -> f64 {
    let mean = v.iter().sum::<f64>() / v.len() as f64;
    let var = v.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / v.len() as f64;
    var.sqrt() / mean.max(1e-18)
}

fn rectangle(c: &[DVec2], opts: SnapOptions) -> Shape {
    // Edge directions folded by 90 degrees give the orientation.
    let (mut sx, mut sy) = (0.0, 0.0);
    for i in 0..4 {
        let e = c[(i + 1) % 4] - c[i];
        let a = e.y.atan2(e.x) * 4.0;
        sx += a.cos() * e.length();
        sy += a.sin() * e.length();
    }
    let mut angle = sy.atan2(sx) / 4.0; // in (-45, 45] degrees
    if opts.angle_step > 0.0 {
        let snapped = (angle / opts.angle_step).round() * opts.angle_step;
        if (snapped - angle).abs() <= 0.5 * opts.angle_step {
            angle = snapped;
        }
    }
    let u = DVec2::new(angle.cos(), angle.sin());
    let v = DVec2::new(-angle.sin(), angle.cos());
    let (mut umin, mut umax, mut vmin, mut vmax) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
    // Average opposite corners instead of the outer hull so a wobbly side
    // does not inflate the box.
    let mut us: Vec<f64> = c.iter().map(|p| p.dot(u)).collect();
    let mut vs: Vec<f64> = c.iter().map(|p| p.dot(v)).collect();
    us.sort_by(f64::total_cmp);
    vs.sort_by(f64::total_cmp);
    umin = umin.min(0.5 * (us[0] + us[1]));
    umax = umax.max(0.5 * (us[2] + us[3]));
    vmin = vmin.min(0.5 * (vs[0] + vs[1]));
    vmax = vmax.max(0.5 * (vs[2] + vs[3]));

    let w = snap_len(umax - umin, opts.grid);
    let d = snap_len(vmax - vmin, opts.grid);
    let axis_aligned = angle.abs() < 1e-9;
    let (cu, cv) = if axis_aligned && opts.grid > 0.0 {
        // Put the low corner on the grid so every corner lands on it.
        (snap(umin, opts.grid) + w * 0.5, snap(vmin, opts.grid) + d * 0.5)
    } else {
        (0.5 * (umin + umax), 0.5 * (vmin + vmax))
    };
    let centre = u * cu + v * cv;
    Shape::Rectangle { cx: centre.x, cy: centre.y, w, d, angle }
}

fn triangle(c: &[DVec2], opts: SnapOptions) -> Shape {
    let mut p = [c[0], c[1], c[2]];
    if signed_area(&p) < 0.0 {
        p.swap(1, 2);
    }
    let angles = [interior_angle(p[2], p[0], p[1]), interior_angle(p[0], p[1], p[2]), interior_angle(p[1], p[2], p[0])];
    let half_pi = std::f64::consts::FRAC_PI_2;
    let mut right_at = None;
    let mut best = 12f64.to_radians();
    for (i, a) in angles.iter().enumerate() {
        if (a - half_pi).abs() < best {
            best = (a - half_pi).abs();
            right_at = Some(i);
        }
    }

    if let Some(i) = right_at {
        let corner = p[i];
        let q = p[(i + 1) % 3];
        let r = p[(i + 2) % 3];
        let leg1 = q - corner;
        let dir = leg1.y.atan2(leg1.x);
        let quarter = (dir / half_pi).round() * half_pi;
        let axis_aligned = (dir - quarter).abs() < 12f64.to_radians();
        let (dir, corner, l1, l2) = if axis_aligned {
            (quarter, snap_pt(corner, opts.grid), snap_len(leg1.length(), opts.grid), snap_len((r - corner).length(), opts.grid))
        } else {
            (dir, corner, leg1.length(), (r - corner).length())
        };
        let u = DVec2::new(dir.cos(), dir.sin());
        // Counter-clockwise order puts the second leg a quarter turn ahead.
        let v = DVec2::new(-u.y, u.x);
        p[i] = corner;
        p[(i + 1) % 3] = corner + u * l1;
        p[(i + 2) % 3] = corner + v * l2;
    } else {
        let snapped = [snap_pt(p[0], opts.grid), snap_pt(p[1], opts.grid), snap_pt(p[2], opts.grid)];
        if signed_area(&snapped).abs() > 1e-9 {
            p = snapped;
        }
    }
    Shape::Triangle { points: [arr(p[0]), arr(p[1]), arr(p[2])], right_at }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Deterministic jitter so the tests behave like a shaky hand.
    struct Lcg(u64);
    impl Lcg {
        fn next(&mut self) -> f64 {
            self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((self.0 >> 33) as f64 / (1u64 << 31) as f64) - 1.0
        }
    }

    fn trace(corners: &[DVec2], closed: bool, noise: f64, seed: u64) -> Vec<DVec2> {
        let mut rng = Lcg(seed);
        let mut out = vec![];
        let n = corners.len();
        let segs = if closed { n } else { n - 1 };
        for i in 0..segs {
            let a = corners[i];
            let b = corners[(i + 1) % n];
            let steps = ((b - a).length() / 0.12).ceil() as usize;
            for k in 0..steps {
                let t = k as f64 / steps as f64;
                out.push(a + (b - a) * t + DVec2::new(rng.next(), rng.next()) * noise);
            }
        }
        out.push(if closed { corners[0] } else { corners[n - 1] } + DVec2::new(rng.next(), rng.next()) * noise);
        out
    }

    fn circle(c: DVec2, r: f64, noise: f64, seed: u64) -> Vec<DVec2> {
        let mut rng = Lcg(seed);
        (0..=90)
            .map(|i| {
                let a = 0.3 + std::f64::consts::TAU * i as f64 / 88.0; // slight overshoot
                let rr = r * (1.0 + rng.next() * noise);
                c + DVec2::new(a.cos(), a.sin()) * rr
            })
            .collect()
    }

    #[test]
    fn rdp_reduces_a_noisy_line_to_its_ends() {
        let pts: Vec<DVec2> = (0..50).map(|i| DVec2::new(i as f64 * 0.1, 0.01 * ((i % 3) as f64 - 1.0))).collect();
        assert_eq!(rdp(&pts, 0.05).len(), 2);
    }

    #[test]
    fn rdp_keeps_real_corners() {
        let pts = trace(&[DVec2::ZERO, DVec2::new(4.0, 0.0), DVec2::new(4.0, 3.0)], false, 0.0, 1);
        let simple = rdp(&pts, 0.05);
        assert_eq!(simple.len(), 3);
        assert!((simple[1] - DVec2::new(4.0, 0.0)).length() < 0.13);
    }

    #[test]
    fn shaky_rectangle_snaps_to_4_by_3() {
        let raw = trace(&[DVec2::new(1.1, 0.9), DVec2::new(5.05, 1.1), DVec2::new(4.9, 4.05), DVec2::new(0.95, 3.9)], true, 0.04, 7);
        let r = rationalize(&raw, SnapOptions::default()).unwrap();
        match r.shape {
            Shape::Rectangle { cx, cy, w, d, angle } => {
                assert_eq!((w, d), (4.0, 3.0));
                assert_eq!(angle, 0.0);
                assert_eq!((cx, cy), (3.0, 2.5));
            }
            other => panic!("expected rectangle, got {other:?}"),
        }
        assert_eq!(r.profile.len(), 4);
        assert!(r.closed);
        // Counter-clockwise with corners on the grid.
        let prof: Vec<DVec2> = r.profile.iter().map(|p| DVec2::new(p[0], p[1])).collect();
        assert!((signed_area(&prof) - 12.0).abs() < 1e-12);
    }

    #[test]
    fn rectangle_drawn_clockwise_from_mid_edge() {
        let mut raw = trace(&[DVec2::new(0.0, 0.0), DVec2::new(0.0, 2.0), DVec2::new(6.0, 2.0), DVec2::new(6.0, 0.0)], true, 0.03, 11);
        raw.rotate_left(9);
        let r = rationalize(&raw, SnapOptions::default()).unwrap();
        assert!(matches!(r.shape, Shape::Rectangle { w, d, .. } if w == 6.0 && d == 2.0), "{:?}", r.shape);
    }

    #[test]
    fn rotated_rectangle_snaps_its_angle() {
        let a = 31f64.to_radians();
        let raw = trace(&rect_profile(0.0, 0.0, 5.0, 2.0, a), true, 0.02, 3);
        let r = rationalize(&raw, SnapOptions::default()).unwrap();
        match r.shape {
            Shape::Rectangle { w, d, angle, .. } => {
                assert!((angle.to_degrees() - 30.0).abs() < 1e-9, "{}", angle.to_degrees());
                assert_eq!((w, d), (5.0, 2.0));
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn wobbly_circle_is_a_circle() {
        let raw = circle(DVec2::new(2.1, -0.9), 2.95, 0.035, 5);
        let r = rationalize(&raw, SnapOptions::default()).unwrap();
        match r.shape {
            Shape::Circle { cx, cy, r } => {
                assert_eq!(r, 3.0);
                assert_eq!((cx, cy), (2.0, -1.0));
            }
            other => panic!("expected circle, got {other:?}"),
        }
        assert_eq!(r.profile.len(), CIRCLE_SEGMENTS);
    }

    #[test]
    fn right_triangle_gets_an_exact_right_angle() {
        let raw = trace(&[DVec2::new(0.1, -0.05), DVec2::new(4.05, 0.1), DVec2::new(-0.1, 2.9)], true, 0.03, 9);
        let r = rationalize(&raw, SnapOptions::default()).unwrap();
        match r.shape {
            Shape::Triangle { points, right_at } => {
                let i = right_at.expect("right angle detected");
                let p: Vec<DVec2> = points.iter().map(|p| DVec2::new(p[0], p[1])).collect();
                let ang = interior_angle(p[(i + 2) % 3], p[i], p[(i + 1) % 3]);
                assert!((ang.to_degrees() - 90.0).abs() < 1e-9);
                let mut sides: Vec<f64> = (0..3).map(|k| (p[(k + 1) % 3] - p[k]).length()).collect();
                sides.sort_by(f64::total_cmp);
                assert!((sides[0] - 3.0).abs() < 1e-9 && (sides[1] - 4.0).abs() < 1e-9 && (sides[2] - 5.0).abs() < 1e-9);
            }
            other => panic!("expected triangle, got {other:?}"),
        }
    }

    #[test]
    fn scalene_triangle_stays_a_triangle() {
        let raw = trace(&[DVec2::new(0.0, 0.0), DVec2::new(6.0, 0.0), DVec2::new(2.0, 2.0)], true, 0.02, 4);
        let r = rationalize(&raw, SnapOptions::default()).unwrap();
        assert!(matches!(r.shape, Shape::Triangle { right_at: None, .. }), "{:?}", r.shape);
    }

    #[test]
    fn hexagon_is_a_regular_polygon_not_a_circle() {
        let raw = trace(&regular_profile(0.0, 0.0, 3.0, 6, 0.0), true, 0.02, 2);
        let r = rationalize(&raw, SnapOptions::default()).unwrap();
        match r.shape {
            Shape::Regular { sides, r, .. } => {
                assert_eq!(sides, 6);
                assert_eq!(r, 3.0);
            }
            other => panic!("expected hexagon, got {other:?}"),
        }
    }

    #[test]
    fn pentagon_is_detected() {
        let raw = trace(&regular_profile(1.0, 1.0, 2.5, 5, 0.3), true, 0.02, 8);
        let r = rationalize(&raw, SnapOptions::default()).unwrap();
        assert!(matches!(r.shape, Shape::Regular { sides: 5, .. }), "{:?}", r.shape);
    }

    #[test]
    fn l_shape_becomes_an_irregular_polygon() {
        let l = [
            DVec2::new(0.0, 0.0),
            DVec2::new(4.0, 0.0),
            DVec2::new(4.0, 1.0),
            DVec2::new(1.0, 1.0),
            DVec2::new(1.0, 3.0),
            DVec2::new(0.0, 3.0),
        ];
        let raw = trace(&l, true, 0.01, 6);
        let r = rationalize(&raw, SnapOptions::default()).unwrap();
        match r.shape {
            Shape::Polygon { ref points } => assert_eq!(points.len(), 6),
            other => panic!("expected polygon, got {other:?}"),
        }
        let prof: Vec<DVec2> = r.profile.iter().map(|p| DVec2::new(p[0], p[1])).collect();
        assert!((signed_area(&prof) - 6.0).abs() < 1e-9);
    }

    #[test]
    fn open_strokes() {
        let line = trace(&[DVec2::new(0.1, 0.05), DVec2::new(5.9, 0.1)], false, 0.02, 1);
        let r = rationalize(&line, SnapOptions::default()).unwrap();
        assert_eq!(r.shape, Shape::Line { a: [0.0, 0.0], b: [6.0, 0.0] });
        assert!(!r.closed);

        let wave: Vec<DVec2> = (0..80).map(|i| DVec2::new(i as f64 * 0.1, (i as f64 * 0.2).sin())).collect();
        let r = rationalize(&wave, SnapOptions::default()).unwrap();
        assert!(matches!(r.shape, Shape::Spline { closed: false, .. }));
        assert!(r.profile.is_empty());
    }

    #[test]
    fn hostile_shape_descriptions_are_bounded() {
        let huge = Shape::Regular { cx: 0.0, cy: 0.0, r: 1.0, sides: u32::MAX, rotation: 0.0 };
        assert_eq!(profile_of(&huge).len(), MAX_SIDES as usize);
        let none = Shape::Regular { cx: 0.0, cy: 0.0, r: 1.0, sides: 0, rotation: 0.0 };
        assert_eq!(profile_of(&none).len(), 3);
        let many = Shape::Polygon { points: (0..20_000).map(|i| [(i as f64).cos(), (i as f64).sin()]).collect() };
        assert!(profile_of(&many).len() <= MAX_POINTS);
    }

    #[test]
    fn degenerate_input_is_rejected() {
        assert!(rationalize(&[], SnapOptions::default()).is_none());
        assert!(rationalize(&[DVec2::ONE], SnapOptions::default()).is_none());
        assert!(rationalize(&[DVec2::ONE, DVec2::ONE, DVec2::ONE], SnapOptions::default()).is_none());
        assert!(rationalize(&[DVec2::new(f64::NAN, 0.0), DVec2::ONE], SnapOptions::default()).is_none());
    }

    #[test]
    fn circle_fit_recovers_centre_and_radius() {
        let pts: Vec<DVec2> = (0..40).map(|i| DVec2::new(3.0 + 2.0 * (i as f64 * 0.2).cos(), -1.0 + 2.0 * (i as f64 * 0.2).sin())).collect();
        let (c, r) = fit_circle(&pts).unwrap();
        assert!((c - DVec2::new(3.0, -1.0)).length() < 1e-9 && (r - 2.0).abs() < 1e-9);
    }

    #[test]
    fn spline_passes_through_its_control_points() {
        let ctrl = [DVec2::ZERO, DVec2::new(1.0, 2.0), DVec2::new(3.0, 1.0), DVec2::new(4.0, 0.0)];
        let s = catmull_rom(&ctrl, 6, false);
        for c in ctrl {
            assert!(s.iter().any(|p| (*p - c).length() < 1e-12));
        }
    }
}
