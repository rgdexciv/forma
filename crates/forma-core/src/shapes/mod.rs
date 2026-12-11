//! The shape library: every named shape, from a circle to the 600-cell, as a
//! builder that turns a few parameters into exact geometry and exact measures.
//!
//! Each family lives in its own module and hands back [`Spec`]s. A spec names
//! the shape, lists its parameters with their ranges, and points at a builder
//! that returns a [`Built`]: triangles, lines, points, a GPU-drawn fractal,
//! or vertices in four or more dimensions, plus the facts the inspector shows.
//!
//! Modules are behind cargo features (`shapes-flat`, `shapes-poly`, …, all on
//! by default) so a family can be built and tested on its own.

pub mod kit;

#[cfg(feature = "shapes-flat")]
pub mod curves;
#[cfg(feature = "shapes-flat")]
pub mod flat;
#[cfg(feature = "shapes-frac")]
pub mod fractals;
#[cfg(feature = "shapes-hyper")]
pub mod hyper;
#[cfg(feature = "shapes-johnson")]
pub mod johnson;
#[cfg(feature = "shapes-poly")]
pub mod polyhedra;
#[cfg(feature = "shapes-surf")]
pub mod surfaces;
#[cfg(feature = "shapes-frac")]
pub mod tilings;
#[cfg(feature = "shapes-topo")]
pub mod topology;

use glam::{DQuat, DVec3};
use kit::TriMesh;
use serde::Serialize;
use serde_json::{json, Value};
use std::sync::OnceLock;

// ------------------------------------------------------------------ catalogue

/// Families in the order the library shows them, each with its tier.
pub const FAMILIES: &[(&str, &str)] = &[
    ("Everyday flat shapes", "Basic"),
    ("Triangles", "Basic"),
    ("Quadrilaterals", "Basic"),
    ("Polygons", "Basic"),
    ("Basic solids", "Basic"),
    ("Curved flat shapes", "Intermediate"),
    ("Star polygons", "Intermediate"),
    ("Symbols and everyday forms", "Intermediate"),
    ("Prisms and related solids", "Intermediate"),
    ("Platonic solids", "Intermediate"),
    ("Conic sections and classic curves", "Advanced"),
    ("Spirals", "Advanced"),
    ("Archimedean solids", "Advanced"),
    ("Catalan solids", "Advanced"),
    ("Kepler–Poinsot solids", "Advanced"),
    ("Johnson solids", "Advanced"),
    ("Other polyhedra", "Advanced"),
    ("Curved solids and surfaces", "Advanced"),
    ("Topological shapes", "Advanced"),
    ("Fractals", "Advanced"),
    ("Tilings", "Advanced"),
    ("Higher dimensions", "Advanced"),
];

/// How the bench shows a shape.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// Lies on the table and is seen from above.
    #[default]
    Flat,
    /// Stands in space.
    Space,
    /// Lives in four or more dimensions: turned there, then projected.
    Hyper,
}

/// One control in the inspector.
#[derive(Clone, Debug, Serialize)]
pub struct Param {
    pub key: &'static str,
    pub name: &'static str,
    pub min: f64,
    pub max: f64,
    pub step: f64,
    pub value: f64,
    /// When not empty the control is a choice and the value is an index.
    pub options: &'static [&'static str],
    /// The slider moves on a logarithmic scale (zoom factors, big counts).
    pub log: bool,
}

impl Param {
    /// A number on a slider.
    pub fn num(key: &'static str, name: &'static str, min: f64, max: f64, step: f64, value: f64) -> Param {
        Param { key, name, min, max, step, value, options: &[], log: false }
    }
    /// A whole number on a slider.
    pub fn int(key: &'static str, name: &'static str, min: i64, max: i64, value: i64) -> Param {
        Param::num(key, name, min as f64, max as f64, 1.0, value as f64)
    }
    /// One of several named options; the value is the index.
    pub fn choice(key: &'static str, name: &'static str, options: &'static [&'static str], value: usize) -> Param {
        Param { key, name, min: 0.0, max: options.len().saturating_sub(1) as f64, step: 1.0, value: value as f64, options, log: false }
    }
    /// On or off.
    pub fn toggle(key: &'static str, name: &'static str, on: bool) -> Param {
        Param::choice(key, name, &["Off", "On"], on as usize)
    }
    /// Move on a logarithmic scale.
    pub fn log(mut self) -> Param {
        self.log = true;
        self
    }
}

