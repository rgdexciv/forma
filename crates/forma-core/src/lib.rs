//! Forma core. Geometry kernels, the equation engine and the engineering
//! solvers, exposed to JavaScript through one `Engine` object.
//!
//! Bulk data never crosses the boundary by copy. The engine owns flat
//! `f32`/`u32` buffers and hands out their address and length; the browser
//! wraps them as typed-array views on WebAssembly memory. Small structured
//! answers (a metric set, a solver result) return as JSON strings.

pub mod atlas;
pub mod engineering;
pub mod geometry;
pub mod history;
pub mod math;
pub mod shapes;

use engineering::fields::{arrows, Particles, Surface, VectorField};
use engineering::{linalg, truss};
use geometry::brep::{triangulate_2d, FaceKind, MeshBuffers, Solid};
use geometry::ribbon::Ribbon;
use geometry::sketch::{self, Shape, SnapOptions};
use geometry::{slice, unfold};
use glam::{DVec2, DVec3};
use history::History;
use math::ast::{parse, Ast, Dim, ParseError};
use math::{proof, solver};
use serde_json::json;
use std::collections::HashMap;
use std::rc::Rc;
use wasm_bindgen::prelude::*;

/// Which buffer set to read.
#[wasm_bindgen]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Solid,
    Footprint,
    Edges,
    Ink,
    Section,
    SectionLine,
    Unfold,
    UnfoldLine,
    Cubes,
    Surface,
    Path,
    Particles,
    Arrows,
    Lattice,
    Warp,
    WarpEdges,
    Truss,
    Samples,
    /// A library shape: its faces and surfaces.
    Shape,
    /// A library shape's lines, by tone.
    ShapeInk,
    ShapeFaint,
    ShapeAccent,
    /// A library shape's point cloud.
    ShapePoints,
    /// A shape in four or more dimensions: `Positions` holds `dim` coordinates
    /// per vertex, `Indices` its surface triangles.
    Hyper,
    /// Edges of the same shape, as index pairs in `Indices`.
    HyperEdges,
    /// A plane's cut through a closed library shape: the filled section.
    ShapeCut,
    /// The same cut's outline.
    ShapeCutLine,
    /// Corners of a faceted library shape, one point each.
    ShapeCorners,
}

/// Which channel of the set. `Indices` and `TriFace` are `u32`, the rest `f32`.
#[wasm_bindgen]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Chan {
    Positions,
    Normals,
    Uvs,
    Others,
    Params,
    Scalars,
    Indices,
    TriFace,
}

#[wasm_bindgen]
pub struct Engine {
    profile: Vec<DVec2>,
    profile_dirty: bool,
    solid: Option<Solid>,
    solid_mesh: MeshBuffers,
    footprint: MeshBuffers,
    edges: Ribbon,
    ink: Ribbon,
    section_mesh: MeshBuffers,
    section_line: Ribbon,
    unfold_mesh: MeshBuffers,
    unfold_line: Ribbon,
    cubes: Vec<f32>,
    surface: Option<Surface>,
    surface_mesh: MeshBuffers,
    surface_scalars: Vec<f32>,
    path: Vec<f32>,
    field: Option<VectorField>,
    particles: Particles,
    arrows: Vec<f32>,
    lattice_src: Vec<f32>,
    lattice: Vec<f32>,
    warp_mesh: MeshBuffers,
    warp_edges: Ribbon,
    truss: Ribbon,
    samples: Vec<f32>,
    shape_mesh: MeshBuffers,
    shape_vals: Vec<f32>,
    shape_lines: [Ribbon; 3],
    shape_points: Vec<f32>,
    shape_point_vals: Vec<f32>,
    hyper_coords: Vec<f32>,
    hyper_tris: Vec<u32>,
    hyper_edges: Vec<u32>,
    /// The closed library shape in full precision, kept for its mass properties and sections.
    shape_tri: shapes::kit::TriMesh,
    shape_cut: MeshBuffers,
    shape_cut_line: Ribbon,
    shape_corners: Vec<f32>,
    history: History,
    cache: HashMap<String, Result<Rc<Ast>, ParseError>>,
}

const CREASE: f64 = 0.44; // about 25 degrees
const MIN_HEIGHT: f64 = 1e-6;

fn f32s(v: &[f32]) -> (usize, usize) {
    (v.as_ptr() as usize, v.len())
}
fn u32s(v: &[u32]) -> (usize, usize) {
    (v.as_ptr() as usize, v.len())
}

fn mesh_chan(m: &MeshBuffers, scalars: Option<&Vec<f32>>, c: Chan) -> (usize, usize) {
    match c {
        Chan::Positions => f32s(&m.positions),
        Chan::Normals => f32s(&m.normals),
        Chan::Uvs => f32s(&m.uvs),
        Chan::Indices => u32s(&m.indices),
        Chan::TriFace => u32s(&m.tri_face),
        Chan::Scalars => scalars.map_or((0, 0), |s| f32s(s)),
        _ => (0, 0),
    }
}

fn ribbon_chan(r: &Ribbon, c: Chan) -> (usize, usize) {
    match c {
        Chan::Positions => f32s(&r.positions),
        Chan::Others => f32s(&r.others),
        Chan::Params => f32s(&r.params),
        Chan::Scalars => f32s(&r.scalars),
        Chan::Indices => u32s(&r.indices),
        _ => (0, 0),
    }
}

fn raw_chan(v: &[f32], scalars: Option<&Vec<f32>>, c: Chan) -> (usize, usize) {
    match c {
        Chan::Positions => f32s(v),
        Chan::Scalars => scalars.map_or((0, 0), |s| f32s(s)),
        _ => (0, 0),
    }
}

