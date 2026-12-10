//! Screen-space line ribbons. Each segment becomes a quad whose vertices
//! carry both endpoints, so the vertex shader can widen the line by a fixed
//! number of pixels whatever the camera does. A scalar per vertex drives the
//! ink-draw reveal (path progress) or the stress heatmap.

use glam::DVec3;

#[derive(Debug, Default, Clone)]
pub struct Ribbon {
    /// This end of the segment, xyz per vertex.
    pub positions: Vec<f32>,
    /// The other end of the segment, xyz per vertex.
    pub others: Vec<f32>,
    /// `(side, end)` per vertex: side is -1 or +1 across the line, end is +1
    /// at the start and -1 at the finish.
    pub params: Vec<f32>,
    pub scalars: Vec<f32>,
    pub indices: Vec<u32>,
}

impl Ribbon {
    pub fn clear(&mut self) {
        self.positions.clear();
        self.others.clear();
        self.params.clear();
        self.scalars.clear();
        self.indices.clear();
    }

    pub fn segment_count(&self) -> usize {
        self.indices.len() / 6
    }

    pub fn segment(&mut self, a: DVec3, b: DVec3, scalar_a: f32, scalar_b: f32) {
        let base = (self.positions.len() / 3) as u32;
        let a32 = [a.x as f32, a.y as f32, a.z as f32];
        let b32 = [b.x as f32, b.y as f32, b.z as f32];
        for (pos, other, end, s) in [(a32, b32, 1.0f32, scalar_a), (b32, a32, -1.0f32, scalar_b)] {
            for side in [-1.0f32, 1.0] {
                self.positions.extend_from_slice(&pos);
                self.others.extend_from_slice(&other);
                self.params.extend_from_slice(&[side, end]);
                self.scalars.push(s);
            }
        }
        self.indices.extend_from_slice(&[base, base + 1, base + 2, base + 2, base + 1, base + 3]);
    }

    /// A polyline whose scalar runs from 0 at the start to 1 at the end.
    pub fn polyline(&mut self, pts: &[DVec3], closed: bool) {
        let n = pts.len();
        if n < 2 {
            return;
        }
        let segs = if closed { n } else { n - 1 };
        let total: f64 = (0..segs).map(|i| (pts[(i + 1) % n] - pts[i]).length()).sum();
        if total <= 0.0 {
            return;
        }
        let mut acc = 0.0;
        for i in 0..segs {
            let a = pts[i];
            let b = pts[(i + 1) % n];
            let len = (b - a).length();
            self.segment(a, b, (acc / total) as f32, ((acc + len) / total) as f32);
            acc += len;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_segment_is_one_quad() {
        let mut r = Ribbon::default();
        r.segment(DVec3::ZERO, DVec3::X, 0.25, 0.75);
        assert_eq!(r.positions.len(), 12);
        assert_eq!(r.indices, vec![0, 1, 2, 2, 1, 3]);
        assert_eq!(&r.positions[0..3], &[0.0, 0.0, 0.0]);
        assert_eq!(&r.others[0..3], &[1.0, 0.0, 0.0]);
        assert_eq!(&r.params[..], &[-1.0, 1.0, 1.0, 1.0, -1.0, -1.0, 1.0, -1.0]);
        assert_eq!(r.scalars, vec![0.25, 0.25, 0.75, 0.75]);
    }

    #[test]
    fn closed_polyline_progress_runs_zero_to_one() {
        let mut r = Ribbon::default();
        let sq = [DVec3::ZERO, DVec3::X, DVec3::new(1.0, 1.0, 0.0), DVec3::Y];
        r.polyline(&sq, true);
        assert_eq!(r.segment_count(), 4);
        assert_eq!(r.scalars[0], 0.0);
        assert_eq!(*r.scalars.last().unwrap(), 1.0);
        assert_eq!(r.scalars[2], 0.25);
    }
}