/// Parameter values handed to a builder, already clamped to their ranges.
#[derive(Clone, Debug, Default)]
pub struct P {
    vals: Vec<(&'static str, f64)>,
}

impl P {
    /// The defaults of a spec.
    pub fn defaults(spec: &Spec) -> P {
        P { vals: spec.params.iter().map(|p| (p.key, p.value)).collect() }
    }
    /// Defaults with some values replaced (for tests).
    pub fn with(spec: &Spec, set: &[(&str, f64)]) -> P {
        let mut p = P::defaults(spec);
        for (k, v) in set {
            if let Some(slot) = p.vals.iter_mut().find(|(key, _)| key == k) {
                slot.1 = *v;
            }
        }
        p.clamp(spec);
        p
    }
    fn clamp(&mut self, spec: &Spec) {
        for (k, v) in &mut self.vals {
            if let Some(d) = spec.params.iter().find(|p| p.key == *k) {
                *v = if v.is_finite() { v.clamp(d.min, d.max) } else { d.value };
                if d.step >= 1.0 {
                    *v = v.round();
                }
            }
        }
    }
    /// A value. Unknown keys read as 0 (and fail loudly in debug builds).
    pub fn f(&self, key: &str) -> f64 {
        match self.vals.iter().find(|(k, _)| *k == key) {
            Some((_, v)) => *v,
            None => {
                debug_assert!(false, "unknown parameter {key}");
                0.0
            }
        }
    }
    pub fn i(&self, key: &str) -> i64 {
        self.f(key).round() as i64
    }
    pub fn u(&self, key: &str) -> usize {
        self.f(key).round().max(0.0) as usize
    }
    pub fn b(&self, key: &str) -> bool {
        self.f(key) > 0.5
    }
}

/// A shape in the library.
pub struct Spec {
    /// Stable id: lowercase words joined by hyphens.
    pub id: &'static str,
    pub name: &'static str,
    /// One of [`FAMILIES`].
    pub family: &'static str,
    /// Other families it also belongs to.
    pub also: &'static [&'static str],
    /// Other names people use for it.
    pub aka: &'static [&'static str],
    /// One or two plain sentences.
    pub about: &'static str,
    pub kind: Kind,
    pub params: Vec<Param>,
    pub build: fn(&P) -> Built,
}

// ---------------------------------------------------------------- the result

/// Colour of a line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tone {
    /// The shape itself.
    #[default]
    Ink,
    /// Construction and reference lines.
    Faint,
    /// What to look at: amber.
    Accent,
}

#[derive(Clone, Debug, Default)]
pub struct Line {
    pub pts: Vec<DVec3>,
    pub closed: bool,
    pub tone: Tone,
}

/// A measure or property for the inspector.
#[derive(Clone, Debug, Serialize)]
pub struct Fact {
    pub label: String,
    /// A number, when the fact is one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<f64>,
    /// Text, when the fact is not a number (or a number best written in words).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// Closed form, written as on paper: "(15 + 7√5)/4 · a³".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exact: Option<String>,
    /// "", "len", "area", "vol", "deg" or "count".
    pub unit: &'static str,
}

impl Fact {
    fn make(label: &str, value: Option<f64>, text: Option<String>, unit: &'static str) -> Fact {
        Fact { label: label.to_string(), value, text, exact: None, unit }
    }
    pub fn num(label: &str, v: f64) -> Fact {
        Fact::make(label, Some(v), None, "")
    }
    pub fn len(label: &str, v: f64) -> Fact {
        Fact::make(label, Some(v), None, "len")
    }
    pub fn area(label: &str, v: f64) -> Fact {
        Fact::make(label, Some(v), None, "area")
    }
    pub fn vol(label: &str, v: f64) -> Fact {
        Fact::make(label, Some(v), None, "vol")
    }
    /// An angle given in radians, shown in degrees.
    pub fn deg(label: &str, radians: f64) -> Fact {
        Fact::make(label, Some(radians.to_degrees()), None, "deg")
    }
    pub fn count(label: &str, n: i64) -> Fact {
        Fact::make(label, Some(n as f64), None, "count")
    }
    pub fn text(label: &str, s: &str) -> Fact {
        Fact::make(label, None, Some(s.to_string()), "")
    }
    /// Attach the closed form.
    pub fn exact(mut self, s: &str) -> Fact {
        self.exact = Some(s.to_string());
        self
    }
}