fn values_for(ast: &Ast, names: &str, values: &[f64]) -> Vec<f64> {
    let names: Vec<&str> = if names.is_empty() { Vec::new() } else { names.split(',').collect() };
    ast.vars.iter().map(|v| names.iter().position(|n| n == v).and_then(|i| values.get(i).copied()).unwrap_or(f64::NAN)).collect()
}

fn err_json(msg: impl std::fmt::Display) -> String {
    json!({ "ok": false, "error": msg.to_string() }).to_string()
}

impl Default for Engine {
    fn default() -> Self {
        Self::new()
    }
}

#[wasm_bindgen]
impl Engine {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Engine {
        Engine {
            profile: Vec::new(),
            profile_dirty: true,
            solid: None,
            solid_mesh: MeshBuffers::default(),
            footprint: MeshBuffers::default(),
            edges: Ribbon::default(),
            ink: Ribbon::default(),
            section_mesh: MeshBuffers::default(),
            section_line: Ribbon::default(),
            unfold_mesh: MeshBuffers::default(),
            unfold_line: Ribbon::default(),
            cubes: Vec::new(),
            surface: None,
            surface_mesh: MeshBuffers::default(),
            surface_scalars: Vec::new(),
            path: Vec::new(),
            field: None,
            particles: Particles::new(0, 1.0, 1),
            arrows: Vec::new(),
            lattice_src: Vec::new(),
            lattice: Vec::new(),
            warp_mesh: MeshBuffers::default(),
            warp_edges: Ribbon::default(),
            truss: Ribbon::default(),
            samples: Vec::new(),
            shape_mesh: MeshBuffers::default(),
            shape_vals: Vec::new(),
            shape_lines: Default::default(),
            shape_points: Vec::new(),
            shape_point_vals: Vec::new(),
            hyper_coords: Vec::new(),
            hyper_tris: Vec::new(),
            hyper_edges: Vec::new(),
            shape_tri: shapes::kit::TriMesh::default(),
            shape_cut: MeshBuffers::default(),
            shape_cut_line: Ribbon::default(),
            shape_corners: Vec::new(),
            history: History::default(),
            cache: HashMap::new(),
        }
    }

    pub fn version() -> String {
        env!("CARGO_PKG_VERSION").to_string()
    }

    // ------------------------------------------------ zero-copy buffers --

    fn chan(&self, group: Group, chan: Chan) -> (usize, usize) {
        match group {
            Group::Solid => mesh_chan(&self.solid_mesh, None, chan),
            Group::Footprint => mesh_chan(&self.footprint, None, chan),
            Group::Edges => ribbon_chan(&self.edges, chan),
            Group::Ink => ribbon_chan(&self.ink, chan),
            Group::Section => mesh_chan(&self.section_mesh, None, chan),
            Group::SectionLine => ribbon_chan(&self.section_line, chan),
            Group::Unfold => mesh_chan(&self.unfold_mesh, None, chan),
            Group::UnfoldLine => ribbon_chan(&self.unfold_line, chan),
            Group::Cubes => raw_chan(&self.cubes, None, chan),
            Group::Surface => mesh_chan(&self.surface_mesh, Some(&self.surface_scalars), chan),
            Group::Path => raw_chan(&self.path, None, chan),
            Group::Particles => raw_chan(&self.particles.positions, Some(&self.particles.speeds), chan),
            Group::Arrows => raw_chan(&self.arrows, None, chan),
            Group::Lattice => raw_chan(&self.lattice, None, chan),
            Group::Warp => mesh_chan(&self.warp_mesh, None, chan),
            Group::WarpEdges => ribbon_chan(&self.warp_edges, chan),
            Group::Truss => ribbon_chan(&self.truss, chan),
            Group::Samples => raw_chan(&self.samples, None, chan),
            Group::Shape => mesh_chan(&self.shape_mesh, Some(&self.shape_vals), chan),
            Group::ShapeInk => ribbon_chan(&self.shape_lines[0], chan),
            Group::ShapeFaint => ribbon_chan(&self.shape_lines[1], chan),
            Group::ShapeAccent => ribbon_chan(&self.shape_lines[2], chan),
            Group::ShapePoints => raw_chan(&self.shape_points, Some(&self.shape_point_vals), chan),
            Group::Hyper => match chan {
                Chan::Positions => f32s(&self.hyper_coords),
                Chan::Indices => u32s(&self.hyper_tris),
                _ => (0, 0),
            },
            Group::HyperEdges => match chan {
                Chan::Indices => u32s(&self.hyper_edges),
                _ => (0, 0),
            },
            Group::ShapeCut => mesh_chan(&self.shape_cut, None, chan),
            Group::ShapeCutLine => ribbon_chan(&self.shape_cut_line, chan),
            Group::ShapeCorners => raw_chan(&self.shape_corners, None, chan),
        }
    }

    /// Address of a buffer in WebAssembly memory.
    pub fn ptr(&self, group: Group, chan: Chan) -> usize {
        self.chan(group, chan).0
    }

    /// Number of elements in a buffer.
    pub fn len(&self, group: Group, chan: Chan) -> usize {
        self.chan(group, chan).1
    }

    // ----------------------------------------------------------- sketch --

    /// Classify a raw stroke given as packed xy pairs. Returns the shape and
    /// its outline as JSON, or `null`.
    pub fn rationalize(&self, points: &[f32], grid: f64) -> String {
        let pts: Vec<DVec2> = points.chunks_exact(2).map(|p| DVec2::new(p[0] as f64, p[1] as f64)).collect();
        let opts = SnapOptions { grid, ..Default::default() };
        match sketch::rationalize(&pts, opts) {
            Some(r) => serde_json::to_string(&r).unwrap_or_else(|_| "null".into()),
            None => "null".into(),
        }
    }

    /// Smooth polyline through control points (packed xy), for open strokes.
    pub fn spline(&self, points: &[f64], closed: bool) -> Vec<f64> {
        let ctrl: Vec<DVec2> = points.chunks_exact(2).map(|p| DVec2::new(p[0], p[1])).collect();
        sketch::catmull_rom(&ctrl, 8, closed).into_iter().flat_map(|p| [p.x, p.y]).collect()
    }

    // ------------------------------------------------------------ solid --

    /// Set the base outline from a shape description. Returns false when the
    /// shape has no closed outline.
    pub fn set_shape(&mut self, shape_json: &str) -> bool {
        match serde_json::from_str::<Shape>(shape_json) {
            Ok(shape) => {
                let p = sketch::profile_of(&shape);
                self.install_profile(p)
            }
            Err(_) => false,
        }
    }

    /// Set the base outline from packed xy pairs.
    pub fn set_profile(&mut self, points: &[f64]) -> bool {
        let mut p: Vec<DVec2> = points.chunks_exact(2).map(|p| DVec2::new(p[0], p[1])).collect();
        if sketch::signed_area(&p) < 0.0 {
            p.reverse();
        }
        self.install_profile(p)
    }

    fn install_profile(&mut self, p: Vec<DVec2>) -> bool {
        if p.len() < 3 || sketch::signed_area(&p).abs() < 1e-12 || p.iter().any(|v| !v.is_finite()) {
            return false;
        }
        self.profile_dirty = self.profile_dirty || p.len() != self.profile.len();
        if !self.profile_dirty {
            // Same vertex count: keep topology, move the vertices.
            if let Some(s) = self.solid.as_mut() {
                let n = p.len();
                for (i, v) in p.iter().enumerate() {
                    s.verts[i].x = v.x;
                    s.verts[i].y = v.y;
                    s.verts[n + i].x = v.x;
                    s.verts[n + i].y = v.y;
                }
            }
        }
        self.profile = p;

        let pts3: Vec<DVec3> = self.profile.iter().map(|v| DVec3::new(v.x, v.y, 0.0)).collect();
        self.ink.clear();
        self.ink.polyline(&pts3, true);

        self.footprint.clear();
        let flat: Vec<f64> = self.profile.iter().flat_map(|v| [v.x, v.y]).collect();
        for v in &self.profile {
            self.footprint.positions.extend_from_slice(&[v.x as f32, v.y as f32, 0.0]);
            self.footprint.normals.extend_from_slice(&[0.0, 0.0, 1.0]);
            self.footprint.uvs.extend_from_slice(&[v.x as f32, v.y as f32]);
        }
        for i in triangulate_2d(&flat) {
            self.footprint.indices.push(i as u32);
        }
        if self.solid.is_some() {
            self.refresh_solid();
        }
        true
    }

    /// The current outline as packed xy pairs.
    pub fn profile(&self) -> Vec<f64> {
        self.profile.iter().flat_map(|p| [p.x, p.y]).collect()
    }

    /// Raise the outline to `height`. A height of zero removes the solid and
    /// leaves the flat sketch.
    pub fn extrude(&mut self, height: f64) -> bool {
        if !(height.abs() >= MIN_HEIGHT) || self.profile.len() < 3 {
            self.solid = None;
            self.solid_mesh.clear();
            self.edges.clear();
            self.profile_dirty = true;
            return false;
        }
        let reuse = !self.profile_dirty && self.solid.as_ref().is_some_and(|s| s.profile_len == self.profile.len());
        if reuse {
            self.solid.as_mut().unwrap().set_height(height.abs());
        } else {
            match Solid::extrude(&self.profile, height) {
                Ok(s) => self.solid = Some(s),
                Err(_) => {
                    self.solid = None;
                    self.solid_mesh.clear();
                    self.edges.clear();
                    return false;
                }
            }
            self.profile_dirty = false;
        }
        self.refresh_solid();
        true
    }

    fn refresh_solid(&mut self) {
        if let Some(s) = &self.solid {
            s.triangulate(&mut self.solid_mesh);
            self.edges.clear();
            for (a, b) in s.sharp_edges(CREASE) {
                self.edges.segment(a, b, 0.0, 0.0);
            }
        }
    }

    /// Exact measures of the outline and the solid.
    pub fn metrics(&self) -> String {
        let base_area = sketch::signed_area(&self.profile).abs();
        let n = self.profile.len();
        let base_perimeter: f64 = (0..n).map(|i| (self.profile[(i + 1) % n] - self.profile[i]).length()).sum();
        match &self.solid {
            Some(s) => {
                let sa = s.surface_area();
                json!({
                    "solid": true, "volume": s.volume(), "surface_area": sa, "base_area": base_area,
                    "base_perimeter": base_perimeter, "lateral_area": sa - 2.0 * base_area, "height": s.height(),
                    "vertices": s.verts.len(), "edges": s.edge_count(), "faces": s.faces.len(), "euler": s.euler(),
                })
            }
            None => json!({
                "solid": false, "volume": 0.0, "surface_area": base_area, "base_area": base_area,
                "base_perimeter": base_perimeter, "lateral_area": 0.0, "height": 0.0,
                "vertices": n, "edges": n, "faces": if n >= 3 { 1 } else { 0 }, "euler": 1,
            }),
        }
        .to_string()
    }