/// Geometry in four or more dimensions. The bench turns it in its own space
/// and projects it to three dimensions every frame.
#[derive(Clone, Debug, Default)]
pub struct Hyper {
    pub dim: usize,
    /// `dim` coordinates per vertex.
    pub coords: Vec<f64>,
    pub edges: Vec<[u32; 2]>,
    /// Surface triangles (a 2D surface living in 4D, or 2-faces of a polytope).
    pub tris: Vec<[u32; 3]>,
}

/// A fractal drawn per pixel on the GPU.
#[derive(Clone, Debug, Serialize)]
pub struct Shader {
    /// "mandelbrot": `[cx, cy, half_width, iterations]`;
    /// "julia": `[c_re, c_im, cx, cy, half_width, iterations]`;
    /// "mandelbulb": `[power, iterations]`.
    pub kind: &'static str,
    pub params: Vec<f64>,
}

/// One step of an animation: where the body (or the marker) is and how it is turned.
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub pos: DVec3,
    pub rot: DQuat,
}

/// What a builder returns.
#[derive(Clone, Debug, Default)]
pub struct Built {
    pub kind: Kind,
    /// Faces, filled regions and surfaces.
    pub mesh: TriMesh,
    /// The mesh is a closed, outward-facing solid: drawn as glass or clay.
    /// Otherwise it is a sheet, drawn two-sided.
    pub solid: bool,
    pub lines: Vec<Line>,
    pub points: Vec<DVec3>,
    /// Empty, or one value in `[0, 1]` per point.
    pub point_vals: Vec<f32>,
    pub shader: Option<Shader>,
    pub hyper: Option<Hyper>,
    /// An animation the inspector can play.
    pub frames: Vec<Frame>,
    /// "body": the whole shape follows the frames. "marker": an arrow does.
    pub frames_mode: &'static str,
    pub facts: Vec<Fact>,
    /// Short notes shown under the facts.
    pub notes: Vec<String>,
    /// Box to frame the camera on, when the geometry alone would mislead.
    pub frame_box: Option<(DVec3, DVec3)>,
}

impl Built {
    pub fn new(kind: Kind) -> Built {
        Built { kind, ..Default::default() }
    }

    pub fn fact(&mut self, f: Fact) -> &mut Self {
        self.facts.push(f);
        self
    }

    pub fn note(&mut self, s: &str) -> &mut Self {
        self.notes.push(s.to_string());
        self
    }

    /// Bounds of everything drawn in 3D.
    pub fn bounds(&self) -> Option<(DVec3, DVec3)> {
        if let Some(b) = self.frame_box {
            return Some(b);
        }
        let pts = self.mesh.pos.iter().copied().chain(self.lines.iter().flat_map(|l| l.pts.iter().copied())).chain(self.points.iter().copied());
        kit::bounds_of(pts)
    }

    pub fn segment_count(&self) -> usize {
        self.lines.iter().map(|l| if l.pts.len() < 2 { 0 } else if l.closed { l.pts.len() } else { l.pts.len() - 1 }).sum()
    }

    /// Everything the inspector needs, as JSON.
    pub fn info(&self) -> Value {
        let b = self.bounds();
        json!({
            "kind": self.kind,
            "solid": self.solid,
            "facts": self.facts,
            "notes": self.notes,
            "shader": self.shader,
            "frames": self.frames.iter().map(|f| [f.pos.x, f.pos.y, f.pos.z, f.rot.x, f.rot.y, f.rot.z, f.rot.w]).collect::<Vec<_>>(),
            "frames_mode": self.frames_mode,
            "hyper": self.hyper.as_ref().map(|h| json!({ "dim": h.dim, "verts": h.coords.len() / h.dim.max(1), "edges": h.edges.len(), "tris": h.tris.len() })),
            "bounds": b.map(|(lo, hi)| [lo.x, lo.y, lo.z, hi.x, hi.y, hi.z]),
            "counts": { "triangles": self.mesh.tri.len(), "segments": self.segment_count(), "points": self.points.len() },
        })
    }
}

/// Upper limits that keep every shape quick to draw on a laptop.
pub const MAX_TRIANGLES: usize = 600_000;
pub const MAX_SEGMENTS: usize = 400_000;
pub const MAX_POINTS: usize = 400_000;

// ------------------------------------------------------------------ registry

pub fn specs() -> &'static [Spec] {
    static CELL: OnceLock<Vec<Spec>> = OnceLock::new();
    CELL.get_or_init(|| {
        #[allow(unused_mut)]
        let mut v: Vec<Spec> = Vec::new();
        #[cfg(feature = "shapes-flat")]
        {
            v.extend(flat::specs());
            v.extend(curves::specs());
        }
        #[cfg(feature = "shapes-poly")]
        v.extend(polyhedra::specs());
        #[cfg(feature = "shapes-johnson")]
        v.extend(johnson::specs());
        #[cfg(feature = "shapes-surf")]
        v.extend(surfaces::specs());
        #[cfg(feature = "shapes-topo")]
        v.extend(topology::specs());
        #[cfg(feature = "shapes-frac")]
        {
            v.extend(fractals::specs());
            v.extend(tilings::specs());
        }
        #[cfg(feature = "shapes-hyper")]
        v.extend(hyper::specs());
        // Library order: by family, then as each module lists them.
        let order = |f: &str| FAMILIES.iter().position(|(n, _)| *n == f).unwrap_or(usize::MAX);
        v.sort_by_key(|s| order(s.family));
        v
    })
}

pub fn find(id: &str) -> Option<&'static Spec> {
    specs().iter().find(|s| s.id == id)
}

/// The catalogue for the library, as JSON.
pub fn catalog_json() -> String {
    let tier = |f: &str| FAMILIES.iter().find(|(n, _)| *n == f).map_or("Advanced", |(_, t)| t);
    let list: Vec<Value> = specs()
        .iter()
        .map(|s| {
            json!({
                "id": s.id, "name": s.name, "family": s.family, "also": s.also, "aka": s.aka,
                "about": s.about, "kind": s.kind, "tier": tier(s.family), "params": s.params,
            })
        })
        .collect();
    json!({ "families": FAMILIES.iter().map(|(f, t)| json!({ "name": f, "tier": t })).collect::<Vec<_>>(), "shapes": list }).to_string()
}

/// Build a shape. `params` is a JSON object of values by key; anything
/// missing takes its default and everything is clamped to its range.
pub fn build(id: &str, params: &Value) -> Result<(Built, &'static Spec), String> {
    let spec = find(id).ok_or_else(|| format!("no shape called '{id}'"))?;
    let mut p = P::defaults(spec);
    if let Some(obj) = params.as_object() {
        for (k, v) in obj {
            if let (Some(slot), Some(x)) = (p.vals.iter_mut().find(|(key, _)| key == k), v.as_f64()) {
                slot.1 = x;
            }
        }
    }
    p.clamp(spec);
    let mut b = (spec.build)(&p);
    b.kind = spec.kind;
    b.mesh.finish_normals();
    if b.mesh.tri.len() > MAX_TRIANGLES || b.segment_count() > MAX_SEGMENTS || b.points.len() > MAX_POINTS {
        return Err("that is more detail than can be drawn smoothly".into());
    }
    Ok((b, spec))
}

// -------------------------------------------------------------------- search

fn fold(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'ä' | 'â' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ï' => 'i',
            'ó' | 'ö' | 'ô' | 'ő' => 'o',
            'ú' | 'ü' | 'û' => 'u',
            'ç' => 'c',
            'ń' => 'n',
            '–' | '—' | '-' | '\'' | '’' => ' ',
            c => c,
        })
        .collect()
}

fn words(s: &str) -> Vec<String> {
    fold(s).split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_string).collect()
}