    /// Describe the face a picked triangle belongs to.
    pub fn face_info(&self, triangle: u32) -> String {
        let Some(s) = &self.solid else { return "null".into() };
        let Some(&f) = self.solid_mesh.tri_face.get(triangle as usize) else { return "null".into() };
        let f = f as usize;
        let (n, area) = s.face_normal_area(f);
        let c = s.face_centroid(f);
        let (kind, index) = match s.faces[f].kind {
            FaceKind::Bottom => ("bottom", 0),
            FaceKind::Top => ("top", 0),
            FaceKind::Side(i) => ("side", i),
            FaceKind::Other => ("other", 0),
        };
        json!({ "face": f, "kind": kind, "index": index, "area": area, "centroid": [c.x, c.y, c.z], "normal": [n.x, n.y, n.z] }).to_string()
    }

    /// Cut the solid with a plane. Fills the section buffers.
    pub fn slice(&mut self, px: f64, py: f64, pz: f64, nx: f64, ny: f64, nz: f64) -> String {
        self.section_mesh.clear();
        self.section_line.clear();
        let Some(s) = &self.solid else {
            return json!({ "area": 0.0, "perimeter": 0.0, "loops": 0, "centroid": [px, py, pz] }).to_string();
        };
        let normal = DVec3::new(nx, ny, nz);
        let cs = slice::slice(s, DVec3::new(px, py, pz), normal);
        slice::fill(&cs, normal, &mut self.section_mesh);
        for lp in &cs.loops {
            self.section_line.polyline(lp, true);
        }
        json!({ "area": cs.area, "perimeter": cs.perimeter, "loops": cs.loops.len(), "sides": cs.loops.first().map_or(0, |l| l.len()),
                "centroid": [cs.centroid.x, cs.centroid.y, cs.centroid.z] })
        .to_string()
    }

    /// Unfold the solid into its net. `t` runs from 0 (folded) to 1 (flat).
    pub fn unfold(&mut self, t: f64, star: bool) -> bool {
        let Some(s) = &self.solid else {
            self.unfold_mesh.clear();
            self.unfold_line.clear();
            return false;
        };
        let style = if star { unfold::NetStyle::Star } else { unfold::NetStyle::Strip };
        unfold::unfold(s, style, t, &mut self.unfold_mesh, &mut self.unfold_line);
        true
    }

    /// Fill the solid with whole cubes of edge `unit`.
    pub fn fill_cubes(&mut self, unit: f64) -> String {
        let height = self.solid.as_ref().map_or(0.0, |s| s.height());
        let (centres, per_layer, layers) = geometry::brep::unit_cubes(&self.profile, height, unit);
        self.cubes = centres;
        json!({ "count": per_layer * layers, "per_layer": per_layer, "layers": layers }).to_string()
    }

    // --------------------------------------------------------- equations --

    fn ast(&mut self, src: &str) -> Result<Rc<Ast>, ParseError> {
        if let Some(hit) = self.cache.get(src) {
            return hit.clone();
        }
        if self.cache.len() > 512 {
            self.cache.clear();
        }
        let parsed = parse(src).map(Rc::new);
        self.cache.insert(src.to_string(), parsed.clone());
        parsed
    }

    /// Parse an expression or equation and list its variables.
    pub fn parse(&mut self, src: &str) -> String {
        match self.ast(src) {
            Ok(a) => json!({
                "ok": true, "vars": a.vars, "equation": a.lhs.is_some(),
                "lhs": a.lhs_var().map(|i| a.vars[i].clone()),
            })
            .to_string(),
            Err(e) => json!({ "ok": false, "pos": e.pos, "error": e.msg }).to_string(),
        }
    }

    /// Value of the right side (`side = 0`) or left side (`side = 1`).
    /// `names` is comma-separated and lines up with `values`.
    pub fn evaluate(&mut self, src: &str, names: &str, values: &[f64], side: u8) -> f64 {
        let Ok(a) = self.ast(src) else { return f64::NAN };
        let vals = values_for(&a, names, values);
        let node = if side == 1 { a.lhs.unwrap_or(a.rhs) } else { a.rhs };
        a.eval::<f64, _>(node, &|i| vals[i])
    }

    /// Solve an equation for `target`, holding the other variables fixed.
    pub fn solve(&mut self, src: &str, target: &str, names: &str, values: &[f64], lo: f64, hi: f64) -> String {
        let a = match self.ast(src) {
            Ok(a) => a,
            Err(e) => return err_json(e.msg),
        };
        let Some(ti) = a.var_index(target) else { return err_json(format!("'{target}' is not in the equation")) };
        let vals = values_for(&a, names, values);
        if let Some((i, _)) = vals.iter().enumerate().find(|(i, v)| *i != ti && !v.is_finite()) {
            return err_json(format!("'{}' has no value", a.vars[i]));
        }
        let opts = solver::SolveOptions { lo, hi, ..Default::default() };
        match solver::solve_for(&a, ti, &vals, opts) {
            Ok(s) => json!({ "ok": true, "value": s.value, "iterations": s.iterations, "residual": s.residual }).to_string(),
            Err(e) => err_json(e),
        }
    }

    /// Dimensional analysis. `dims` holds length, force and time exponents
    /// per name; a NaN length exponent marks the variable as unbound.
    pub fn check_units(&mut self, src: &str, names: &str, dims: &[f32], length_unit: &str, force_unit: &str) -> String {
        let a = match self.ast(src) {
            Ok(a) => a,
            Err(e) => return err_json(e.msg),
        };
        let names: Vec<&str> = if names.is_empty() { Vec::new() } else { names.split(',').collect() };
        let table: Vec<Option<Dim>> = a
            .vars
            .iter()
            .map(|v| {
                let i = names.iter().position(|n| n == v)?;
                let d = dims.get(3 * i..3 * i + 3)?;
                if d[0].is_nan() {
                    None
                } else {
                    Some(Dim([d[0], d[1], d[2]]))
                }
            })
            .collect();
        let r = a.check_units(&table);
        let fmt = |d: Option<Dim>| d.map(|d| d.format(length_unit, force_unit, "s"));
        let issues: Vec<String> = r.issues.iter().map(|m| m.replace('L', length_unit).replace('F', force_unit)).collect();
        json!({ "ok": r.ok, "lhs": fmt(r.lhs), "rhs": fmt(r.rhs), "issues": issues }).to_string()
    }

    /// Symbolic derivative of the right side with respect to `var`.
    pub fn differentiate(&mut self, src: &str, var: &str) -> String {
        let a = match self.ast(src) {
            Ok(a) => a,
            Err(e) => return err_json(e.msg),
        };
        let Some(vi) = a.var_index(var) else { return json!({ "ok": true, "text": "0" }).to_string() };
        match a.differentiate(vi) {
            Ok(d) => json!({ "ok": true, "text": d.to_source(d.rhs) }).to_string(),
            Err(e) => err_json(e),
        }
    }

    /// Sample the right side over `var` in `[a, b]` into the Samples buffer
    /// as xy pairs. Returns the number of points.
    pub fn sample(&mut self, src: &str, var: &str, names: &str, values: &[f64], a: f64, b: f64, n: u32) -> usize {
        self.samples.clear();
        let Ok(ast) = self.ast(src) else { return 0 };
        let Some(vi) = ast.var_index(var) else { return 0 };
        let vals = values_for(&ast, names, values);
        let n = n.clamp(2, 4096) as usize;
        for k in 0..n {
            let x = a + (b - a) * k as f64 / (n - 1) as f64;
            let y = ast.eval::<f64, _>(ast.rhs, &|i| if i == vi { x } else { vals[i] });
            self.samples.push(x as f32);
            self.samples.push(y as f32);
        }
        n
    }

    /// Minimum of the right side over `var` in `[a, b]`.
    pub fn minimize(&mut self, src: &str, var: &str, names: &str, values: &[f64], a: f64, b: f64) -> String {
        let ast = match self.ast(src) {
            Ok(a) => a,
            Err(e) => return err_json(e.msg),
        };
        let Some(vi) = ast.var_index(var) else { return err_json(format!("'{var}' is not in the expression")) };
        let vals = values_for(&ast, names, values);
        let (x, y) = solver::minimize_1d(&|x| ast.eval::<f64, _>(ast.rhs, &|i| if i == vi { x } else { vals[i] }), a, b);
        json!({ "ok": y.is_finite(), "x": x, "y": y }).to_string()
    }

    /// Does the Pythagorean theorem apply to this triangle (packed xy)?
    /// `vertex` pins the corner to test, or -1 for the one nearest 90°.
    pub fn pythagorean(&self, points: &[f64], vertex: i32) -> String {
        if points.len() < 6 {
            return "null".into();
        }
        let p = [DVec2::new(points[0], points[1]), DVec2::new(points[2], points[3]), DVec2::new(points[4], points[5])];
        let v = if vertex >= 0 { Some(vertex as usize) } else { None };
        serde_json::to_string(&proof::pythagorean(p, v, 0.05)).unwrap_or_else(|_| "null".into())
    }

    // -------------------------------------------------------------- matrix --

    /// Eigenvalues, eigenvectors, determinant and singular values of a
    /// row-major 3x3 matrix.
    pub fn eigen(&self, m: &[f64]) -> String {
        if m.len() != 9 || m.iter().any(|v| !v.is_finite()) {
            return "null".into();
        }
        let mut a = [0.0; 9];
        a.copy_from_slice(m);
        serde_json::to_string(&linalg::eigen3(a)).unwrap_or_else(|_| "null".into())
    }

    /// Build the reference lattice: grid lines on the three coordinate planes.
    pub fn lattice_build(&mut self, half: u32) {
        let h = half.clamp(1, 20) as i32;
        let e = h as f32;
        self.lattice_src.clear();
        for i in -h..=h {
            let k = i as f32;
            // xy plane
            self.lattice_src.extend_from_slice(&[-e, k, 0.0, e, k, 0.0, k, -e, 0.0, k, e, 0.0]);
            // xz plane
            self.lattice_src.extend_from_slice(&[-e, 0.0, k, e, 0.0, k, k, 0.0, -e, k, 0.0, e]);
            // yz plane
            self.lattice_src.extend_from_slice(&[0.0, -e, k, 0.0, e, k, 0.0, k, -e, 0.0, k, e]);
        }
        self.lattice = self.lattice_src.clone();
    }