/// Ids matching the query, best first; `family` narrows to one family.
pub fn search(query: &str, family: &str) -> Vec<&'static str> {
    let q = words(query);
    let raw = fold(query.trim());
    let pool = specs().iter().filter(|s| family.is_empty() || s.family == family || s.also.contains(&family));
    if q.is_empty() {
        return pool.map(|s| s.id).collect();
    }
    let mut hits: Vec<(u32, usize, &'static str)> = pool
        .enumerate()
        .filter_map(|(i, s)| {
            let name = fold(s.name);
            let names: Vec<String> = std::iter::once(name.clone()).chain(s.aka.iter().map(|a| fold(a))).collect();
            let mut score = 0;
            if names.iter().any(|n| *n == raw) {
                score += 40;
            } else if names.iter().any(|n| n.starts_with(&raw)) {
                score += 20;
            }
            let fam = fold(s.family);
            let about = fold(s.about);
            for w in &q {
                let mut best = 0;
                for n in &names {
                    if n.split(' ').any(|x| x == w) {
                        best = best.max(8);
                    } else if w.len() >= 3 && n.contains(w.as_str()) {
                        best = best.max(5);
                    }
                }
                if fam.split(' ').any(|x| x == w || (w.len() >= 4 && x.starts_with(w.as_str()))) {
                    best = best.max(3);
                }
                if w.len() >= 4 && about.contains(w.as_str()) {
                    best = best.max(1);
                }
                if best == 0 {
                    return None;
                }
                score += best;
            }
            Some((score, i, s.id))
        })
        .collect();
    hits.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    hits.into_iter().map(|h| h.2).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn specs_are_well_formed() {
        let all = specs();
        let mut ids = HashSet::new();
        for s in all {
            assert!(ids.insert(s.id), "duplicate id {}", s.id);
            assert!(s.id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'), "bad id {}", s.id);
            assert!(FAMILIES.iter().any(|(f, _)| *f == s.family), "{}: unknown family {}", s.id, s.family);
            for f in s.also {
                assert!(FAMILIES.iter().any(|(n, _)| n == f), "{}: unknown family {f}", s.id);
            }
            assert!(!s.about.is_empty() && s.about.len() < 400, "{}: about", s.id);
            let mut keys = HashSet::new();
            for p in &s.params {
                assert!(keys.insert(p.key), "{}: duplicate parameter {}", s.id, p.key);
                assert!(p.min <= p.value && p.value <= p.max && p.step > 0.0, "{}: parameter {} out of range", s.id, p.key);
                assert!(!p.log || p.min > 0.0, "{}: log parameter {} must stay positive", s.id, p.key);
            }
        }
    }

    /// Every shape builds with its defaults, quickly, with finite geometry
    /// and at least one fact. Run with `--nocapture` to see build times.
    #[test]
    fn every_shape_builds() {
        let mut slow = Vec::new();
        for s in specs() {
            let t = std::time::Instant::now();
            let (b, _) = build(s.id, &json!({})).unwrap_or_else(|e| panic!("{}: {e}", s.id));
            let ms = t.elapsed().as_secs_f64() * 1e3;
            if ms > 400.0 {
                slow.push(format!("{} {ms:.0} ms", s.id));
            }
            let drawn = !b.mesh.tri.is_empty() || b.segment_count() > 0 || !b.points.is_empty() || b.shader.is_some() || b.hyper.is_some();
            assert!(drawn, "{}: draws nothing", s.id);
            assert!(!b.facts.is_empty(), "{}: no facts", s.id);
            assert!(b.mesh.pos.iter().all(|p| p.is_finite()), "{}: non-finite vertex", s.id);
            assert!(b.mesh.nrm.len() == b.mesh.pos.len(), "{}: normals", s.id);
            assert!(b.mesh.val.is_empty() || b.mesh.val.len() == b.mesh.pos.len(), "{}: colour values", s.id);
            assert!(b.mesh.tri.iter().all(|t| t.iter().all(|&i| (i as usize) < b.mesh.pos.len())), "{}: index out of range", s.id);
            assert!(b.lines.iter().all(|l| l.pts.iter().all(|p| p.is_finite())), "{}: non-finite line", s.id);
            assert!(b.points.iter().all(|p| p.is_finite()), "{}: non-finite point", s.id);
            assert!(b.point_vals.is_empty() || b.point_vals.len() == b.points.len(), "{}: point values", s.id);
            for f in &b.facts {
                assert!(f.value.is_some() || f.text.is_some(), "{}: empty fact {}", s.id, f.label);
                if let Some(v) = f.value {
                    assert!(v.is_finite(), "{}: fact {} is {v}", s.id, f.label);
                }
            }
            if let Some(h) = &b.hyper {
                assert!(h.dim >= 3 && h.coords.len() % h.dim == 0, "{}: hyper layout", s.id);
                let n = (h.coords.len() / h.dim) as u32;
                assert!(h.edges.iter().all(|e| e[0] < n && e[1] < n) && h.tris.iter().all(|t| t.iter().all(|&i| i < n)), "{}: hyper index", s.id);
                assert!(h.coords.iter().all(|c| c.is_finite()), "{}: hyper coords", s.id);
            }
            if b.solid {
                assert_eq!(b.kind, Kind::Space, "{}: only a shape in space can be a solid", s.id);
            }
            // Extremes of every parameter build too.
            for p in &s.params {
                for v in [p.min, p.max] {
                    let (bb, _) = build(s.id, &json!({ p.key: v })).unwrap_or_else(|e| panic!("{} with {}={v}: {e}", s.id, p.key));
                    assert!(bb.mesh.pos.iter().all(|q| q.is_finite()), "{} with {}={v}: non-finite", s.id, p.key);
                }
            }
        }
        assert!(slow.is_empty(), "slow builds: {slow:?}");
    }

    #[test]
    fn search_finds_by_name_and_other_name() {
        if find("cube").is_some() {
            assert_eq!(search("cube", "")[0], "cube");
            assert_eq!(search("hexahedron", "")[0], "cube");
        }
        if find("truncated-icosahedron").is_some() {
            assert_eq!(search("soccer ball", "")[0], "truncated-icosahedron");
        }
        assert!(search("zzzzqq", "").is_empty());
    }

    /// The whole list the library promises: every name must be a shape's
    /// name or one of its other names. Runs when every family is compiled.
    #[test]
    #[cfg(all(feature = "shapes-flat", feature = "shapes-poly", feature = "shapes-johnson", feature = "shapes-surf", feature = "shapes-topo", feature = "shapes-frac", feature = "shapes-hyper"))]
    fn the_whole_list_is_here() {
        let names: HashSet<String> = specs().iter().flat_map(|s| std::iter::once(s.name).chain(s.aka.iter().copied())).map(|n| n.to_lowercase()).collect();
        let missing: Vec<&str> = EXPECTED.iter().copied().filter(|n| !names.contains(&n.to_lowercase())).collect();
        assert!(missing.is_empty(), "missing: {missing:?}");
        let johnson = specs().iter().filter(|s| s.family == "Johnson solids").count();
        assert_eq!(johnson, 92);
    }

    #[allow(dead_code)]
    const EXPECTED: &[&str] = &[
        // Everyday flat shapes
        "circle", "oval", "semicircle", "triangle", "square", "rectangle", "diamond", "star", "heart", "crescent", "cross", "arrow", "ring", "teardrop",
        // Triangles
        "equilateral triangle", "isosceles triangle", "scalene triangle", "right triangle", "acute triangle", "obtuse triangle",
        // Quadrilaterals
        "rhombus", "rhomboid", "parallelogram", "trapezoid", "trapezium", "isosceles trapezoid", "kite", "dart", "arrowhead",
        // Polygons by side count
        "pentagon", "hexagon", "heptagon", "octagon", "nonagon", "decagon", "hendecagon", "dodecagon", "tridecagon", "tetradecagon", "pentadecagon",
        "hexadecagon", "heptadecagon", "octadecagon", "enneadecagon", "icosagon", "triacontagon", "tetracontagon", "pentacontagon", "hectogon",
        "chiliagon", "myriagon", "megagon", "apeirogon",
        // Basic solids
        "sphere", "hemisphere", "cube", "cuboid", "rectangular prism", "cylinder", "cone", "pyramid", "triangular prism", "torus", "donut", "egg", "ovoid", "capsule",
        // Curved flat shapes
        "ellipse", "sector", "segment", "quadrant", "annulus", "lune", "lens", "vesica piscis", "stadium", "pill", "squircle", "superellipse",
        "Reuleaux triangle", "arbelos", "salinon", "trefoil", "quatrefoil", "cinquefoil", "mandorla", "triquetra",
        // Star polygons
        "pentagram", "hexagram", "heptagram", "octagram", "enneagram", "decagram",
        // Symbolic and everyday forms
        "chevron", "lozenge", "Greek cross", "Latin cross", "gear", "starburst", "shield", "keyhole", "hourglass", "bowtie", "kidney", "bean", "zigzag",
        "wave", "lightning bolt", "speech bubble",
        // Prisms and related solids
        "pentagonal prism", "hexagonal prism", "antiprism", "parallelepiped", "rhombohedron", "frustum", "wedge", "bipyramid", "trapezohedron", "cupola",
        "rotunda", "prismatoid",
        // Platonic solids
        "tetrahedron", "hexahedron", "octahedron", "dodecahedron", "icosahedron",
        // Conic sections and classic curves
        "parabola", "hyperbola", "catenary", "cycloid", "epicycloid", "hypocycloid", "epitrochoid", "hypotrochoid", "cardioid", "nephroid", "deltoid",
        "astroid", "limaçon", "lemniscate", "Cassini oval", "rose curve", "Lissajous curve", "tractrix", "cissoid", "conchoid", "witch of Agnesi",
        "folium of Descartes", "butterfly curve", "involute",
        // Spirals
        "Archimedean spiral", "logarithmic spiral", "golden spiral", "Fibonacci spiral", "Fermat's spiral", "hyperbolic spiral", "Euler spiral", "clothoid", "helix",
        // Archimedean solids
        "truncated tetrahedron", "cuboctahedron", "truncated cube", "truncated octahedron", "rhombicuboctahedron", "truncated cuboctahedron", "snub cube",
        "icosidodecahedron", "truncated dodecahedron", "truncated icosahedron", "soccer ball", "rhombicosidodecahedron", "truncated icosidodecahedron",
        "snub dodecahedron",
        // Catalan solids
        "triakis tetrahedron", "rhombic dodecahedron", "triakis octahedron", "tetrakis hexahedron", "deltoidal icositetrahedron", "disdyakis dodecahedron",
        "pentagonal icositetrahedron", "rhombic triacontahedron", "triakis icosahedron", "pentakis dodecahedron", "deltoidal hexecontahedron",
        "disdyakis triacontahedron", "pentagonal hexecontahedron",
        // Kepler–Poinsot star solids
        "small stellated dodecahedron", "great stellated dodecahedron", "great dodecahedron", "great icosahedron",
        // Other polyhedra
        "scutoid", "Kelvin cell", "Weaire–Phelan structure",
        // Curved solids and surfaces
        "oblate spheroid", "prolate spheroid", "ellipsoid", "paraboloid", "hyperboloid of one sheet", "hyperboloid of two sheets", "hyperbolic paraboloid",
        "saddle", "double cone", "spherical cap", "spherical wedge", "catenoid", "helicoid", "gyroid", "superellipsoid", "superegg", "oloid", "sphericon",
        "Steinmetz solid", "Reuleaux tetrahedron", "Meissner body", "gömböc", "horn torus", "spindle torus", "Gabriel's horn", "pseudosphere",
        // Topological shapes
        "Möbius strip", "Klein bottle", "Boy's surface", "Roman surface", "cross-cap", "double torus", "trefoil knot", "figure-eight knot", "torus knot",
        "Hopf link", "Borromean rings", "Seifert surface", "Alexander horned sphere",
        // Fractals
        "Mandelbrot set", "Julia set", "Koch snowflake", "Sierpiński triangle", "Sierpiński carpet", "Sierpiński tetrahedron", "Menger sponge", "Cantor set",
        "dragon curve", "Hilbert curve", "Peano curve", "Gosper curve", "Lévy C curve", "Barnsley fern", "Apollonian gasket", "Pythagoras tree",
        "Vicsek fractal", "T-square", "Mandelbulb", "Lorenz attractor",
        // Tiling shapes
        "polyominoes", "domino", "tromino", "tetromino", "pentomino", "polyiamonds", "polyhexes", "Penrose kite and dart", "Penrose rhombs",
        "hat monotile", "spectre monotile", "Voronoi cell",
        // Higher-dimensional shapes
        "tesseract", "hypercube", "5-cell", "16-cell", "24-cell", "120-cell", "600-cell", "penteract", "simplex", "cross-polytope", "hypersphere", "glome",
        "spherinder", "cubinder", "duocylinder", "Clifford torus", "Calabi–Yau manifold",
    ];
}