    /// Deform the lattice and the solid by the matrix, blended from the
    /// identity (`k = 0`) to the full map (`k = 1`).
    pub fn warp(&mut self, m: &[f64], k: f64) -> bool {
        if m.len() != 9 || m.iter().any(|v| !v.is_finite()) {
            return false;
        }
        let mut full = [0.0; 9];
        full.copy_from_slice(m);
        let a = linalg::blend(&full, k);
        linalg::warp_points(&a, &self.lattice_src, &mut self.lattice);

        self.warp_mesh.clear();
        self.warp_edges.clear();
        if let Some(s) = &self.solid {
            linalg::warp_points(&a, &self.solid_mesh.positions, &mut self.warp_mesh.positions);
            self.warp_mesh.indices.extend_from_slice(&self.solid_mesh.indices);
            self.warp_mesh.uvs.extend_from_slice(&self.solid_mesh.uvs);
            self.warp_mesh.normals.resize(self.warp_mesh.positions.len(), 0.0);
            let det = a[0] * (a[4] * a[8] - a[5] * a[7]) - a[1] * (a[3] * a[8] - a[5] * a[6]) + a[2] * (a[3] * a[7] - a[4] * a[6]);
            let sign = if det < 0.0 { -1.0 } else { 1.0 };
            let pos = &self.warp_mesh.positions;
            let p = |i: u32| DVec3::new(pos[3 * i as usize] as f64, pos[3 * i as usize + 1] as f64, pos[3 * i as usize + 2] as f64);
            for t in self.warp_mesh.indices.chunks_exact(3) {
                let n = (p(t[1]) - p(t[0])).cross(p(t[2]) - p(t[0])).normalize_or_zero() * sign;
                for &i in t {
                    let o = 3 * i as usize;
                    self.warp_mesh.normals[o] = n.x as f32;
                    self.warp_mesh.normals[o + 1] = n.y as f32;
                    self.warp_mesh.normals[o + 2] = n.z as f32;
                }
            }
            let apply = |v: DVec3| DVec3::new(a[0] * v.x + a[1] * v.y + a[2] * v.z, a[3] * v.x + a[4] * v.y + a[5] * v.z, a[6] * v.x + a[7] * v.y + a[8] * v.z);
            for (p0, p1) in s.sharp_edges(CREASE) {
                self.warp_edges.segment(apply(p0), apply(p1), 0.0, 0.0);
            }
        }
        true
    }

    // ------------------------------------------------------------- surface --

    pub fn surface_set(&mut self, src: &str) -> String {
        match Surface::new(src) {
            Ok(s) => {
                self.surface = Some(s);
                json!({ "ok": true }).to_string()
            }
            Err(e) => err_json(e),
        }
    }

    /// Rebuild the surface mesh on an `n × n` grid over `[-half, half]²`.
    pub fn surface_mesh(&mut self, n: u32, half: f64, t: f64) -> String {
        let Some(s) = &self.surface else { return "null".into() };
        let st = s.mesh(n as usize, half, t, &mut self.surface_mesh, &mut self.surface_scalars);
        json!({ "z_min": st.z_min, "z_max": st.z_max, "grad_max": st.grad_max }).to_string()
    }

    /// `[height, ∂f/∂x, ∂f/∂y]` at a point.
    pub fn surface_probe(&self, x: f64, y: f64, t: f64) -> Vec<f64> {
        match &self.surface {
            Some(s) => {
                let (gx, gy) = s.gradient(x, y, t);
                vec![s.height(x, y, t), gx, gy]
            }
            None => vec![f64::NAN; 3],
        }
    }

    /// Gradient descent from `(x, y)`; fills the Path buffer and returns the
    /// number of points.
    pub fn surface_descend(&mut self, x: f64, y: f64, t: f64, rate: f64, steps: u32, half: f64) -> usize {
        match &self.surface {
            Some(s) => s.descend(x, y, t, rate, steps.min(5000) as usize, half, &mut self.path),
            None => {
                self.path.clear();
                0
            }
        }
    }

    // --------------------------------------------------------------- field --

    pub fn field_set(&mut self, fx: &str, fy: &str, fz: &str) -> String {
        match VectorField::new(fx, fy, fz) {
            Ok(f) => {
                self.field = Some(f);
                json!({ "ok": true }).to_string()
            }
            Err(e) => err_json(e),
        }
    }

    pub fn field_seed(&mut self, count: u32, half: f64, seed: u32) {
        self.particles = Particles::new(count.min(50_000) as usize, half, seed as u64 + 0x9E37_79B9);
    }

    /// Advance the flow particles by `dt` with RK4.
    pub fn field_step(&mut self, t: f64, dt: f64) {
        if let Some(f) = &self.field {
            self.particles.step(f, t, dt);
        }
    }

    /// Sample arrows on a lattice into the Arrows buffer. Returns the
    /// largest magnitude.
    pub fn field_arrows(&mut self, per_axis: u32, half: f64, t: f64) -> f64 {
        match &self.field {
            Some(f) => arrows(f, per_axis.min(16) as usize, half, t, &mut self.arrows),
            None => {
                self.arrows.clear();
                0.0
            }
        }
    }

    /// Field value, divergence and curl at a point.
    pub fn field_probe(&self, x: f64, y: f64, z: f64, t: f64) -> String {
        let Some(f) = &self.field else { return "null".into() };
        let p = DVec3::new(x, y, z);
        let v = f.eval(p, t);
        let c = f.curl(p, t);
        json!({ "f": [v.x, v.y, v.z], "div": f.divergence(p, t), "curl": [c.x, c.y, c.z] }).to_string()
    }

    pub fn field_flux_sphere(&self, cx: f64, cy: f64, cz: f64, radius: f64, t: f64) -> f64 {
        self.field.as_ref().map_or(f64::NAN, |f| f.flux_sphere(DVec3::new(cx, cy, cz), radius, 40, t))
    }

    #[allow(clippy::too_many_arguments)]
    pub fn field_flux_square(&self, cx: f64, cy: f64, cz: f64, nx: f64, ny: f64, nz: f64, half: f64, t: f64) -> f64 {
        self.field.as_ref().map_or(f64::NAN, |f| f.flux_square(DVec3::new(cx, cy, cz), DVec3::new(nx, ny, nz), half, 48, t))
    }

    // --------------------------------------------------------------- truss --

    /// Solve a truss given as JSON. Fills the Truss ribbon with one segment
    /// per member whose scalar is its utilization (-1 compression .. +1 tension).
    pub fn truss_solve(&mut self, model_json: &str) -> String {
        self.truss.clear();
        let model: truss::TrussModel = match serde_json::from_str(model_json) {
            Ok(m) => m,
            Err(e) => return err_json(format!("bad truss model: {e}")),
        };
        let node = |i: usize| model.nodes.get(i).map(|n| DVec3::new(n[0], n[1], n[2]));
        let result = truss::solve(&model);
        for (i, m) in model.members.iter().enumerate() {
            if let (Some(a), Some(b)) = (node(m.a), node(m.b)) {
                let u = result.as_ref().map_or(0.0, |r| r.utilization[i]) as f32;
                self.truss.segment(a, b, u, u);
            }
        }
        match result {
            Ok(r) => {
                let mut v = serde_json::to_value(&r).unwrap_or(json!({}));
                v["ok"] = json!(true);
                v.to_string()
            }
            Err(e) => err_json(e),
        }
    }

    // --------------------------------------------------------------- atlas --

    pub fn atlas_catalog() -> String {
        atlas::catalog::CATALOG_JSON.to_string()
    }

    /// Ids of matching entries, best first, as a JSON array.
    pub fn atlas_search(query: &str, level: &str, subject: &str) -> String {
        serde_json::to_string(&atlas::catalog::search(query, level, subject)).unwrap_or_else(|_| "[]".into())
    }

    // -------------------------------------------------------------- shapes --

    /// The shape library: families and every shape with its parameters.
    pub fn shapes_catalog() -> String {
        shapes::catalog_json()
    }

    /// Ids of shapes matching the query, best first, as a JSON array.
    pub fn shapes_search(query: &str, family: &str) -> String {
        serde_json::to_string(&shapes::search(query, family)).unwrap_or_else(|_| "[]".into())
    }

    /// Build a library shape into the Shape* and Hyper buffers. `params` is
    /// a JSON object of values by key. Returns its facts, notes, animation and
    /// framing as JSON.
    pub fn shape_build(&mut self, id: &str, params: &str) -> String {
        let p: serde_json::Value = serde_json::from_str(params).unwrap_or(json!({}));
        self.shape_mesh.clear();
        self.shape_vals.clear();
        for r in &mut self.shape_lines {
            r.clear();
        }
        self.shape_points.clear();
        self.shape_point_vals.clear();
        self.hyper_coords.clear();
        self.hyper_tris.clear();
        self.hyper_edges.clear();
        self.shape_tri = shapes::kit::TriMesh::default();
        self.shape_cut.clear();
        self.shape_cut_line.clear();
        self.shape_corners.clear();
        let (mut b, _) = match shapes::build(id, &p) {
            Ok(r) => r,
            Err(e) => return err_json(e),
        };
        let m = &b.mesh;
        for (p, n) in m.pos.iter().zip(&m.nrm) {
            self.shape_mesh.positions.extend_from_slice(&[p.x as f32, p.y as f32, p.z as f32]);
            self.shape_mesh.normals.extend_from_slice(&[n.x as f32, n.y as f32, n.z as f32]);
        }
        for t in &m.tri {
            self.shape_mesh.indices.extend_from_slice(t);
        }
        self.shape_vals.extend_from_slice(&m.val);
        for l in &b.lines {
            let r = &mut self.shape_lines[match l.tone {
                shapes::Tone::Ink => 0,
                shapes::Tone::Faint => 1,
                shapes::Tone::Accent => 2,
            }];
            r.polyline(&l.pts, l.closed);
        }
        for q in &b.points {
            self.shape_points.extend_from_slice(&[q.x as f32, q.y as f32, q.z as f32]);
        }
        self.shape_point_vals.extend_from_slice(&b.point_vals);
        if let Some(h) = &b.hyper {
            self.hyper_coords.extend(h.coords.iter().map(|&c| c as f32));
            for t in &h.tris {
                self.hyper_tris.extend_from_slice(t);
            }
            for e in &h.edges {
                self.hyper_edges.extend_from_slice(e);
            }
        }
        let mut info = b.info();
        info["ok"] = json!(true);
        // Flat faces everywhere: every triangle's corners carry its own normal.
        let faceted = !m.tri.is_empty()
            && m.tri.iter().all(|t| {
                let [a, b2, c] = t.map(|i| m.pos[i as usize]);
                let n = (b2 - a).cross(c - a).normalize_or_zero();
                n == DVec3::ZERO || t.iter().all(|&i| m.nrm[i as usize].dot(n) > 1.0 - 1e-9)
            });
        if faceted && b.kind == shapes::Kind::Space {
            let size = b.bounds().map_or(1.0, |(lo, hi)| (hi - lo).max_element().max(1e-9));
            let mut seen = std::collections::HashSet::new();
            for p in &m.pos {
                let k = ((p.x / size * 1e7).round() as i64, (p.y / size * 1e7).round() as i64, (p.z / size * 1e7).round() as i64);
                if seen.insert(k) {
                    self.shape_corners.extend_from_slice(&[p.x as f32, p.y as f32, p.z as f32]);
                }
            }
            // A corner on every one of thousands of facets is noise, not information.
            if seen.len() > 2500 {
                self.shape_corners.clear();
            }
        }
        info["faceted"] = json!(faceted);
        info["corners"] = json!(self.shape_corners.len() / 3);
        if b.solid {
            self.shape_tri = std::mem::take(&mut b.mesh);
        }
        info.to_string()
    }

    /// Mass properties per unit density of the solid (`Group::Solid`) or the
    /// closed library shape (`Group::Shape`), by the divergence theorem.
    pub fn mass_properties(&self, group: Group) -> String {
        let props = match group {
            Group::Solid => match &self.solid {
                Some(s) => {
                    let faces: Vec<Vec<DVec3>> = (0..s.faces.len()).map(|f| s.face_points(f)).collect();
                    geometry::mass::of_polygons(faces.iter().map(|f| f.as_slice()))
                }
                None => geometry::mass::MassProps::default(),
            },
            Group::Shape => geometry::mass::of_mesh(&self.shape_tri.pos, &self.shape_tri.tri),
            _ => geometry::mass::MassProps::default(),
        };
        serde_json::to_string(&props).unwrap_or_else(|_| err_json("no properties"))
    }

    /// Cut the closed library shape with a plane. Fills the ShapeCut and
    /// ShapeCutLine buffers and returns the section's properties.
    pub fn shape_section(&mut self, px: f64, py: f64, pz: f64, nx: f64, ny: f64, nz: f64) -> String {
        self.shape_cut.clear();
        self.shape_cut_line.clear();
        let (point, normal) = (DVec3::new(px, py, pz), DVec3::new(nx, ny, nz));
        let s = geometry::cut::cut(&self.shape_tri.pos, &self.shape_tri.tri, point, normal);
        geometry::cut::fill(&s, point, normal, &mut self.shape_cut);
        for lp in &s.loops {
            self.shape_cut_line.polyline(lp, true);
        }
        for lp in &s.open {
            self.shape_cut_line.polyline(lp, false);
        }
        serde_json::to_string(&s.props).unwrap_or_else(|_| err_json("no section"))
    }

    // ------------------------------------------------------------- history --

    pub fn history_push(&mut self, label: &str, key: &str, state: &str) {
        self.history.push(label, key, state);
    }

    pub fn history_seal(&mut self) {
        self.history.seal();
    }

    pub fn history_undo(&mut self) -> Option<String> {
        self.history.undo().map(str::to_string)
    }

    pub fn history_redo(&mut self) -> Option<String> {
        self.history.redo().map(str::to_string)
    }

    pub fn history_status(&self) -> String {
        json!({
            "can_undo": self.history.can_undo(), "can_redo": self.history.can_redo(),
            "undo_label": self.history.undo_label(), "redo_label": self.history.redo_label(),
        })
        .to_string()
    }

    pub fn history_clear(&mut self) {
        self.history.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn val(s: &str) -> serde_json::Value {
        serde_json::from_str(s).unwrap()
    }

    #[test]
    fn mass_and_section_of_a_library_cube() {
        let mut e = Engine::new();
        let info = val(&e.shape_build("cube", "{}"));
        assert_eq!(info["ok"], true);
        assert_eq!(info["faceted"], true);
        assert_eq!(info["corners"], 8);
        assert_eq!(e.len(Group::ShapeCorners, Chan::Positions), 24);
        let m = val(&e.mass_properties(Group::Shape));
        assert_eq!(m["ok"], true);
        let b = m["bounds"].as_array().unwrap().iter().map(|x| x.as_f64().unwrap()).collect::<Vec<_>>();
        let a = b[3] - b[0];
        let v = m["volume"].as_f64().unwrap();
        assert!((v - a * a * a).abs() < 1e-9 * a * a * a);
        let i0 = m["principal"][0].as_f64().unwrap();
        assert!((i0 - v * a * a / 6.0).abs() < 1e-9 * i0);
        let c = [(b[0] + b[3]) / 2.0, (b[1] + b[4]) / 2.0, (b[2] + b[5]) / 2.0];
        let s = val(&e.shape_section(c[0], c[1], c[2], 0.0, 0.0, 1.0));
        assert!((s["area"].as_f64().unwrap() - a * a).abs() < 1e-9);
        assert!(e.len(Group::ShapeCut, Chan::Indices) > 0);
        assert!(e.len(Group::ShapeCutLine, Chan::Positions) > 0);
        // A smooth shape is not faceted and shows no corners.
        let sphere = val(&e.shape_build("sphere", "{}"));
        assert_eq!(sphere["faceted"], false);
        assert_eq!(sphere["corners"], 0);
        assert_eq!(e.len(Group::ShapeCut, Chan::Indices), 0);
    }

    #[test]
    fn mass_of_the_drawn_solid() {
        let mut e = Engine::new();
        assert!(e.set_shape(r#"{"kind":"rectangle","cx":1,"cy":2,"w":4,"d":3,"angle":0}"#));
        assert!(e.extrude(5.0));
        let m = val(&e.mass_properties(Group::Solid));
        assert!((m["volume"].as_f64().unwrap() - 60.0).abs() < 1e-9);
        let c: Vec<f64> = m["centroid"].as_array().unwrap().iter().map(|x| x.as_f64().unwrap()).collect();
        assert!((c[0] - 1.0).abs() < 1e-9 && (c[1] - 2.0).abs() < 1e-9 && (c[2] - 2.5).abs() < 1e-9);
        assert!((m["inertia"][8].as_f64().unwrap() - 60.0 * 25.0 / 12.0).abs() < 1e-9);
    }
}
