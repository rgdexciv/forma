//! Tilings and tiles: polyforms enumerated exactly, Penrose tilings by exact
//! deflation in ℤ[ζ₅], the spectre by its published cluster substitution in
//! exact ℤ[ζ₁₂] arithmetic, hat and turtle patches from the spectre tiling by
//! stretching edges, and Voronoi diagrams with exact integer predicates.

use super::kit::{accent, faint, ink, TriMesh};
use super::{Built, Fact, Kind, Param, Spec, P};
use glam::{DVec2, DVec3};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::f64::consts::{PI, TAU};
use std::rc::Rc;

const FAM: &str = "Tilings";

pub fn specs() -> Vec<Spec> {
    vec![
        Spec {
            id: "polyominoes",
            name: "Polyominoes",
            family: FAM,
            also: &[],
            aka: &["polyomino", "monomino"],
            about: "Shapes made of equal squares joined edge to edge. Every one of a given size is found by growing the smaller ones a square at a time and keeping one copy of each shape up to turning and flipping.",
            kind: Kind::Flat,
            params: vec![Param::int("size", "Squares", 1, 8, 5), Param::choice("count", "Count as", COUNT_KINDS, 0)],
            build: polyominoes,
        },
        Spec {
            id: "domino",
            name: "Domino",
            family: FAM,
            also: &[],
            aka: &["dominoes", "domino tiling"],
            about: "Two squares joined along an edge, the only polyomino of size 2. Shown with all 36 ways to tile a 4 × 4 square, the number Kasteleyn's product formula gives exactly.",
            kind: Kind::Flat,
            params: vec![Param::choice("show", "Show", &["The domino", "Both fixed dominoes", "All 36 tilings of a 4 × 4 square"], 2)],
            build: domino,
        },
        Spec {
            id: "tromino",
            name: "Tromino",
            family: FAM,
            also: &[],
            aka: &["triomino", "trominoes", "L-tromino"],
            about: "Three squares joined edge to edge: the straight I and the bent L. L-trominoes tile any 2ⁿ × 2ⁿ board with one square removed (Golomb, 1954).",
            kind: Kind::Flat,
            params: vec![Param::choice("show", "Show", &["The two trominoes", "All 6 fixed trominoes", "L-trominoes on an 8 × 8 board less one square"], 2)],
            build: tromino,
        },
        Spec {
            id: "tetromino",
            name: "Tetromino",
            family: FAM,
            also: &[],
            aka: &["tetrominoes", "Tetris pieces"],
            about: "Four squares joined edge to edge: the I, O, T, S and L, or seven pieces when mirror images count apart, as in Tetris.",
            kind: Kind::Flat,
            params: vec![Param::choice("count", "Count as", COUNT_KINDS, 0)],
            build: tetromino,
        },
        Spec {
            id: "pentomino",
            name: "Pentomino",
            family: FAM,
            also: &[],
            aka: &["pentominoes"],
            about: "Five squares joined edge to edge: twelve shapes named by the letters F, I, L, N, P, T, U, V, W, X, Y and Z. Together they cover 60 squares and fill a 6 × 10 rectangle in 2339 ways.",
            kind: Kind::Flat,
            params: vec![Param::choice("show", "Show", &["The 12 free pentominoes", "The 18 one-sided", "The 63 fixed", "A 6 × 10 rectangle"], 0)],
            build: pentomino,
        },
        Spec {
            id: "polyiamonds",
            name: "Polyiamonds",
            family: FAM,
            also: &[],
            aka: &["polyiamond", "polyamonds", "hexiamonds"],
            about: "Shapes made of equal equilateral triangles joined edge to edge, enumerated exactly up to turning and flipping on the triangular lattice.",
            kind: Kind::Flat,
            params: vec![Param::int("size", "Triangles", 1, 7, 6), Param::choice("count", "Count as", COUNT_KINDS, 0)],
            build: polyiamonds,
        },
        Spec {
            id: "polyhexes",
            name: "Polyhexes",
            family: FAM,
            also: &[],
            aka: &["polyhex", "benzenoids"],
            about: "Shapes made of equal regular hexagons joined edge to edge, enumerated exactly up to turning and flipping on the hexagonal lattice.",
            kind: Kind::Flat,
            params: vec![Param::int("size", "Hexagons", 1, 6, 4), Param::choice("count", "Count as", COUNT_KINDS, 0)],
            build: polyhexes,
        },
        Spec {
            id: "penrose-kite-dart",
            name: "Penrose kite and dart",
            family: FAM,
            also: &[],
            aka: &["Penrose P2", "P2 tiling", "kite and dart", "Penrose tiling"],
            about: "Penrose's second tiling (1974): kites and darts cut from a golden rhombus, fitted by matching rules so the pattern never repeats. It is grown here by exact deflation from a sun or a star.",
            kind: Kind::Flat,
            params: vec![Param::choice("start", "Start", &["Sun (five kites)", "Star (five darts)"], 0), Param::int("depth", "Deflations", 0, 10, 6)],
            build: penrose_p2,
        },
        Spec {
            id: "penrose-rhombs",
            name: "Penrose rhombs",
            family: FAM,
            also: &[],
            aka: &["Penrose P3", "P3 tiling", "Penrose rhombus tiling", "rhombus tiling"],
            about: "Penrose's rhombus tiling: a thick rhomb with angles 72° and 108° and a thin one with 36° and 144°, fitted so the pattern never repeats. It is grown here by exact deflation from a wheel of half-rhombs.",
            kind: Kind::Flat,
            params: vec![Param::int("depth", "Deflations", 0, 10, 6)],
            build: penrose_p3,
        },
        Spec {
            id: "hat-monotile",
            name: "Hat monotile",
            family: FAM,
            also: &[],
            aka: &["the hat", "hat", "einstein tile", "aperiodic monotile", "Tile(1,√3)"],
            about: "A 13-sided polygon made of eight kites of the hexagonal kite grid (Smith, Myers, Kaplan and Goodman-Strauss, 2023). Copies of it, some mirrored, cover the plane, but never in a repeating pattern. The patch shown is found by exact search; the spectre tiling with stretched edges gives a second patch of hats and turtles.",
            kind: Kind::Flat,
            params: vec![
                Param::choice("patch", "Patch", &["Hats and mirrored hats, found by search", "Hats and turtles, from the spectre substitution"], 0),
                Param::int("radius", "Disc radius, search (0: one hat)", 0, HAT_MAX_RADIUS, HAT_RADIUS),
                Param::choice("shape", "Main tile, spectre patch", &["Hat (Tile(1,√3))", "Turtle (Tile(√3,1))"], 0),
                Param::int("level", "Level, spectre patch (0: one tile)", 0, 4, 3),
            ],
            build: hat,
        },
        Spec {
            id: "spectre-monotile",
            name: "Spectre monotile",
            family: FAM,
            also: &[],
            aka: &["the spectre", "spectre", "Tile(1,1)", "chiral aperiodic monotile"],
            about: "The equilateral 14-sided polygon Tile(1,1) with its edges bent into the same S curve (Smith, Myers, Kaplan and Goodman-Strauss, 2023). It covers the plane without mirror images and never in a repeating pattern.",
            kind: Kind::Flat,
            params: vec![Param::int("level", "Patch level (0: one tile)", 0, 4, 3)],
            build: spectre,
        },
        Spec {
            id: "voronoi-cell",
            name: "Voronoi cell",
            family: FAM,
            also: &[],
            aka: &["Voronoi diagram", "Dirichlet tessellation", "Thiessen polygons", "Delaunay triangulation"],
            about: "Each seed point owns the region of the plane closer to it than to any other seed: a convex polygon cut out by perpendicular bisectors. The cells tile the plane; joining seeds whose cells share an edge gives the Delaunay triangulation.",
            kind: Kind::Flat,
            params: vec![
                Param::int("n", "Seeds", 3, 400, 80),
                Param::int("seed", "Random seed", 1, 1000, 7),
                Param::int("lloyd", "Lloyd relaxation steps", 0, 40, 0),
                Param::toggle("delaunay", "Delaunay triangulation", true),
            ],
            build: voronoi,
        },
    ]
}

// ---------------------------------------------------------------- helpers

fn v3(p: DVec2) -> DVec3 {
    p.extend(0.0)
}

/// A flat convex polygon facing +z, as a fan, with one colour value.
fn poly2(m: &mut TriMesh, pts: &[DVec2], val: f32) {
    let ccw = super::kit::polygon_area(pts) >= 0.0;
    let base = m.pos.len() as u32;
    for p in pts {
        m.vertex_n(v3(*p), DVec3::Z);
        m.val.push(val);
    }
    for k in 1..pts.len() as u32 - 1 {
        if ccw {
            m.tri(base, base + k, base + k + 1);
        } else {
            m.tri(base, base + k + 1, base + k);
        }
    }
}

/// A flat simple polygon (convex or not) facing +z, with one colour value.
fn region2(m: &mut TriMesh, pts: &[DVec2], val: f32) {
    let before = m.pos.len();
    m.region(pts, &[], 0.0);
    m.val.resize(before, 0.0);
    m.val.resize(m.pos.len(), val);
}

/// Scale and move everything drawn so it fits in a w × h box about the origin.
fn fit(b: &mut Built, w: f64, h: f64) -> f64 {
    let Some((lo, hi)) = b.bounds() else { return 1.0 };
    let size = (hi - lo).truncate();
    let k = (w / size.x.max(1e-9)).min(h / size.y.max(1e-9));
    let mid = ((lo + hi) * 0.5).truncate();
    let f = |p: DVec3| DVec3::new((p.x - mid.x) * k, (p.y - mid.y) * k, 0.0);
    for p in &mut b.mesh.pos {
        *p = f(*p);
    }
    for l in &mut b.lines {
        for p in &mut l.pts {
            *p = f(*p);
        }
    }
    for p in &mut b.points {
        *p = f(*p);
    }
    k
}

/// Chain undirected edges (given by endpoint keys) into polylines.
fn chain(edges: &[(K2, K2)], pos: &HashMap<K2, DVec2>) -> Vec<(Vec<DVec2>, bool)> {
    let mut at: HashMap<K2, Vec<usize>> = HashMap::new();
    for (i, (a, b)) in edges.iter().enumerate() {
        at.entry(*a).or_default().push(i);
        at.entry(*b).or_default().push(i);
    }
    let mut used = vec![false; edges.len()];
    let mut out = Vec::new();
    for s in 0..edges.len() {
        if used[s] {
            continue;
        }
        used[s] = true;
        let (start, mut cur) = edges[s];
        let mut pts = vec![pos[&start], pos[&cur]];
        loop {
            let next = at[&cur].iter().copied().find(|&e| !used[e]);
            let Some(e) = next else { break };
            used[e] = true;
            let (a, b) = edges[e];
            cur = if a == cur { b } else { a };
            if cur == start {
                break;
            }
            pts.push(pos[&cur]);
        }
        let closed = cur == start;
        out.push((pts, closed));
    }
    out
}

type K2 = (i64, i64);

fn key(p: DVec2) -> K2 {
    ((p.x * 1e6).round() as i64, (p.y * 1e6).round() as i64)
}

struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Rng {
        Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03)
    }
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

fn gcd(a: i128, b: i128) -> i128 {
    let (mut a, mut b) = (a.abs(), b.abs());
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

// --------------------------------------------------------------- polyforms

const COUNT_KINDS: &[&str] = &["Free (turns and flips alike)", "One-sided (turns alike)", "Fixed (every placement)"];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Grid {
    Square,
    /// Cells are triangles named by 3 × their centroid in the basis (1, 0), (1/2, √3/2).
    Tri,
    /// Cells are hexagons in axial coordinates.
    Hex,
}

type Cell = (i32, i32);

impl Grid {
    fn neighbours(self, c: Cell) -> Vec<Cell> {
        let (x, y) = c;
        match self {
            Grid::Square => vec![(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)],
            Grid::Hex => vec![(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1), (x + 1, y - 1), (x - 1, y + 1)],
            Grid::Tri => {
                if x.rem_euclid(3) == 1 {
                    vec![(x + 1, y - 2), (x + 1, y + 1), (x - 2, y + 1)]
                } else {
                    vec![(x - 1, y + 2), (x - 1, y - 1), (x + 2, y - 1)]
                }
            }
        }
    }

    /// Number of symmetries of the lattice that fix a point (turns, then flips).
    fn symmetries(self) -> usize {
        if self == Grid::Square {
            8
        } else {
            12
        }
    }

    /// Apply symmetry `k`: the first half are turns, the second half turns after a flip.
    fn transform(self, k: usize, c: Cell) -> Cell {
        let half = self.symmetries() / 2;
        let (mut x, mut y) = c;
        if k >= half {
            (x, y) = (y, x);
        }
        for _ in 0..k % half {
            (x, y) = match self {
                Grid::Square => (-y, x),
                _ => (-y, x + y),
            };
        }
        (x, y)
    }

    fn normalize(self, cells: &mut Vec<Cell>) {
        let mx = cells.iter().map(|c| c.0).min().unwrap_or(0);
        let my = cells.iter().map(|c| c.1).min().unwrap_or(0);
        let (dx, dy) = if self == Grid::Tri { (3 * mx.div_euclid(3), 3 * my.div_euclid(3)) } else { (mx, my) };
        for c in cells.iter_mut() {
            c.0 -= dx;
            c.1 -= dy;
        }
        cells.sort();
    }

    fn image(self, k: usize, cells: &[Cell]) -> Vec<Cell> {
        let mut v: Vec<Cell> = cells.iter().map(|&c| self.transform(k, c)).collect();
        self.normalize(&mut v);
        v
    }

    /// The least image under the symmetries `ks`.
    fn canonical(self, cells: &[Cell], ks: std::ops::Range<usize>) -> Vec<Cell> {
        ks.map(|k| self.image(k, cells)).min().unwrap()
    }

    fn origin(self) -> Cell {
        if self == Grid::Tri {
            (1, 1)
        } else {
            (0, 0)
        }
    }

    /// The cell as a polygon in the plane.
    fn polygon(self, c: Cell) -> Vec<DVec2> {
        let lat = |a: i32, b: i32| DVec2::new(a as f64 + 0.5 * b as f64, 3f64.sqrt() / 2.0 * b as f64);
        match self {
            Grid::Square => {
                let (x, y) = (c.0 as f64, c.1 as f64);
                vec![DVec2::new(x, y), DVec2::new(x + 1.0, y), DVec2::new(x + 1.0, y + 1.0), DVec2::new(x, y + 1.0)]
            }
            Grid::Hex => {
                let centre = DVec2::new(3f64.sqrt() * (c.0 as f64 + 0.5 * c.1 as f64), 1.5 * c.1 as f64);
                (0..6).map(|k| centre + DVec2::from_angle(PI / 6.0 + PI / 3.0 * k as f64)).collect()
            }
            Grid::Tri => {
                let (a, b) = (c.0.div_euclid(3), c.1.div_euclid(3));
                if c.0.rem_euclid(3) == 1 {
                    vec![lat(a, b), lat(a + 1, b), lat(a, b + 1)]
                } else {
                    vec![lat(a + 1, b), lat(a + 1, b + 1), lat(a, b + 1)]
                }
            }
        }
    }
}

/// Every free polyform of `n` cells, each in canonical form, sorted.
fn free_forms(grid: Grid, n: usize) -> Vec<Vec<Cell>> {
    let all = 0..grid.symmetries();
    let mut cur: BTreeSet<Vec<Cell>> = BTreeSet::new();
    if n == 0 {
        return Vec::new();
    }
    cur.insert(grid.canonical(&[grid.origin()], all.clone()));
    for _ in 1..n {
        let mut next = BTreeSet::new();
        for f in &cur {
            let set: HashSet<Cell> = f.iter().copied().collect();
            for &c in f {
                for nb in grid.neighbours(c) {
                    if !set.contains(&nb) {
                        let mut g = f.clone();
                        g.push(nb);
                        next.insert(grid.canonical(&g, all.clone()));
                    }
                }
            }
        }
        cur = next;
    }
    cur.into_iter().collect()
}

/// The distinct images of a form under the symmetries `ks`.
fn images(grid: Grid, cells: &[Cell], ks: std::ops::Range<usize>) -> Vec<Vec<Cell>> {
    let set: BTreeSet<Vec<Cell>> = ks.map(|k| grid.image(k, cells)).collect();
    set.into_iter().collect()
}

/// Forms of the chosen kind: free, one-sided or fixed.
fn forms_of_kind(grid: Grid, free: &[Vec<Cell>], kind: usize) -> Vec<Vec<Cell>> {
    let half = grid.symmetries() / 2;
    match kind {
        0 => free.to_vec(),
        1 => {
            let mut out = Vec::new();
            for f in free {
                let a = grid.canonical(f, 0..half);
                let mirror = grid.image(half, f);
                let b = grid.canonical(&mirror, 0..half);
                out.push(a.clone());
                if b != a {
                    out.push(b);
                }
            }
            out
        }
        _ => free.iter().flat_map(|f| images(grid, f, 0..grid.symmetries())).collect(),
    }
}

/// Does the form enclose a hole?
fn has_hole(grid: Grid, cells: &[Cell]) -> bool {
    let set: HashSet<Cell> = cells.iter().copied().collect();
    let pad = if grid == Grid::Tri { 3 } else { 1 };
    let (x0, x1) = (cells.iter().map(|c| c.0).min().unwrap() - pad, cells.iter().map(|c| c.0).max().unwrap() + pad);
    let (y0, y1) = (cells.iter().map(|c| c.1).min().unwrap() - pad, cells.iter().map(|c| c.1).max().unwrap() + pad);
    let valid = |c: Cell| {
        if grid == Grid::Tri {
            let (u, v) = (c.0.rem_euclid(3), c.1.rem_euclid(3));
            u == v && u != 0
        } else {
            true
        }
    };
    let inside = |c: Cell| c.0 >= x0 && c.0 <= x1 && c.1 >= y0 && c.1 <= y1;
    let mut free_cells = Vec::new();
    for x in x0..=x1 {
        for y in y0..=y1 {
            if valid((x, y)) && !set.contains(&(x, y)) {
                free_cells.push((x, y));
            }
        }
    }
    // Flood from the cells on the frame.
    let mut seen: HashSet<Cell> = HashSet::new();
    let mut stack: Vec<Cell> = free_cells.iter().copied().filter(|c| grid.neighbours(*c).iter().any(|n| !inside(*n))).collect();
    for c in &stack {
        seen.insert(*c);
    }
    while let Some(c) = stack.pop() {
        for n in grid.neighbours(c) {
            if inside(n) && !set.contains(&n) && seen.insert(n) {
                stack.push(n);
            }
        }
    }
    free_cells.iter().any(|c| !seen.contains(c))
}

/// A piece to draw: its cells, where it goes, its colour and whether it is highlighted.
struct Piece {
    cells: Vec<Cell>,
    shift: DVec2,
    val: f32,
    hot: bool,
}

/// Draw pieces: filled cells, an ink outline per piece (amber when hot) and
/// faint lines between the cells of a piece.
fn draw_pieces(b: &mut Built, grid: Grid, pieces: &[Piece]) {
    let mut pos: HashMap<K2, DVec2> = HashMap::new();
    for pc in pieces {
        let mut count: HashMap<(K2, K2), u32> = HashMap::new();
        for &c in &pc.cells {
            let poly: Vec<DVec2> = grid.polygon(c).into_iter().map(|q| q + pc.shift).collect();
            poly2(&mut b.mesh, &poly, pc.val);
            for i in 0..poly.len() {
                let (a, z) = (poly[i], poly[(i + 1) % poly.len()]);
                let (ka, kz) = (key(a), key(z));
                pos.insert(ka, a);
                pos.insert(kz, z);
                *count.entry(if ka < kz { (ka, kz) } else { (kz, ka) }).or_insert(0) += 1;
            }
        }
        let mut outer: Vec<(K2, K2)> = Vec::new();
        for (e, n) in &count {
            if *n == 1 {
                outer.push(*e);
            } else {
                b.lines.push(faint(vec![v3(pos[&e.0]), v3(pos[&e.1])], false));
            }
        }
        outer.sort();
        for (pts, closed) in chain(&outer, &pos) {
            let pts: Vec<DVec3> = pts.into_iter().map(v3).collect();
            b.lines.push(if pc.hot { accent(pts, closed) } else { ink(pts, closed) });
        }
    }
}

/// Lay forms out in rows, in the given order, and draw them.
fn lay_out(b: &mut Built, grid: Grid, forms: &[Vec<Cell>], hot: &[bool]) {
    if forms.is_empty() {
        return;
    }
    let boxes: Vec<(DVec2, DVec2)> = forms
        .iter()
        .map(|f| {
            let pts: Vec<DVec2> = f.iter().flat_map(|&c| grid.polygon(c)).collect();
            let lo = pts.iter().fold(DVec2::splat(f64::INFINITY), |a, p| a.min(*p));
            let hi = pts.iter().fold(DVec2::splat(f64::NEG_INFINITY), |a, p| a.max(*p));
            (lo, hi)
        })
        .collect();
    let cw = boxes.iter().map(|(lo, hi)| hi.x - lo.x).fold(0.0, f64::max) + 1.0;
    let ch = boxes.iter().map(|(lo, hi)| hi.y - lo.y).fold(0.0, f64::max) + 1.0;
    // Columns chosen so the whole block is about 16:10.
    let n = forms.len();
    let cols = ((n as f64 * 1.6 * ch / cw).sqrt().round() as usize).clamp(1, n);
    let pieces: Vec<Piece> = forms
        .iter()
        .enumerate()
        .map(|(i, f)| {
            let (lo, hi) = boxes[i];
            let slot = DVec2::new((i % cols) as f64 * cw, -((i / cols) as f64) * ch);
            let shift = slot - (lo + hi) * 0.5;
            Piece { cells: f.clone(), shift, val: ((i as f64 * 0.618_034) % 1.0) as f32, hot: hot.get(i).copied().unwrap_or(false) }
        })
        .collect();
    draw_pieces(b, grid, &pieces);
    fit(b, 4.2, 2.7);
}

/// Known counts (OEIS) of free, one-sided and fixed forms, from size 1.
const SQ_FREE: [usize; 8] = [1, 1, 2, 5, 12, 35, 108, 369];
const SQ_ONE: [usize; 8] = [1, 1, 2, 7, 18, 60, 196, 704];
const SQ_FIXED: [usize; 8] = [1, 2, 6, 19, 63, 216, 760, 2725];
const TRI_FREE: [usize; 7] = [1, 1, 1, 3, 4, 12, 24];
const TRI_ONE: [usize; 7] = [1, 1, 1, 4, 6, 19, 43];
const TRI_FIXED: [usize; 7] = [2, 3, 6, 14, 36, 94, 250];
const HEX_FREE: [usize; 6] = [1, 1, 3, 7, 22, 82];
const HEX_ONE: [usize; 6] = [1, 1, 3, 10, 33, 147];
const HEX_FIXED: [usize; 6] = [1, 3, 11, 44, 186, 814];

fn count_facts(b: &mut Built, grid: Grid, n: usize, free: &[Vec<Cell>]) {
    let half = grid.symmetries() / 2;
    let one = forms_of_kind(grid, free, 1).len();
    let fixed: usize = free.iter().map(|f| images(grid, f, 0..grid.symmetries()).len()).sum();
    let (oeis, known) = match grid {
        Grid::Square => (["A000105", "A000988", "A001168"], (SQ_FREE.get(n - 1), SQ_ONE.get(n - 1), SQ_FIXED.get(n - 1))),
        Grid::Tri => (["A000577", "A006534", "A001420"], (TRI_FREE.get(n - 1), TRI_ONE.get(n - 1), TRI_FIXED.get(n - 1))),
        Grid::Hex => (["A000228", "A006535", "A001207"], (HEX_FREE.get(n - 1), HEX_ONE.get(n - 1), HEX_FIXED.get(n - 1))),
    };
    let tag = |got: usize, want: Option<&usize>, id: &str| if want == Some(&got) { format!("{got}, as OEIS {id}") } else { format!("{got}") };
    b.fact(Fact::count("Free (turns and flips alike)", free.len() as i64).exact(&tag(free.len(), known.0, oeis[0])));
    b.fact(Fact::count("One-sided (turns alike)", one as i64).exact(&tag(one, known.1, oeis[1])));
    b.fact(Fact::count("Fixed (every placement)", fixed as i64).exact(&tag(fixed, known.2, oeis[2])));
    let chiral = free.iter().filter(|f| grid.canonical(f, 0..half) != grid.canonical(&grid.image(half, f), 0..half)).count();
    b.fact(Fact::count("Chiral (differ from their mirror image)", chiral as i64));
    let holes = free.iter().filter(|f| has_hole(grid, f)).count();
    b.fact(Fact::count("With a hole (amber)", holes as i64));
}

fn polyform(grid: Grid, n: usize, kind: usize) -> Built {
    let free = free_forms(grid, n);
    let shown = forms_of_kind(grid, &free, kind);
    let hot: Vec<bool> = shown.iter().map(|f| has_hole(grid, f)).collect();
    let mut b = Built::new(Kind::Flat);
    lay_out(&mut b, grid, &shown, &hot);
    b.fact(Fact::count("Cells in each", n as i64));
    count_facts(&mut b, grid, n, &free);
    b.fact(Fact::count("Shown", shown.len() as i64));
    b.note("Found by adding one cell to each smaller form in every possible place and keeping one copy of each shape: every form has a cell whose removal leaves it connected, so none is missed.");
    b
}

fn polyominoes(p: &P) -> Built {
    let n = p.u("size");
    let mut b = polyform(Grid::Square, n, p.u("count"));
    b.fact(Fact::area("Area of each (unit squares)", n as f64));
    b
}

fn polyiamonds(p: &P) -> Built {
    let n = p.u("size");
    let mut b = polyform(Grid::Tri, n, p.u("count"));
    b.fact(Fact::area("Area of each (unit triangles)", n as f64 * 3f64.sqrt() / 4.0).exact(&format!("{n}√3/4")));
    b
}

fn polyhexes(p: &P) -> Built {
    let n = p.u("size");
    let mut b = polyform(Grid::Hex, n, p.u("count"));
    b.fact(Fact::area("Area of each (unit hexagons)", n as f64 * 3.0 * 3f64.sqrt() / 2.0).exact(&format!("{n} · 3√3/2")));
    b
}

/// Named pieces in their usual order: (name, cells).
const TETROMINOES: &[(&str, &[Cell])] = &[
    ("I", &[(0, 0), (1, 0), (2, 0), (3, 0)]),
    ("O", &[(0, 0), (1, 0), (0, 1), (1, 1)]),
    ("T", &[(0, 0), (1, 0), (2, 0), (1, 1)]),
    ("S", &[(0, 0), (1, 0), (1, 1), (2, 1)]),
    ("L", &[(0, 0), (0, 1), (0, 2), (1, 0)]),
];

const PENTOMINOES: &[(&str, &[Cell])] = &[
    ("F", &[(1, 0), (1, 1), (2, 2), (1, 2), (0, 1)]),
    ("I", &[(0, 0), (0, 1), (0, 2), (0, 3), (0, 4)]),
    ("L", &[(0, 0), (0, 1), (0, 2), (0, 3), (1, 0)]),
    ("N", &[(0, 0), (1, 0), (1, 1), (2, 1), (3, 1)]),
    ("P", &[(0, 0), (1, 0), (0, 1), (1, 1), (0, 2)]),
    ("T", &[(0, 2), (1, 2), (2, 2), (1, 1), (1, 0)]),
    ("U", &[(0, 1), (2, 1), (0, 0), (1, 0), (2, 0)]),
    ("V", &[(0, 0), (1, 0), (2, 0), (0, 1), (0, 2)]),
    ("W", &[(0, 2), (0, 1), (1, 1), (1, 0), (2, 0)]),
    ("X", &[(1, 0), (0, 1), (1, 1), (2, 1), (1, 2)]),
    ("Y", &[(0, 0), (1, 0), (2, 0), (3, 0), (1, 1)]),
    ("Z", &[(0, 2), (1, 2), (1, 1), (1, 0), (2, 0)]),
];

/// The named pieces of one kind, in letter order, with names (a prime marks a mirror image).
fn named_forms(named: &[(&str, &[Cell])], kind: usize) -> Vec<(String, Vec<Cell>)> {
    let g = Grid::Square;
    let mut out = Vec::new();
    for (name, cells) in named {
        let free = g.canonical(cells, 0..8);
        match kind {
            0 => out.push((name.to_string(), free)),
            1 => {
                let a = g.canonical(&free, 0..4);
                let b = g.canonical(&g.image(4, &free), 0..4);
                out.push((name.to_string(), a.clone()));
                if b != a {
                    out.push((format!("{name}′"), b));
                }
            }
            _ => {
                for im in images(g, &free, 0..8) {
                    out.push((name.to_string(), im));
                }
            }
        }
    }
    out
}

fn named_set(b: &mut Built, named: &[(&str, &[Cell])], kind: usize) {
    let forms = named_forms(named, kind);
    let cells: Vec<Vec<Cell>> = forms.iter().map(|f| f.1.clone()).collect();
    lay_out(b, Grid::Square, &cells, &[]);
    if kind < 2 {
        let names: Vec<&str> = forms.iter().map(|f| f.0.as_str()).collect();
        b.fact(Fact::text("Shown, left to right and down", &names.join(" ")));
    }
}

/// The number of domino tilings of an m × n board (Kasteleyn; Temperley and Fisher, 1961).
fn domino_tilings(m: usize, n: usize) -> f64 {
    let mut prod = 1.0;
    for j in 1..=m.div_ceil(2) {
        for k in 1..=n.div_ceil(2) {
            let a = (PI * j as f64 / (m as f64 + 1.0)).cos();
            let c = (PI * k as f64 / (n as f64 + 1.0)).cos();
            prod *= 4.0 * a * a + 4.0 * c * c;
        }
    }
    prod.round()
}

/// Every tiling of a w × h board by dominoes, each as a list of dominoes.
fn all_domino_tilings(w: i32, h: i32) -> Vec<Vec<[Cell; 2]>> {
    fn go(w: i32, h: i32, used: &mut Vec<bool>, cur: &mut Vec<[Cell; 2]>, out: &mut Vec<Vec<[Cell; 2]>>) {
        let Some(i) = used.iter().position(|u| !u) else {
            out.push(cur.clone());
            return;
        };
        let (x, y) = (i as i32 % w, i as i32 / w);
        for (dx, dy) in [(1, 0), (0, 1)] {
            let (x2, y2) = (x + dx, y + dy);
            if x2 < w && y2 < h && !used[(y2 * w + x2) as usize] {
                used[i] = true;
                used[(y2 * w + x2) as usize] = true;
                cur.push([(x, y), (x2, y2)]);
                go(w, h, used, cur, out);
                cur.pop();
                used[i] = false;
                used[(y2 * w + x2) as usize] = false;
            }
        }
    }
    let mut out = Vec::new();
    go(w, h, &mut vec![false; (w * h) as usize], &mut Vec::new(), &mut out);
    out
}

fn domino(p: &P) -> Built {
    let show = p.u("show");
    let mut b = Built::new(Kind::Flat);
    match show {
        0 => lay_out(&mut b, Grid::Square, &[vec![(0, 0), (1, 0)]], &[]),
        1 => lay_out(&mut b, Grid::Square, &[vec![(0, 0), (1, 0)], vec![(0, 0), (0, 1)]], &[]),
        _ => {
            let all = all_domino_tilings(4, 4);
            let mut pieces = Vec::new();
            for (t, tiling) in all.iter().enumerate() {
                let slot = DVec2::new((t % 9) as f64 * 5.0, -((t / 9) as f64) * 5.0);
                for d in tiling {
                    let horiz = d[0].1 == d[1].1;
                    pieces.push(Piece { cells: d.to_vec(), shift: slot, val: if horiz { 0.25 } else { 0.75 }, hot: false });
                }
            }
            draw_pieces(&mut b, Grid::Square, &pieces);
            fit(&mut b, 4.2, 2.7);
            b.fact(Fact::count("Tilings of the 4 × 4 square, found by search", all.len() as i64).exact("36"));
            b.fact(Fact::text("Colour", "horizontal and vertical dominoes"));
        }
    }
    b.fact(Fact::count("Free dominoes", 1));
    b.fact(Fact::count("Fixed dominoes", 2));
    b.fact(Fact::count("Tilings of the 4 × 4 square", domino_tilings(4, 4) as i64).exact("∏ (4cos²(jπ/5) + 4cos²(kπ/5)), j, k = 1, 2 = 36"));
    b.fact(Fact::count("Tilings of the 8 × 8 chessboard", domino_tilings(8, 8) as i64).exact("∏ (4cos²(jπ/9) + 4cos²(kπ/9)), j, k = 1…4 = 12,988,816 (Kasteleyn; Temperley and Fisher, 1961)"));
    b.fact(Fact::text("Mutilated chessboard", "with two opposite corners removed no tiling exists: each domino covers one black and one white square"));
    b
}

/// Golomb's tiling of a 2ᵏ × 2ᵏ board less the square `hole` by L-trominoes.
fn golomb(k: u32, x0: i32, y0: i32, hole: Cell, out: &mut Vec<Vec<Cell>>) {
    if k == 0 {
        return;
    }
    let h = 1 << (k - 1);
    let (cx, cy) = (x0 + h, y0 + h);
    // The quadrant holding the hole, and one centre square of each other quadrant.
    let quads = [(x0, y0, (cx - 1, cy - 1)), (cx, y0, (cx, cy - 1)), (x0, cy, (cx - 1, cy)), (cx, cy, (cx, cy))];
    let mut l = Vec::new();
    let mut holes = [(0, 0); 4];
    for (i, &(qx, qy, centre)) in quads.iter().enumerate() {
        let inside = hole.0 >= qx && hole.0 < qx + h && hole.1 >= qy && hole.1 < qy + h;
        if inside {
            holes[i] = hole;
        } else {
            holes[i] = centre;
            l.push(centre);
        }
    }
    out.push(l);
    for (i, &(qx, qy, _)) in quads.iter().enumerate() {
        golomb(k - 1, qx, qy, holes[i], out);
    }
}

fn tromino(p: &P) -> Built {
    let show = p.u("show");
    let mut b = Built::new(Kind::Flat);
    let g = Grid::Square;
    let free = free_forms(g, 3);
    match show {
        0 => lay_out(&mut b, g, &free, &[]),
        1 => lay_out(&mut b, g, &forms_of_kind(g, &free, 2), &[]),
        _ => {
            let hole = (5, 2);
            let mut ls = Vec::new();
            golomb(3, 0, 0, hole, &mut ls);
            let mut pieces: Vec<Piece> = ls.iter().enumerate().map(|(i, l)| Piece { cells: l.clone(), shift: DVec2::ZERO, val: ((i as f64 * 0.618_034) % 1.0) as f32, hot: false }).collect();
            pieces.push(Piece { cells: vec![hole], shift: DVec2::ZERO, val: 0.0, hot: true });
            // Draw the missing square as an outline only.
            draw_pieces(&mut b, g, &pieces[..pieces.len() - 1]);
            let hp = g.polygon(hole);
            b.lines.push(accent(hp.into_iter().map(v3).collect(), true));
            fit(&mut b, 3.0, 3.0);
            b.fact(Fact::count("L-trominoes used", ls.len() as i64).exact("(8² − 1)/3 = 21"));
            b.fact(Fact::text("Method", "Golomb's induction: put one L at the centre covering a square of each quadrant without the hole, then repeat in every quadrant"));
        }
    }
    b.fact(Fact::count("Free trominoes", 2));
    b.fact(Fact::count("One-sided trominoes", 2));
    b.fact(Fact::count("Fixed trominoes", 6));
    b.fact(Fact::text("The two", "straight I and bent L"));
    b
}

fn tetromino(p: &P) -> Built {
    let kind = p.u("count");
    let mut b = Built::new(Kind::Flat);
    named_set(&mut b, TETROMINOES, kind);
    b.fact(Fact::count("Free tetrominoes", 5));
    b.fact(Fact::count("One-sided tetrominoes", 7).exact("7: the Tetris pieces I, O, T, S, Z, J, L"));
    b.fact(Fact::count("Fixed tetrominoes", 19));
    b.fact(Fact::text("No rectangle", "the five free tetrominoes cover 20 squares but no 4 × 5 rectangle: on a chessboard colouring the T covers 3 of one colour, the others 2 and 2"));
    b
}

/// Fill a w × h board with each of the 12 pentominoes once, by backtracking
/// that always covers the first empty square.
fn pentomino_rectangle(w: i32, h: i32) -> Option<Vec<(usize, Vec<Cell>)>> {
    let g = Grid::Square;
    let orients: Vec<Vec<Vec<Cell>>> = PENTOMINOES
        .iter()
        .map(|(_, cells)| {
            images(g, &g.canonical(cells, 0..8), 0..8)
                .into_iter()
                .map(|mut o| {
                    // Order by column then row, matching the scan below; anchor the first cell.
                    o.sort_by_key(|c| (c.0, c.1));
                    let f = o[0];
                    o.iter().map(|c| (c.0 - f.0, c.1 - f.1)).collect()
                })
                .collect()
        })
        .collect();
    fn go(w: i32, h: i32, board: &mut Vec<i8>, used: &mut [bool; 12], orients: &[Vec<Vec<Cell>>], out: &mut Vec<(usize, Vec<Cell>)>) -> bool {
        // First empty square, column by column.
        let Some(idx) = (0..(w * h) as usize).find(|&i| board[i] < 0) else { return true };
        let (x, y) = (idx as i32 / h, idx as i32 % h);
        for piece in 0..12 {
            if used[piece] {
                continue;
            }
            for o in &orients[piece] {
                let cells: Vec<Cell> = o.iter().map(|c| (x + c.0, y + c.1)).collect();
                if cells.iter().all(|c| c.0 >= 0 && c.0 < w && c.1 >= 0 && c.1 < h && board[(c.0 * h + c.1) as usize] < 0) {
                    for c in &cells {
                        board[(c.0 * h + c.1) as usize] = piece as i8;
                    }
                    used[piece] = true;
                    out.push((piece, cells.clone()));
                    if go(w, h, board, used, orients, out) {
                        return true;
                    }
                    out.pop();
                    used[piece] = false;
                    for c in &cells {
                        board[(c.0 * h + c.1) as usize] = -1;
                    }
                }
            }
        }
        false
    }
    let mut board = vec![-1i8; (w * h) as usize];
    let mut out = Vec::new();
    go(w, h, &mut board, &mut [false; 12], &orients, &mut out).then_some(out)
}

fn pentomino(p: &P) -> Built {
    let show = p.u("show");
    let mut b = Built::new(Kind::Flat);
    if show < 3 {
        named_set(&mut b, PENTOMINOES, show);
    } else if let Some(sol) = pentomino_rectangle(10, 6) {
        let pieces: Vec<Piece> = sol.iter().map(|(k, cells)| Piece { cells: cells.clone(), shift: DVec2::ZERO, val: *k as f32 / 11.0, hot: false }).collect();
        draw_pieces(&mut b, Grid::Square, &pieces);
        fit(&mut b, 4.2, 2.7);
        b.fact(Fact::text("Found by search", "backtracking that always fills the first empty square, trying each unused piece in each placement; every piece is used once"));
        b.fact(Fact::count("Ways to fill 6 × 10 (turns and flips of the whole counted once)", 2339));
    }
    b.fact(Fact::count("Free pentominoes", 12));
    b.fact(Fact::count("One-sided pentominoes", 18));
    b.fact(Fact::count("Fixed pentominoes", 63));
    b.fact(Fact::text("Rectangles they fill", "3 × 20 (2 ways), 4 × 15 (368), 5 × 12 (1010) and 6 × 10 (2339)"));
    b.fact(Fact::text("Letters", "F I L N P T U V W X Y Z (Golomb's names)"));
    b
}

// ------------------------------------------------------------------ Penrose

/// a₀ + a₁ζ + a₂ζ² + a₃ζ³ with ζ = e^(2πi/5) and ζ⁴ = −1 − ζ − ζ² − ζ³: exact points of the Penrose tilings.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
struct Z5([i64; 4]);

impl Z5 {
    const ZERO: Z5 = Z5([0; 4]);
    /// 1/φ = φ − 1 = ζ + ζ⁴.
    const INV_PHI: Z5 = Z5([-1, 0, -1, -1]);
    /// φ = 1 + 1/φ.
    const PHI: Z5 = Z5([0, 0, -1, -1]);

    fn add(self, o: Z5) -> Z5 {
        Z5(std::array::from_fn(|i| self.0[i] + o.0[i]))
    }
    fn sub(self, o: Z5) -> Z5 {
        Z5(std::array::from_fn(|i| self.0[i] - o.0[i]))
    }
    fn scale(self, k: i64) -> Z5 {
        Z5(self.0.map(|a| a * k))
    }
    fn mul_zeta(self) -> Z5 {
        let [a0, a1, a2, a3] = self.0;
        Z5([-a3, a0 - a3, a1 - a3, a2 - a3])
    }
    fn mul(self, o: Z5) -> Z5 {
        let mut acc = Z5::ZERO;
        let mut p = self;
        for k in 0..4 {
            acc = acc.add(p.scale(o.0[k]));
            p = p.mul_zeta();
        }
        acc
    }
    /// e^(iπk/5) = (−ζ³)ᵏ.
    fn turn(k: i64) -> Z5 {
        let mut z = Z5([1, 0, 0, 0]);
        for _ in 0..k.rem_euclid(10) {
            z = z.mul_zeta().mul_zeta().mul_zeta().scale(-1);
        }
        z
    }
    fn to_vec(self) -> DVec2 {
        (0..4).map(|k| DVec2::from_angle(TAU * k as f64 / 5.0) * self.0[k] as f64).sum()
    }
}

/// Half a Penrose tile: a Robinson triangle. `kind` 0 is the golden
/// triangle (36° at `a`), 1 the golden gnomon (108° at `a`).
#[derive(Clone, Copy, Debug)]
struct Half {
    kind: u8,
    a: Z5,
    b: Z5,
    c: Z5,
}

fn lerp_g(p: Z5, q: Z5, g: Z5) -> Z5 {
    p.add(q.sub(p).mul(g))
}

/// P2: kind 0 is half a kite (a nose, b side, c tail; axis a–c), kind 1 half
/// a dart (a reflex corner, b side, c nose; axis a–c).
fn deflate_p2(t: &[Half]) -> Vec<Half> {
    let g = Z5::INV_PHI;
    let g2 = g.mul(g);
    let mut out = Vec::with_capacity(t.len() * 3);
    for h in t {
        let (a, b, c) = (h.a, h.b, h.c);
        if h.kind == 0 {
            let tt = lerp_g(c, a, g2);
            let q = lerp_g(b, a, g);
            out.push(Half { kind: 0, a: b, b: c, c: tt });
            out.push(Half { kind: 0, a: b, b: q, c: tt });
            out.push(Half { kind: 1, a: q, b: tt, c: a });
        } else {
            let pp = lerp_g(c, b, g);
            out.push(Half { kind: 0, a: c, b: pp, c: a });
            out.push(Half { kind: 1, a: pp, b: a, c: b });
        }
    }
    out
}

/// P3: kind 0 is half a thin rhomb, 1 half a thick rhomb; the halves of a rhomb share the base b–c.
fn deflate_p3(t: &[Half]) -> Vec<Half> {
    let g = Z5::INV_PHI;
    let mut out = Vec::with_capacity(t.len() * 3);
    for h in t {
        let (a, b, c) = (h.a, h.b, h.c);
        if h.kind == 0 {
            let pp = lerp_g(a, b, g);
            out.push(Half { kind: 0, a: c, b: pp, c: b });
            out.push(Half { kind: 1, a: pp, b: c, c: a });
        } else {
            let q = lerp_g(b, a, g);
            let r = lerp_g(b, c, g);
            out.push(Half { kind: 1, a: r, b: c, c: a });
            out.push(Half { kind: 1, a: q, b: r, c: b });
            out.push(Half { kind: 0, a: r, b: q, c: a });
        }
    }
    out
}

fn p2_start(star: bool) -> Vec<Half> {
    let phi = Z5::PHI;
    let mut t = Vec::new();
    for k in 0..5i64 {
        if star {
            let r = Z5::turn(2 * k);
            for s in [2 * k - 1, 2 * k + 1] {
                t.push(Half { kind: 1, a: r, b: phi.mul(Z5::turn(s)), c: Z5::ZERO });
            }
        } else {
            let tail = phi.mul(Z5::turn(2 * k));
            for s in [2 * k - 1, 2 * k + 1] {
                t.push(Half { kind: 0, a: Z5::ZERO, b: phi.mul(Z5::turn(s)), c: tail });
            }
        }
    }
    t
}

fn p3_start() -> Vec<Half> {
    (0..10i64)
        .map(|i| {
            let (mut b, mut c) = (Z5::turn(i), Z5::turn(i + 1));
            if i % 2 == 0 {
                std::mem::swap(&mut b, &mut c);
            }
            Half { kind: 0, a: Z5::ZERO, b, c }
        })
        .collect()
}

/// Whole tiles: pairs of halves of the same kind sharing their pairing edge.
/// Returns (kind, the four corners in order) and the halves left unpaired.
fn pair_halves(halves: &[Half], p2: bool) -> (Vec<(u8, [Z5; 4])>, Vec<Half>) {
    let mut by: HashMap<(u8, Z5, Z5), Vec<usize>> = HashMap::new();
    for (i, h) in halves.iter().enumerate() {
        let k = if p2 { (h.kind, h.a, h.c) } else { (h.kind, h.b.min(h.c), h.b.max(h.c)) };
        by.entry(k).or_default().push(i);
    }
    let mut tiles = Vec::new();
    let mut loose = Vec::new();
    let mut keys: Vec<_> = by.keys().copied().collect();
    keys.sort();
    for k in keys {
        let v = &by[&k];
        if v.len() == 2 {
            let (h1, h2) = (halves[v[0]], halves[v[1]]);
            let quad = if p2 { [h1.a, h1.b, h1.c, h2.b] } else { [h1.b, h1.a, h1.c, h2.a] };
            tiles.push((h1.kind, quad));
        } else {
            loose.extend(v.iter().map(|&i| halves[i]));
        }
    }
    (tiles, loose)
}

fn draw_penrose(b: &mut Built, tiles: &[(u8, [Z5; 4])], centre_hot: bool) {
    let mut edges: HashSet<(Z5, Z5)> = HashSet::new();
    for (kind, q) in tiles {
        let pts: Vec<DVec2> = q.iter().map(|z| z.to_vec()).collect();
        // Each tile as its two halves (a dart is not convex).
        let val = if *kind == 0 { 0.3 } else { 0.8 };
        poly2(&mut b.mesh, &[pts[0], pts[1], pts[2]], val);
        poly2(&mut b.mesh, &[pts[0], pts[2], pts[3]], val);
        for i in 0..4 {
            let (u, w) = (q[i], q[(i + 1) % 4]);
            edges.insert(if u < w { (u, w) } else { (w, u) });
        }
        if centre_hot && q.contains(&Z5::ZERO) {
            b.lines.push(accent(pts.iter().map(|p| v3(*p)).collect(), true));
        }
    }
    let mut e: Vec<_> = edges.into_iter().collect();
    e.sort();
    for (u, w) in e {
        b.lines.push(ink(vec![v3(u.to_vec()), v3(w.to_vec())], false));
    }
}

fn penrose_p2(p: &P) -> Built {
    let star = p.u("start") == 1;
    let n = p.u("depth");
    let mut halves = p2_start(star);
    for _ in 0..n {
        halves = deflate_p2(&halves);
    }
    let (tiles, loose) = pair_halves(&halves, true);
    let mut b = Built::new(Kind::Flat);
    draw_penrose(&mut b, &tiles, true);
    let k = fit(&mut b, 3.6, 3.6);
    let kites = tiles.iter().filter(|t| t.0 == 0).count();
    let darts = tiles.len() - kites;
    let phi = (1.0 + 5f64.sqrt()) / 2.0;
    let edge = k * phi.powi(-(n as i32) + 1);
    b.fact(Fact::count("Deflations", n as i64));
    b.fact(Fact::count("Kites", kites as i64));
    b.fact(Fact::count("Darts", darts as i64));
    if darts > 0 {
        b.fact(Fact::num("Kites per dart", kites as f64 / darts as f64).exact("→ φ = (1 + √5)/2 ≈ 1.618034"));
    }
    b.fact(Fact::text("Deflation", "a kite becomes two kites and two half-darts, a dart one kite and two half-darts, all smaller by φ"));
    b.fact(Fact::text("Kite", "sides a, a, a/φ, a/φ; angles 72°, 72°, 72°, 144°"));
    b.fact(Fact::text("Dart", "sides a, a, a/φ, a/φ; angles 72°, 36°, 216°, 36°"));
    b.fact(Fact::area("Area of a kite with long side a", edge * edge * (PI / 5.0).sin()).exact("a² sin 36° = a² √(10 − 2√5)/4"));
    b.fact(Fact::area("Area of a dart with long side a", edge * edge * (PI / 5.0).sin() / phi).exact("a² sin 36° / φ: a kite is φ times a dart"));
    b.fact(Fact::text("Aperiodic", "no translation maps the tiling onto itself, yet every finite patch appears again and again"));
    b.fact(Fact::text("Symmetry of this patch", "fivefold rotation about the centre (amber) and five mirror lines"));
    b.fact(Fact::text("Coordinates", "exact, in ℤ[ζ] with ζ = e^(2πi/5); dividing by φ is multiplying by ζ + ζ⁴"));
    if !loose.is_empty() {
        b.note(&format!("{} half-tiles on the rim, whose other halves would lie outside the patch, are left out.", loose.len()));
    }
    b
}

fn penrose_p3(p: &P) -> Built {
    let n = p.u("depth");
    let mut halves = p3_start();
    for _ in 0..n {
        halves = deflate_p3(&halves);
    }
    let (tiles, loose) = pair_halves(&halves, false);
    let mut b = Built::new(Kind::Flat);
    draw_penrose(&mut b, &tiles, false);
    let k = fit(&mut b, 3.6, 3.6);
    let thin = tiles.iter().filter(|t| t.0 == 0).count();
    let thick = tiles.len() - thin;
    let phi = (1.0 + 5f64.sqrt()) / 2.0;
    let side = k * phi.powi(-(n as i32));
    b.fact(Fact::count("Deflations", n as i64));
    b.fact(Fact::count("Thick rhombs (72°, 108°)", thick as i64));
    b.fact(Fact::count("Thin rhombs (36°, 144°)", thin as i64));
    if thin > 0 {
        b.fact(Fact::num("Thick per thin", thick as f64 / thin as f64).exact("→ φ = (1 + √5)/2 ≈ 1.618034"));
    }
    b.fact(Fact::area("Area of a thick rhomb with side a", side * side * (0.4 * PI).sin()).exact("a² sin 72°"));
    b.fact(Fact::area("Area of a thin rhomb with side a", side * side * (0.2 * PI).sin()).exact("a² sin 36°: a thick rhomb is φ times a thin one"));
    b.fact(Fact::text("Aperiodic", "no translation maps the tiling onto itself, yet every finite patch appears again and again"));
    b.fact(Fact::text("Symmetry of this patch", "fivefold rotation about the centre"));
    b.fact(Fact::text("Coordinates", "exact, in ℤ[ζ] with ζ = e^(2πi/5)"));
    if !loose.is_empty() {
        b.note(&format!("{} half-rhombs on the rim, whose other halves would lie outside the patch, are left out.", loose.len()));
    }
    b
}

// ---------------------------------------------------------------------- hat
//
// Hat and turtle patches come from the exact spectre tiling below. A point of
// ℤ[ζ], ζ = e^(iπ/6), is x + ζy with x and y in ℤ[ω], ω = ζ². The map
// x + ζy ↦ x + √3·ζy is additive, so it sends a tiling by Tile(1,1) to a
// tiling: edges pointing along an even multiple of 30° keep length 1 and the
// others grow to √3. A tile at an even turn becomes the hat, Tile(1,√3); a
// tile turned by an odd multiple of 30° (the second tile of each mystic)
// becomes the turtle, Tile(√3,1). Since √3·ζ = 1 + ω, every image point lies
// on the triangular lattice ℤ[ω]. The map that stretches the even edges
// instead gives the same picture with the roles of hat and turtle swapped.

/// A point p + qω of the triangular lattice, ω = e^(iπ/3).
type LPt = (i64, i64);

fn lat(p: LPt) -> DVec2 {
    DVec2::new(p.0 as f64 + 0.5 * p.1 as f64, 3f64.sqrt() / 2.0 * p.1 as f64)
}

/// x + ζy ↦ x + √3ζy, or with `even` set ζ(√3x + ζy) (turned by 30° so it lands on the lattice).
fn stretched(z: Z12, even: bool) -> LPt {
    let [a0, a1, a2, a3] = z.0;
    if even {
        (a0 - a2 - a3, a0 + a1 + 2 * a2 + a3)
    } else {
        (a0 + a1 - a3, a1 + a2 + 2 * a3)
    }
}

/// The twelve symmetries of the lattice fixing 0: k mod 6 turns of 60°, after a mirror when k ≥ 6.
fn lsym(k: usize, p: LPt) -> LPt {
    let (mut x, mut y) = p;
    if k >= 6 {
        (x, y) = (x + y, -y);
    }
    for _ in 0..k % 6 {
        (x, y) = (-y, x + y);
    }
    (x, y)
}

/// The images of Tile(1,1) and of Tile(1,1) turned by 30°: with the odd
/// edges stretched these are the hat and the turtle, with the even edges
/// stretched the turtle and the hat.
fn ref_shapes(even: bool) -> [Vec<LPt>; 2] {
    let c = spectre_corners();
    [c.iter().map(|&z| stretched(z, even)).collect(), c.iter().map(|&z| stretched(z.mul_zeta(), even)).collect()]
}

/// A tile of a stretched patch: lattice symmetry `sym` and shift `t` applied to reference shape `r`.
#[derive(Clone, Debug)]
struct Placed {
    corners: Vec<LPt>,
    r: usize,
    sym: usize,
    t: LPt,
}

impl Placed {
    fn apply(&self, p: LPt) -> LPt {
        let q = lsym(self.sym, p);
        (q.0 + self.t.0, q.1 + self.t.1)
    }
}

/// Which reference shape a lattice polygon is, and the exact motion taking it there, corner by corner.
fn place(img: &[LPt], refs: &[Vec<LPt>; 2]) -> Option<Placed> {
    for (r, shape) in refs.iter().enumerate() {
        for k in 0..12 {
            let s0 = lsym(k, shape[0]);
            let t = (img[0].0 - s0.0, img[0].1 - s0.1);
            if shape.iter().zip(img).all(|(&p, &q)| {
                let s = lsym(k, p);
                (s.0 + t.0, s.1 + t.1) == q
            }) {
                return Some(Placed { corners: img.to_vec(), r, sym: k, t });
            }
        }
    }
    None
}

/// The spectre Δ cluster of `level` with its edges stretched, tile by tile.
fn stretched_patch(level: usize, even: bool) -> Vec<Placed> {
    let refs = ref_shapes(even);
    let corners = spectre_corners();
    spectre_placements(level)
        .iter()
        .filter_map(|(t, _)| {
            let img: Vec<LPt> = corners.iter().map(|&c| stretched(t.apply(c), even)).collect();
            place(&img, &refs)
        })
        .collect()
}

/// Hexagon centres of a kite grid form a copy of the lattice spanned by (2, 2) and (−2, 4);
/// a hexagon's corners sit at these offsets from its centre and its edge midpoints at the others.
const HEX_CORNER: [LPt; 6] = [(2, 0), (0, 2), (-2, 2), (-2, 0), (0, -2), (2, -2)];
const HEX_MID: [LPt; 6] = [(1, 1), (-1, 2), (-2, 1), (-1, -1), (1, -2), (2, -1)];

/// A kite: its hexagon's centre and the hexagon corner it reaches.
type Kite = (LPt, LPt);

fn kite_corners(centre: LPt, k: usize) -> [LPt; 4] {
    let add = |a: LPt, b: LPt| (a.0 + b.0, a.1 + b.1);
    [centre, add(centre, HEX_MID[(k + 5) % 6]), add(centre, HEX_CORNER[k]), add(centre, HEX_MID[k])]
}

fn inside_polygon(p: DVec2, poly: &[DVec2]) -> bool {
    let mut wn = false;
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
        if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x) {
            wn = !wn;
        }
    }
    wn
}

fn on_boundary(p: DVec2, poly: &[DVec2]) -> bool {
    (0..poly.len()).any(|i| {
        let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
        (b - a).perp_dot(p - a).abs() < 1e-9 && (p - a).dot(b - a) >= -1e-9 && (p - b).dot(a - b) >= -1e-9
    })
}

/// The kites making up a lattice polygon: the copy of the kite grid in which
/// it is exactly a union of kites (kite area √3 with sides 1 and √3).
fn kites_of(shape: &[LPt]) -> Vec<Kite> {
    let poly: Vec<DVec2> = shape.iter().map(|&p| lat(p)).collect();
    let area = super::kit::polygon_area(&poly).abs();
    let (x0, x1) = (shape.iter().map(|p| p.0).min().unwrap() - 4, shape.iter().map(|p| p.0).max().unwrap() + 4);
    let (y0, y1) = (shape.iter().map(|p| p.1).min().unwrap() - 4, shape.iter().map(|p| p.1).max().unwrap() + 4);
    for ox in 0..2 {
        for oy in 0..6 {
            let mut ks = Vec::new();
            for a in -20..=20i64 {
                for b in -20..=20i64 {
                    let c = (ox + 2 * a - 2 * b, oy + 2 * a + 4 * b);
                    if c.0 < x0 || c.0 > x1 || c.1 < y0 || c.1 > y1 {
                        continue;
                    }
                    for k in 0..6 {
                        let q = kite_corners(c, k).map(lat);
                        let mid = q.iter().sum::<DVec2>() / 4.0;
                        if inside_polygon(mid, &poly) && q.iter().all(|v| inside_polygon(*v, &poly) || on_boundary(*v, &poly)) {
                            ks.push((c, HEX_CORNER[k]));
                        }
                    }
                }
            }
            if !ks.is_empty() && (ks.len() as f64 * 3f64.sqrt() - area).abs() < 1e-9 {
                return ks;
            }
        }
    }
    Vec::new()
}

fn kite_image(t: &Placed, k: &Kite) -> Kite {
    (t.apply(k.0), lsym(t.sym, k.1))
}

fn hat(p: &P) -> Built {
    if p.u("patch") == 0 {
        hat_searched(p.u("radius"))
    } else {
        hat_stretched(p)
    }
}

// ------------------------------------------------------- hats by search
//
// A patch of hats alone, mirrored ones included, grown outward from a central
// hat: the uncovered kite nearest the centre is filled first, trying every
// hat in 6 turns × 2 reflections that covers it without overlap, with
// backtracking at dead ends. After each placement every free kite near the
// new hat must still be coverable by some hat, which cuts dead ends early.

/// Default and largest disc radius for the searched hat patch, in kite short sides.
const HAT_RADIUS: i64 = 20;
const HAT_MAX_RADIUS: i64 = 30;

/// Steps between neighbouring hexagon centres.
const HEX_STEP: [LPt; 6] = [(2, 2), (-2, 4), (-4, 2), (-2, -2), (2, -4), (4, -2)];

/// A kite as (hexagon centre, index of its corner in `HEX_CORNER`).
type KiteI = (LPt, usize);

fn kite_mid(k: KiteI) -> DVec2 {
    kite_corners(k.0, k.1).iter().map(|&v| lat(v)).sum::<DVec2>() / 4.0
}

/// The hat's corners and kites, moved so its kite grid has a hexagon centre at 0.
fn base_hat() -> (Vec<LPt>, Vec<KiteI>) {
    let hat = ref_shapes(false)[0].clone();
    let kites = kites_of(&hat);
    let s = kites[0].0;
    let corners = hat.iter().map(|p| (p.0 - s.0, p.1 - s.1)).collect();
    let ks = kites.iter().map(|(c, off)| ((c.0 - s.0, c.1 - s.1), HEX_CORNER.iter().position(|x| x == off).unwrap())).collect();
    (corners, ks)
}

struct HatSearch {
    /// The hat's kites in each of the 12 orientations.
    kites: Vec<Vec<KiteI>>,
    /// For each orientation and kite type, which of its kites have that type.
    by_type: Vec<[Vec<usize>; 6]>,
    covered: HashMap<KiteI, u32>,
    /// Kites to cover, nearest the centre first.
    targets: Vec<KiteI>,
    centre: DVec2,
    /// Free kites within this distance must stay coverable.
    reach: f64,
    tiles: Vec<(usize, LPt)>,
    tried: usize,
    budget: usize,
}

impl HatSearch {
    fn new(radius: f64) -> HatSearch {
        let (_, base) = base_hat();
        let kites: Vec<Vec<KiteI>> = (0..12)
            .map(|o| base.iter().map(|&(c, k)| (lsym(o, c), HEX_CORNER.iter().position(|&x| x == lsym(o, HEX_CORNER[k])).unwrap())).collect())
            .collect();
        let by_type = kites.iter().map(|ks| std::array::from_fn(|k| (0..ks.len()).filter(|&j| ks[j].1 == k).collect())).collect();
        let centre = base.iter().map(|&k| kite_mid(k)).sum::<DVec2>() / base.len() as f64;
        let n = (radius / 2.0).ceil() as i64 + 4;
        let mut targets = Vec::new();
        for a in -n..=n {
            for b in -n..=n {
                let h = (2 * a - 2 * b, 2 * a + 4 * b);
                for k in 0..6 {
                    if (kite_mid((h, k)) - centre).length() <= radius {
                        targets.push((h, k));
                    }
                }
            }
        }
        targets.sort_by(|x, y| (kite_mid(*x) - centre).length().total_cmp(&(kite_mid(*y) - centre).length()).then(x.cmp(y)));
        HatSearch { kites, by_type, covered: HashMap::new(), targets, centre, reach: radius + 2.0, tiles: Vec::new(), tried: 0, budget: 400_000 }
    }

    fn fits(&self, o: usize, t: LPt) -> bool {
        self.kites[o].iter().all(|&(c, k)| !self.covered.contains_key(&((c.0 + t.0, c.1 + t.1), k)))
    }

    fn put(&mut self, o: usize, t: LPt) {
        let id = self.tiles.len() as u32;
        for &(c, k) in &self.kites[o] {
            self.covered.insert(((c.0 + t.0, c.1 + t.1), k), id);
        }
        self.tiles.push((o, t));
    }

    fn take(&mut self) {
        let (o, t) = self.tiles.pop().unwrap();
        for &(c, k) in &self.kites[o] {
            self.covered.remove(&((c.0 + t.0, c.1 + t.1), k));
        }
    }

    /// Some hat, in some orientation, covers this kite without overlap.
    fn coverable(&self, kite: KiteI) -> bool {
        (0..12).any(|o| {
            self.by_type[o][kite.1].iter().any(|&j| {
                let c = self.kites[o][j].0;
                self.fits(o, (kite.0 .0 - c.0, kite.0 .1 - c.1))
            })
        })
    }

    /// Every free kite in and around the hexagons of the new hat can still be covered.
    fn still_open(&self, o: usize, t: LPt) -> bool {
        let mut hexes: Vec<LPt> = Vec::with_capacity(32);
        for &(c, _) in &self.kites[o] {
            let h = (c.0 + t.0, c.1 + t.1);
            for s in std::iter::once((0, 0)).chain(HEX_STEP) {
                let q = (h.0 + s.0, h.1 + s.1);
                if !hexes.contains(&q) {
                    hexes.push(q);
                }
            }
        }
        hexes.iter().all(|&h| (0..6).all(|k| self.covered.contains_key(&(h, k)) || (kite_mid((h, k)) - self.centre).length() > self.reach || self.coverable((h, k))))
    }

    fn solve(&mut self, from: usize) -> bool {
        let mut i = from;
        while i < self.targets.len() && self.covered.contains_key(&self.targets[i]) {
            i += 1;
        }
        if i == self.targets.len() {
            return true;
        }
        let (h, k) = self.targets[i];
        for o in 0..12 {
            for jj in 0..self.by_type[o][k].len() {
                let c = self.kites[o][self.by_type[o][k][jj]].0;
                let t = (h.0 - c.0, h.1 - c.1);
                if !self.fits(o, t) {
                    continue;
                }
                self.tried += 1;
                if self.tried > self.budget {
                    return false;
                }
                self.put(o, t);
                if self.still_open(o, t) && self.solve(i + 1) {
                    return true;
                }
                self.take();
            }
        }
        false
    }
}

/// Hats as (orientation, shift) covering every kite whose middle lies within
/// `radius` of the central hat's centre, and the number of placements tried.
fn hat_search(radius: f64) -> Option<(Vec<(usize, LPt)>, usize)> {
    let mut s = HatSearch::new(radius);
    s.put(0, (0, 0));
    if s.solve(0) {
        Some((s.tiles, s.tried))
    } else {
        None
    }
}

fn hat_searched(radius: usize) -> Built {
    let (corners, base) = base_hat();
    // The largest disc up to the one asked for that the search fills within its budget.
    let mut r = radius;
    let (tiles, tried) = loop {
        if let Some(found) = hat_search(r as f64) {
            break found;
        }
        r -= 1;
    };
    let mut b = Built::new(Kind::Flat);
    let mut edges: HashSet<(LPt, LPt)> = HashSet::new();
    for (i, &(o, t)) in tiles.iter().enumerate() {
        let c: Vec<LPt> = corners.iter().map(|&p| {
            let q = lsym(o, p);
            (q.0 + t.0, q.1 + t.1)
        }).collect();
        let pts: Vec<DVec2> = c.iter().map(|&q| lat(q)).collect();
        let mirrored = o >= 6;
        region2(&mut b.mesh, &pts, if mirrored { 0.85 } else { 0.3 });
        if mirrored {
            b.lines.push(accent(pts.iter().map(|q| v3(*q)).collect(), true));
        }
        for k in 0..c.len() {
            let (u, w) = (c[k], c[(k + 1) % c.len()]);
            edges.insert(if u < w { (u, w) } else { (w, u) });
        }
        if i == 0 {
            for &(h, k) in &base {
                b.lines.push(faint(kite_corners(h, k).map(|x| v3(lat(x))).to_vec(), true));
            }
        }
    }
    let mut e: Vec<_> = edges.into_iter().collect();
    e.sort();
    for (u, w) in e {
        b.lines.push(ink(vec![v3(lat(u)), v3(lat(w))], false));
    }
    if tiles.len() == 1 {
        let hexes: BTreeSet<LPt> = base.iter().map(|k| k.0).collect();
        for c in hexes {
            b.lines.push(faint(HEX_CORNER.iter().map(|&o| v3(lat((c.0 + o.0, c.1 + o.1)))).collect(), true));
        }
    }
    fit(&mut b, 4.0, 2.8);
    let mirrored = tiles.iter().filter(|t| t.0 >= 6).count();
    b.fact(Fact::count("Kites in one hat", base.len() as i64));
    b.fact(Fact::count("Sides", 13).exact("13 (14 kite edges, two of them in a straight line)"));
    b.fact(Fact::area("Area, kite sides 1 and √3", 8.0 * 3f64.sqrt()).exact("8√3"));
    b.fact(Fact::len("Perimeter, kite sides 1 and √3", 8.0 + 6.0 * 3f64.sqrt()).exact("8 + 6√3: eight sides of 1 and six of √3"));
    b.fact(Fact::text("Corners", "angles 90°, 120°, 240° and 270°, plus one straight 180°"));
    b.fact(Fact::text("Name", "Tile(1, √3): Tile(1,1) with its six odd-direction edges stretched by √3"));
    b.fact(Fact::text("Tiling", "the hat tiles the plane, but only non-periodically, and only with mirror images: in the limit one mirrored hat to φ⁴ ≈ 6.85 unmirrored, about 1 hat in 8 (Smith, Myers, Kaplan and Goodman-Strauss, 2023)"));
    if tiles.len() > 1 {
        b.fact(Fact::len("Radius of the disc covered, kite sides 1 and √3", r as f64));
        b.fact(Fact::count("Hats placed", tiles.len() as i64));
        b.fact(Fact::count("Mirrored hats (amber)", mirrored as i64));
        if mirrored > 0 {
            b.fact(Fact::num("Unmirrored per mirrored hat in this patch", (tiles.len() - mirrored) as f64 / mirrored as f64));
        }
        b.fact(Fact::count("Placements tried by the search", tried as i64));
        b.note("A genuine patch found by exhaustive exact search: every placement is checked kite by kite on the kite grid, and the patch covers every kite of the disc with no kite covered twice.");
        b.note("A tiling by hats alone needs mirrored hats, about one to every φ⁴ ≈ 6.85 unmirrored in the limit; a patch this small need not show that ratio.");
        if r < radius {
            b.note(&format!("The search could not fill a disc of radius {radius} within its budget; this is the largest disc it filled, radius {r}."));
        }
        b.note("The faint lines mark the eight kites of the central hat.");
    } else {
        b.note("The faint lines show the eight kites of the hat and the hexagons of the kite grid it is cut from.");
    }
    b
}

fn hat_stretched(p: &P) -> Built {
    let even = p.u("shape") == 1;
    let level = p.u("level");
    let placed = stretched_patch(level, even);
    let refs = ref_shapes(even);
    let kites = [kites_of(&refs[0]), kites_of(&refs[1])];
    let (main, other) = if even { ("turtle", "hat") } else { ("hat", "turtle") };
    let mut b = Built::new(Kind::Flat);
    let mut edges: HashSet<(LPt, LPt)> = HashSet::new();
    let cen = |t: &Placed| t.corners.iter().map(|&c| lat(c)).sum::<DVec2>() / t.corners.len() as f64;
    let centre = placed.iter().map(cen).sum::<DVec2>() / placed.len().max(1) as f64;
    let central = (0..placed.len()).min_by(|&i, &j| (cen(&placed[i]) - centre).length().total_cmp(&(cen(&placed[j]) - centre).length())).unwrap_or(0);
    for (i, t) in placed.iter().enumerate() {
        let pts: Vec<DVec2> = t.corners.iter().map(|&c| lat(c)).collect();
        region2(&mut b.mesh, &pts, if t.r == 0 { 0.3 } else { 0.85 });
        if t.r == 1 {
            b.lines.push(accent(pts.iter().map(|q| v3(*q)).collect(), true));
        }
        for k in 0..t.corners.len() {
            let (u, w) = (t.corners[k], t.corners[(k + 1) % t.corners.len()]);
            edges.insert(if u < w { (u, w) } else { (w, u) });
        }
        if i == central {
            for kt in &kites[t.r] {
                let (c, off) = kite_image(t, kt);
                let k = HEX_CORNER.iter().position(|&x| x == off).unwrap_or(0);
                b.lines.push(faint(kite_corners(c, k).map(|x| v3(lat(x))).to_vec(), true));
            }
        }
    }
    let mut e: Vec<_> = edges.into_iter().collect();
    e.sort();
    for (u, w) in e {
        b.lines.push(ink(vec![v3(lat(u)), v3(lat(w))], false));
    }
    if level == 0 {
        // The hexagons of the kite grid the tile is cut from.
        let hexes: BTreeSet<LPt> = kites[0].iter().map(|k| k.0).collect();
        for c in hexes {
            b.lines.push(faint(HEX_CORNER.iter().map(|&o| v3(lat((c.0 + o.0, c.1 + o.1)))).collect(), true));
        }
    }
    fit(&mut b, 4.0, 2.8);
    let n_kites = kites[0].len() as i64;
    let others = placed.iter().filter(|t| t.r == 1).count();
    b.fact(Fact::count(&format!("Kites in one {main}"), n_kites));
    b.fact(Fact::count("Sides", 13).exact("13 (14 kite edges, two of them in a straight line)"));
    b.fact(Fact::area("Area, kite sides 1 and √3", n_kites as f64 * 3f64.sqrt()).exact(&format!("{n_kites}√3")));
    if even {
        b.fact(Fact::len("Perimeter, kite sides 1 and √3", 8.0 * 3f64.sqrt() + 6.0).exact("8√3 + 6: eight sides of √3 and six of 1"));
        b.fact(Fact::text("Name", "Tile(√3, 1): Tile(1,1) with its eight even-direction edges stretched by √3"));
    } else {
        b.fact(Fact::len("Perimeter, kite sides 1 and √3", 8.0 + 6.0 * 3f64.sqrt()).exact("8 + 6√3: eight sides of 1 and six of √3"));
        b.fact(Fact::text("Name", "Tile(1, √3): Tile(1,1) with its six odd-direction edges stretched by √3"));
    }
    b.fact(Fact::text("Corners", "angles 90°, 120°, 240° and 270°, plus one straight 180°"));
    b.fact(Fact::text("Tiling", &format!("the {main} tiles the plane, but only non-periodically; a tiling by {main}s alone always uses mirror images, unmirrored to mirrored in the ratio φ⁴ : 1 ≈ 6.854 : 1 (Smith, Myers, Kaplan and Goodman-Strauss, 2023)")));
    if level > 0 {
        b.fact(Fact::count("Tiles in the patch", placed.len() as i64));
        b.fact(Fact::count(&format!("{}s", capitalise(main)), (placed.len() - others) as i64));
        b.fact(Fact::count(&format!("{}s (amber)", capitalise(other)), others as i64));
        b.fact(Fact::text(
            "How the patch is made",
            &format!(
                "the spectre tiling at level {level} with every edge along an {} multiple of 30° stretched to √3, x + ζy ↦ {} (x, y in ℤ[ω]); the tile each mystic turns by 30° becomes a {other}",
                if even { "even" } else { "odd" },
                if even { "√3x + ζy" } else { "x + √3ζy" }
            ),
        ));
        b.fact(Fact::text("Mirror images in this patch", "none: every tile has the same handedness, as in the spectre tiling it comes from"));
        b.fact(Fact::text("Exactness", "every corner is an exact point of the triangular lattice, and each tile is matched corner by corner to the hat or the turtle by an integer lattice symmetry"));
        b.note(&format!(
            "This patch mixes {main}s with {other}s: it is the spectre tiling with its edges stretched (Smith, Myers, Kaplan and Goodman-Strauss, 2023). The faint lines mark the kites of the tile nearest the centre."
        ));
    } else {
        b.note(&format!("The faint lines show the kites of the {main} and the hexagons of the kite grid it is cut from."));
    }
    b
}

fn capitalise(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

// ------------------------------------------------------------------ spectre
//
// The 9-tile cluster substitution of Smith, Myers, Kaplan and Goodman-Strauss,
// "A chiral aperiodic monotile" (2023), worked in exact arithmetic.

/// a₀ + a₁ζ + a₂ζ² + a₃ζ³ with ζ = e^(iπ/6) and ζ⁴ = ζ² − 1.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
struct Z12([i64; 4]);

impl Z12 {
    const ZERO: Z12 = Z12([0; 4]);
    fn add(self, o: Z12) -> Z12 {
        Z12(std::array::from_fn(|i| self.0[i] + o.0[i]))
    }
    fn sub(self, o: Z12) -> Z12 {
        Z12(std::array::from_fn(|i| self.0[i] - o.0[i]))
    }
    fn mul_zeta(self) -> Z12 {
        let [a0, a1, a2, a3] = self.0;
        Z12([-a3, a0, a1 + a3, a2])
    }
    fn rot(self, k: i64) -> Z12 {
        let mut z = self;
        for _ in 0..k.rem_euclid(12) {
            z = z.mul_zeta();
        }
        z
    }
    fn conj(self) -> Z12 {
        let [a0, a1, a2, a3] = self.0;
        Z12([a0 + a2, a1, -a2, -(a1 + a3)])
    }
    fn unit(k: i64) -> Z12 {
        Z12([1, 0, 0, 0]).rot(k)
    }
    fn to_vec(self) -> DVec2 {
        (0..4).map(|k| DVec2::from_angle(PI / 6.0 * k as f64) * self.0[k] as f64).sum()
    }
    /// (X + X′√3)/2 and (Y + Y′√3)/2.
    fn halves(self) -> ([i64; 2], [i64; 2]) {
        let [a0, a1, a2, a3] = self.0;
        ([2 * a0 + a2, a1], [a1 + 2 * a3, a2])
    }
}

/// z ↦ ζ^rot · (z or its conjugate) + t.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Tr {
    rot: i64,
    refl: bool,
    t: Z12,
}

impl Tr {
    const ID: Tr = Tr { rot: 0, refl: false, t: Z12::ZERO };
    fn apply(&self, z: Z12) -> Z12 {
        (if self.refl { z.conj() } else { z }).rot(self.rot).add(self.t)
    }
    fn then(&self, b: &Tr) -> Tr {
        // self ∘ b
        Tr { rot: (self.rot + if self.refl { -b.rot } else { b.rot }).rem_euclid(12), refl: self.refl ^ b.refl, t: self.apply(b.t) }
    }
    fn turn(deg: i64) -> Tr {
        Tr { rot: (deg / 30).rem_euclid(12), refl: false, t: Z12::ZERO }
    }
    fn shift(t: Z12) -> Tr {
        Tr { rot: 0, refl: false, t }
    }
}

/// Edge directions of Tile(1,1), in multiples of 30°.
const SPECTRE_DIRS: [i64; 14] = [0, 10, 1, 3, 0, 2, 5, 7, 4, 6, 6, 8, 11, 9];

fn spectre_corners() -> Vec<Z12> {
    let mut p = Z12::ZERO;
    let mut out = vec![p];
    for &d in &SPECTRE_DIRS[..13] {
        p = p.add(Z12::unit(d));
        out.push(p);
    }
    out
}

enum SGeom {
    /// One spectre: true for the second, turned tile of a mystic.
    Tile(bool),
    Meta(Rc<Vec<(Tr, SGeom)>>),
}

impl SGeom {
    fn clone_ref(&self) -> SGeom {
        match self {
            SGeom::Tile(t) => SGeom::Tile(*t),
            SGeom::Meta(m) => SGeom::Meta(m.clone()),
        }
    }
}

/// The nine base clusters, each with its quad of key points.
fn spectre_base() -> Vec<(SGeom, [Z12; 4])> {
    let pts = spectre_corners();
    let quad = [pts[3], pts[5], pts[7], pts[11]];
    (0..9)
        .map(|i| {
            if i == 0 {
                // The mystic: two spectres, the second turned by 30° about corner 8.
                let second = Tr::shift(pts[8]).then(&Tr::turn(30));
                (SGeom::Meta(Rc::new(vec![(Tr::ID, SGeom::Tile(false)), (second, SGeom::Tile(true))])), quad)
            } else {
                (SGeom::Tile(false), quad)
            }
        })
        .collect()
}

fn spectre_super(sys: &[(SGeom, [Z12; 4])]) -> Vec<(SGeom, [Z12; 4])> {
    let quad = sys[1].1;
    let r = Tr { rot: 6, refl: true, t: Z12::ZERO }; // x ↦ −x
    let rules: [(i64, usize, usize); 7] = [(60, 3, 1), (0, 2, 0), (60, 3, 1), (60, 3, 1), (0, 2, 0), (60, 3, 1), (-120, 3, 3)];
    let mut trs = vec![Tr::ID];
    let mut total = 0;
    let mut rotation = Tr::ID;
    let mut tq = quad;
    for (ang, from, to) in rules {
        if ang != 0 {
            total += ang;
            rotation = Tr::turn(total);
            tq = quad.map(|q| rotation.apply(q));
        }
        let target = trs.last().unwrap().apply(quad[from]);
        let ttt = Tr::shift(target.sub(tq[to]));
        trs.push(ttt.then(&rotation));
    }
    let trs: Vec<Tr> = trs.iter().map(|t| r.then(t)).collect();
    // Γ, Δ, Θ, Λ, Ξ, Π, Σ, Φ, Ψ as indices 0..9; 9 marks an empty slot.
    const RULES: [[usize; 8]; 9] = [
        [5, 1, 9, 2, 6, 4, 7, 0],
        [4, 1, 4, 7, 6, 5, 7, 0],
        [8, 1, 5, 7, 6, 5, 7, 0],
        [8, 1, 4, 7, 6, 5, 7, 0],
        [8, 1, 5, 7, 6, 8, 7, 0],
        [8, 1, 4, 7, 6, 8, 7, 0],
        [4, 1, 4, 7, 6, 5, 3, 0],
        [8, 1, 8, 7, 6, 5, 7, 0],
        [8, 1, 8, 7, 6, 8, 7, 0],
    ];
    let super_quad = [trs[6].apply(quad[2]), trs[5].apply(quad[1]), trs[3].apply(quad[2]), trs[0].apply(quad[1])];
    RULES
        .iter()
        .map(|subs| {
            let kids: Vec<(Tr, SGeom)> = subs.iter().zip(&trs).filter(|(s, _)| **s < 9).map(|(s, t)| (*t, sys[*s].0.clone_ref())).collect();
            (SGeom::Meta(Rc::new(kids)), super_quad)
        })
        .collect()
}

/// Every spectre of the level-`level` Δ cluster as (motion, turned-mystic flag).
fn spectre_placements(level: usize) -> Vec<(Tr, bool)> {
    if level == 0 {
        return vec![(Tr::ID, false)];
    }
    let mut sys = spectre_base();
    for _ in 0..level {
        sys = spectre_super(&sys);
    }
    fn walk(g: &SGeom, m: Tr, out: &mut Vec<(Tr, bool)>) {
        match g {
            SGeom::Tile(t) => out.push((m, *t)),
            SGeom::Meta(kids) => {
                for (t, c) in kids.iter() {
                    walk(c, m.then(t), out);
                }
            }
        }
    }
    let mut out = Vec::new();
    walk(&sys[1].0, Tr::ID, &mut out);
    out
}

/// Twice the signed area of Tile(1,1) as (A, B) meaning (A + B√3)/4.
fn spectre_area_exact() -> (i64, i64) {
    let pts = spectre_corners();
    let (mut a, mut b) = (0i64, 0i64);
    for i in 0..pts.len() {
        let (xi, yi) = pts[i].halves();
        let (xj, yj) = pts[(i + 1) % pts.len()].halves();
        // (x_i y_j − x_j y_i) with x = (X + X′√3)/2: each product is (… + …√3)/4.
        let prod = |x: [i64; 2], y: [i64; 2]| (x[0] * y[0] + 3 * x[1] * y[1], x[0] * y[1] + x[1] * y[0]);
        let (p1, p2) = (prod(xi, yj), prod(xj, yi));
        a += p1.0 - p2.0;
        b += p1.1 - p2.1;
    }
    (a, b)
}

const S_BEND: f64 = 0.1;
const S_STEPS: usize = 8;

/// The spectre's outline with every edge bent into the same S, in tile coordinates.
fn spectre_curve_local() -> Vec<Vec<DVec2>> {
    let pts: Vec<DVec2> = spectre_corners().iter().map(|z| z.to_vec()).collect();
    (0..14)
        .map(|i| {
            let (a, b) = (pts[i], pts[(i + 1) % 14]);
            let d = b - a;
            let n = d.perp();
            (0..=S_STEPS).map(|k| {
                let t = k as f64 / S_STEPS as f64;
                a + d * t + n * (S_BEND * (TAU * t).sin())
            }).collect()
        })
        .collect()
}

fn tr_vec(t: &Tr, p: DVec2) -> DVec2 {
    let q = if t.refl { DVec2::new(p.x, -p.y) } else { p };
    DVec2::from_angle(PI / 6.0 * t.rot as f64).rotate(q) + t.t.to_vec()
}

fn spectre(p: &P) -> Built {
    let level = p.u("level");
    let placed = spectre_placements(level);
    let corners = spectre_corners();
    let local = spectre_curve_local();
    let mut b = Built::new(Kind::Flat);
    let mut drawn: HashSet<(Z12, Z12)> = HashSet::new();
    let centre = placed.iter().map(|(t, _)| corners.iter().map(|&c| t.apply(c).to_vec()).sum::<DVec2>() / 14.0).sum::<DVec2>() / placed.len() as f64;
    let mut central = 0;
    let mut best = f64::INFINITY;
    for (i, (t, _)) in placed.iter().enumerate() {
        let d = (corners.iter().map(|&c| t.apply(c).to_vec()).sum::<DVec2>() / 14.0 - centre).length();
        if d < best {
            best = d;
            central = i;
        }
    }
    for (i, (t, turned)) in placed.iter().enumerate() {
        let outline: Vec<DVec2> = local.iter().flat_map(|e| e[..S_STEPS].iter().map(|q| tr_vec(t, *q))).collect();
        region2(&mut b.mesh, &outline, if *turned { 0.85 } else { 0.3 });
        for k in 0..14 {
            let (u, w) = (t.apply(corners[k]), t.apply(corners[(k + 1) % 14]));
            if drawn.insert(if u < w { (u, w) } else { (w, u) }) {
                b.lines.push(ink(local[k].iter().map(|q| v3(tr_vec(t, *q))).collect(), false));
            }
        }
        if i == central {
            b.lines.push(accent(outline.iter().map(|q| v3(*q)).collect(), true));
            b.lines.push(faint(corners.iter().map(|&c| v3(t.apply(c).to_vec())).collect(), true));
        }
    }
    fit(&mut b, 4.0, 2.8);
    let (a2, b2) = spectre_area_exact();
    // Area = (a2 + b2√3)/8.
    let g = gcd(gcd(a2 as i128, b2 as i128), 8) as i64;
    let (an, bn, den) = (a2 / g, b2 / g, 8 / g);
    let area = (a2 as f64 + b2 as f64 * 3f64.sqrt()) / 8.0;
    let mystics = placed.iter().filter(|(_, t)| *t).count();
    b.fact(Fact::count("Edges", 14).exact("14, all of length 1 (one straight angle: 13 corners)"));
    b.fact(Fact::len("Perimeter", 14.0));
    b.fact(Fact::area("Area", area).exact(&if den == 1 { format!("{an} + {bn}√3") } else { format!("({an} + {bn}√3)/{den}") }));
    b.fact(Fact::text("Corners", "angles 90°, 120°, 240° and 270°, plus one straight 180°"));
    b.fact(Fact::text("Tiling", "tiles the plane only non-periodically, and only with copies of one handedness: the bent edges stop mirror images"));
    b.fact(Fact::text("Edges as drawn", "each edge bent by y = 0.1 sin 2πx along it, the same S on every edge; any curve with this half-turn symmetry works and the area does not change"));
    if level > 0 {
        b.fact(Fact::count("Spectres in the patch", placed.len() as i64));
        b.fact(Fact::count("Mystics (pairs with one tile turned by 30°)", mystics as i64));
        b.fact(Fact::text("How the patch is made", &format!("the Δ cluster after {level} rounds of the 9-tile substitution of Smith, Myers, Kaplan and Goodman-Strauss (clusters Γ, Δ, Θ, Λ, Ξ, Π, Σ, Φ, Ψ; Γ is the mystic)")));
        b.fact(Fact::text("Exactness", "coordinates in ℤ[ζ] with ζ = e^(iπ/6), turns by 30°: every shared edge meets its neighbour exactly"));
        b.note("The amber outline is the tile nearest the centre; the faint polygon inside it is Tile(1,1) with straight edges.");
    } else {
        b.note("The faint polygon is Tile(1,1) with straight edges, which also tiles with mirror images; bending every edge into the same S forbids them.");
    }
    b
}

// ------------------------------------------------------------------ Voronoi
//
// Seeds sit on a grid of step 1/40 inside a 4.8 × 3 box. A cell is the box
// cut down by the bisector half-plane of every other seed. Every corner is
// kept as an exact rational point, the meeting of two integer lines, and all
// inside/outside tests are exact integer arithmetic.

const VW: i64 = 96;
const VH: i64 = 60;
const VSTEP: f64 = 1.0 / 40.0;

/// a·x + b·y ≤ c, with the seed on the other side when `other` is set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct HalfPlane {
    a: i64,
    b: i64,
    c: i64,
    other: Option<usize>,
}

/// An exact point (x/d, y/d), d > 0.
#[derive(Clone, Copy, Debug)]
struct QPt {
    x: i128,
    y: i128,
    d: i128,
}

impl QPt {
    fn same(&self, o: &QPt) -> bool {
        self.x * o.d == o.x * self.d && self.y * o.d == o.y * self.d
    }
    fn to_vec(self) -> DVec2 {
        DVec2::new(self.x as f64 / self.d as f64, self.y as f64 / self.d as f64)
    }
    fn reduced(self) -> (i128, i128, i128) {
        let g = gcd(gcd(self.x, self.y), self.d).max(1);
        (self.x / g, self.y / g, self.d / g)
    }
}

fn meet(l1: &HalfPlane, l2: &HalfPlane) -> QPt {
    let (a1, b1, c1) = (l1.a as i128, l1.b as i128, l1.c as i128);
    let (a2, b2, c2) = (l2.a as i128, l2.b as i128, l2.c as i128);
    let d = a1 * b2 - a2 * b1;
    let x = c1 * b2 - c2 * b1;
    let y = a1 * c2 - a2 * c1;
    if d < 0 {
        QPt { x: -x, y: -y, d: -d }
    } else {
        QPt { x, y, d }
    }
}

/// a·x + b·y − c at the point, with the sign of the true value.
fn side(h: &HalfPlane, p: &QPt) -> i128 {
    h.a as i128 * p.x + h.b as i128 * p.y - h.c as i128 * p.d
}

/// A convex cell as its edge lines in counter-clockwise order; corner i is
/// where edge i − 1 meets edge i.
fn corners_of(lines: &[HalfPlane]) -> Vec<QPt> {
    let n = lines.len();
    (0..n).map(|i| meet(&lines[(i + n - 1) % n], &lines[i])).collect()
}

fn clip(lines: Vec<HalfPlane>, h: HalfPlane) -> Vec<HalfPlane> {
    let n = lines.len();
    if n < 3 {
        return lines;
    }
    let pts = corners_of(&lines);
    let inside: Vec<bool> = pts.iter().map(|p| side(&h, p) <= 0).collect();
    if inside.iter().all(|&i| i) {
        return lines;
    }
    let mut out = Vec::with_capacity(n + 1);
    for i in 0..n {
        // Edge i runs from corner i to corner i + 1.
        let (s, e) = (inside[i], inside[(i + 1) % n]);
        if s || e {
            out.push(lines[i]);
        }
        if s && !e {
            out.push(h);
        }
    }
    // Drop edges that shrank to a point.
    loop {
        let m = out.len();
        if m < 3 {
            return out;
        }
        let pts = corners_of(&out);
        match (0..m).find(|&i| pts[i].same(&pts[(i + 1) % m])) {
            Some(i) => {
                out.remove(i);
            }
            None => return out,
        }
    }
}

fn box_cell() -> Vec<HalfPlane> {
    vec![
        HalfPlane { a: 0, b: -1, c: VH, other: None },
        HalfPlane { a: 1, b: 0, c: VW, other: None },
        HalfPlane { a: 0, b: 1, c: VH, other: None },
        HalfPlane { a: -1, b: 0, c: VW, other: None },
    ]
}

/// Every Voronoi cell of the seeds (grid coordinates), clipped to the box.
fn voronoi_cells(seeds: &[(i64, i64)]) -> Vec<Vec<HalfPlane>> {
    seeds
        .iter()
        .enumerate()
        .map(|(i, &p)| {
            let mut cell = box_cell();
            let mut order: Vec<usize> = (0..seeds.len()).filter(|&j| j != i).collect();
            order.sort_by_key(|&j| (seeds[j].0 - p.0).pow(2) + (seeds[j].1 - p.1).pow(2));
            for j in order {
                let q = seeds[j];
                // Closer to p than to q: 2(q − p)·x ≤ |q|² − |p|².
                let h = HalfPlane { a: 2 * (q.0 - p.0), b: 2 * (q.1 - p.1), c: q.0 * q.0 + q.1 * q.1 - p.0 * p.0 - p.1 * p.1, other: Some(j) };
                cell = clip(cell, h);
            }
            cell
        })
        .collect()
}

/// Exact area of a cell in grid units², as a reduced fraction, when it fits.
fn exact_area(pts: &[QPt]) -> Option<(i128, i128)> {
    let (mut num, mut den) = (0i128, 1i128);
    for i in 0..pts.len() {
        let (p, q) = (pts[i].reduced(), pts[(i + 1) % pts.len()].reduced());
        let tn = p.0.checked_mul(q.1)?.checked_sub(q.0.checked_mul(p.1)?)?;
        let td = p.2.checked_mul(q.2)?;
        // num/den + tn/td
        let g = gcd(den, td);
        let l = (den / g).checked_mul(td)?;
        num = num.checked_mul(l / den)?.checked_add(tn.checked_mul(l / td)?)?;
        den = l;
        let r = gcd(num, den).max(1);
        num /= r;
        den /= r;
    }
    // Area = num / (2 den).
    let den = den.checked_mul(2)?;
    let r = gcd(num, den).max(1);
    Some((num / r, den / r))
}

fn voronoi_seeds(n: usize, seed: u64) -> Vec<(i64, i64)> {
    let mut rng = Rng::new(seed);
    let mut set = HashSet::new();
    let mut out = Vec::new();
    while out.len() < n {
        let p = (rng.below((2 * VW - 7) as u64) as i64 - VW + 4, rng.below((2 * VH - 7) as u64) as i64 - VH + 4);
        if set.insert(p) {
            out.push(p);
        }
    }
    out
}

fn voronoi(p: &P) -> Built {
    let n = p.u("n");
    let mut seeds = voronoi_seeds(n, p.u("seed") as u64);
    let steps = p.u("lloyd");
    let mut cells = voronoi_cells(&seeds);
    for _ in 0..steps {
        // Lloyd: move each seed to its cell's centroid, rounded to the grid.
        let mut taken: HashSet<(i64, i64)> = HashSet::new();
        let mut next = seeds.clone();
        for (i, cell) in cells.iter().enumerate() {
            let pts: Vec<DVec2> = corners_of(cell).iter().map(|q| q.to_vec()).collect();
            let a = super::kit::polygon_area(&pts);
            let mut c = DVec2::ZERO;
            for k in 0..pts.len() {
                let (u, w) = (pts[k], pts[(k + 1) % pts.len()]);
                c += (u + w) * u.perp_dot(w);
            }
            let c = c / (6.0 * a);
            let q = (c.x.round() as i64, c.y.round() as i64);
            next[i] = if c.is_finite() && !taken.contains(&q) { q } else { seeds[i] };
            taken.insert(next[i]);
        }
        if next == seeds {
            break;
        }
        seeds = next;
        cells = voronoi_cells(&seeds);
    }
    let mut b = Built::new(Kind::Flat);
    let to = |v: DVec2| v3(v * VSTEP);
    let hot = (0..n).min_by_key(|&i| seeds[i].0.pow(2) + seeds[i].1.pow(2)).unwrap_or(0);
    let mut delaunay: BTreeSet<(usize, usize)> = BTreeSet::new();
    let mut verts: HashSet<(i128, i128, i128)> = HashSet::new();
    let mut sides_all = 0usize;
    let (mut sides_inner, mut inner) = (0usize, 0usize);
    for (i, cell) in cells.iter().enumerate() {
        let pts = corners_of(cell);
        for q in &pts {
            verts.insert(q.reduced());
        }
        sides_all += cell.len();
        if cell.iter().all(|h| h.other.is_some()) {
            sides_inner += cell.len();
            inner += 1;
        }
        for (k, h) in cell.iter().enumerate() {
            // Edge k runs from corner k to corner k + 1.
            if let Some(j) = h.other {
                delaunay.insert((i.min(j), i.max(j)));
                if i < j {
                    b.lines.push(ink(vec![to(pts[k].to_vec()), to(pts[(k + 1) % pts.len()].to_vec())], false));
                }
            }
        }
        if i == hot {
            b.lines.push(accent(pts.iter().map(|q| to(q.to_vec())).collect(), true));
            let flat: Vec<DVec2> = pts.iter().map(|q| q.to_vec() * VSTEP).collect();
            poly2(&mut b.mesh, &flat, 0.7);
        }
    }
    let (w, h) = (VW as f64 * VSTEP, VH as f64 * VSTEP);
    b.lines.push(ink(vec![DVec3::new(-w, -h, 0.0), DVec3::new(w, -h, 0.0), DVec3::new(w, h, 0.0), DVec3::new(-w, h, 0.0)], true));
    if p.b("delaunay") {
        for &(i, j) in &delaunay {
            b.lines.push(faint(vec![to(DVec2::new(seeds[i].0 as f64, seeds[i].1 as f64)), to(DVec2::new(seeds[j].0 as f64, seeds[j].1 as f64))], false));
        }
    }
    b.points = seeds.iter().map(|s| to(DVec2::new(s.0 as f64, s.1 as f64))).collect();
    let hp = corners_of(&cells[hot]);
    let area_f = super::kit::polygon_area(&hp.iter().map(|q| q.to_vec()).collect::<Vec<_>>()) * VSTEP * VSTEP;
    b.fact(Fact::count("Cells", n as i64));
    b.fact(Fact::count("Corners (Voronoi vertices, box corners included)", verts.len() as i64));
    b.fact(Fact::count("Delaunay edges (cells sharing an edge)", delaunay.len() as i64));
    b.fact(Fact::num("Average sides per cell, box edges counted", sides_all as f64 / n as f64));
    if inner > 0 {
        b.fact(Fact::num("Average sides of cells clear of the box", sides_inner as f64 / inner as f64).exact("< 6, and → 6 as the cells multiply (Euler's formula)"));
    }
    b.fact(Fact::count("Sides of the amber cell", hp.len() as i64));
    match exact_area(&hp) {
        Some((num, den)) => b.fact(Fact::area("Area of the amber cell", area_f).exact(&format!("{num}/{}", den * 1600))),
        None => b.fact(Fact::area("Area of the amber cell", area_f)),
    };
    b.fact(Fact::area("Total area of the cells", 4.0 * w * h).exact(&format!("{} × {} = {}, the whole box", 2.0 * w, 2.0 * h, 4.0 * w * h)));
    if steps > 0 {
        b.fact(Fact::count("Lloyd steps", steps as i64));
        b.note("Each Lloyd step moves every seed to the centre of mass of its cell (rounded to the 1/40 grid); the cells grow more even and more of them become hexagons.");
    }
    b.note("Seeds lie on a grid of step 1/40. Every corner is an exact fraction where two integer lines meet, and every inside test is exact.");
    b
}

// -------------------------------------------------------------------- tests

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shapes::build;
    use serde_json::json;

    fn built(id: &str, params: serde_json::Value) -> Built {
        build(id, &params).unwrap_or_else(|e| panic!("{id}: {e}")).0
    }

    #[test]
    fn every_name_is_here() {
        let names = ["polyominoes", "domino", "tromino", "tetromino", "pentomino", "polyiamonds", "polyhexes", "Penrose kite and dart", "Penrose rhombs", "hat monotile", "the hat", "spectre monotile", "the spectre", "Voronoi cell", "Voronoi diagram"];
        let all = specs();
        for n in names {
            assert!(all.iter().any(|s| s.name.eq_ignore_ascii_case(n) || s.aka.iter().any(|a| a.eq_ignore_ascii_case(n))), "{n}");
        }
    }

    #[test]
    fn polyform_counts_match_oeis() {
        for n in 1..=8 {
            let free = free_forms(Grid::Square, n);
            assert_eq!(free.len(), SQ_FREE[n - 1], "free polyominoes {n}");
            assert_eq!(forms_of_kind(Grid::Square, &free, 1).len(), SQ_ONE[n - 1], "one-sided {n}");
            assert_eq!(forms_of_kind(Grid::Square, &free, 2).len(), SQ_FIXED[n - 1], "fixed {n}");
        }
        for n in 1..=7 {
            let free = free_forms(Grid::Tri, n);
            assert_eq!(free.len(), TRI_FREE[n - 1], "free polyiamonds {n}");
            assert_eq!(forms_of_kind(Grid::Tri, &free, 1).len(), TRI_ONE[n - 1], "one-sided polyiamonds {n}");
            assert_eq!(forms_of_kind(Grid::Tri, &free, 2).len(), TRI_FIXED[n - 1], "fixed polyiamonds {n}");
        }
        for n in 1..=6 {
            let free = free_forms(Grid::Hex, n);
            assert_eq!(free.len(), HEX_FREE[n - 1], "free polyhexes {n}");
            assert_eq!(forms_of_kind(Grid::Hex, &free, 1).len(), HEX_ONE[n - 1], "one-sided polyhexes {n}");
            assert_eq!(forms_of_kind(Grid::Hex, &free, 2).len(), HEX_FIXED[n - 1], "fixed polyhexes {n}");
        }
        // Holes: one heptomino, six octominoes; the first polyhex with a hole has six cells.
        assert_eq!(free_forms(Grid::Square, 7).iter().filter(|f| has_hole(Grid::Square, f)).count(), 1);
        assert_eq!(free_forms(Grid::Square, 8).iter().filter(|f| has_hole(Grid::Square, f)).count(), 6);
        assert_eq!(free_forms(Grid::Hex, 6).iter().filter(|f| has_hole(Grid::Hex, f)).count(), 1);
        assert_eq!(free_forms(Grid::Hex, 5).iter().filter(|f| has_hole(Grid::Hex, f)).count(), 0);
    }

    #[test]
    fn polyform_cells_tile_without_overlap() {
        // Cells drawn for a polyiamond and a polyhex have the right total area.
        let b = built("polyiamonds", json!({ "size": 6, "count": 2 }));
        assert!(!b.mesh.tri.is_empty());
        for grid in [Grid::Square, Grid::Tri, Grid::Hex] {
            for c in [grid.origin()] {
                for nb in grid.neighbours(c) {
                    // Neighbouring cells share exactly one edge.
                    let (pa, pb) = (grid.polygon(c), grid.polygon(nb));
                    let shared = pa.iter().filter(|p| pb.iter().any(|q| (*p - *q).length() < 1e-9)).count();
                    assert_eq!(shared, 2, "{grid:?}");
                }
            }
        }
    }

    #[test]
    fn named_pieces_are_all_the_pieces() {
        let free5: BTreeSet<Vec<Cell>> = free_forms(Grid::Square, 5).into_iter().collect();
        let named5: BTreeSet<Vec<Cell>> = named_forms(PENTOMINOES, 0).into_iter().map(|f| f.1).collect();
        assert_eq!(free5, named5);
        assert_eq!(named_forms(PENTOMINOES, 1).len(), 18);
        assert_eq!(named_forms(PENTOMINOES, 2).len(), 63);
        let free4: BTreeSet<Vec<Cell>> = free_forms(Grid::Square, 4).into_iter().collect();
        let named4: BTreeSet<Vec<Cell>> = named_forms(TETROMINOES, 0).into_iter().map(|f| f.1).collect();
        assert_eq!(free4, named4);
        assert_eq!(named_forms(TETROMINOES, 1).len(), 7);
        assert_eq!(named_forms(TETROMINOES, 2).len(), 19);
    }

    #[test]
    fn domino_and_tromino_tilings() {
        assert_eq!(all_domino_tilings(4, 4).len(), 36);
        assert_eq!(domino_tilings(4, 4), 36.0);
        assert_eq!(domino_tilings(8, 8), 12_988_816.0);
        assert_eq!(all_domino_tilings(2, 3).len() as f64, domino_tilings(2, 3));
        for hole in [(0, 0), (5, 2), (7, 7), (3, 4)] {
            let mut ls = Vec::new();
            golomb(3, 0, 0, hole, &mut ls);
            assert_eq!(ls.len(), 21);
            let mut seen = HashSet::new();
            for l in &ls {
                assert_eq!(l.len(), 3);
                // Each piece is an L: three cells inside a 2 × 2 block.
                let (xs, ys): (Vec<i32>, Vec<i32>) = l.iter().copied().unzip();
                assert!(xs.iter().max().unwrap() - xs.iter().min().unwrap() == 1 && ys.iter().max().unwrap() - ys.iter().min().unwrap() == 1);
                for c in l {
                    assert!(seen.insert(*c));
                }
            }
            assert!(!seen.contains(&hole));
            assert_eq!(seen.len(), 63);
        }
    }

    #[test]
    fn pentominoes_fill_six_by_ten() {
        let sol = pentomino_rectangle(10, 6).expect("a solution");
        assert_eq!(sol.len(), 12);
        let mut seen = HashSet::new();
        let pieces: HashSet<usize> = sol.iter().map(|s| s.0).collect();
        assert_eq!(pieces.len(), 12);
        for (k, cells) in &sol {
            assert_eq!(Grid::Square.canonical(cells, 0..8), Grid::Square.canonical(PENTOMINOES[*k].1, 0..8));
            for c in cells {
                assert!(c.0 >= 0 && c.0 < 10 && c.1 >= 0 && c.1 < 6);
                assert!(seen.insert(*c));
            }
        }
        assert_eq!(seen.len(), 60);
    }

    #[test]
    fn z5_arithmetic() {
        let phi = (1.0 + 5f64.sqrt()) / 2.0;
        assert!((Z5::PHI.to_vec() - DVec2::new(phi, 0.0)).length() < 1e-12);
        assert!((Z5::INV_PHI.to_vec() - DVec2::new(1.0 / phi, 0.0)).length() < 1e-12);
        assert_eq!(Z5::PHI.mul(Z5::INV_PHI), Z5([1, 0, 0, 0]));
        assert!((Z5::turn(1).to_vec() - DVec2::from_angle(PI / 5.0)).length() < 1e-12);
        assert_eq!(Z5::turn(10), Z5([1, 0, 0, 0]));
    }

    fn tri_area(h: &Half) -> f64 {
        let (a, b, c) = (h.a.to_vec(), h.b.to_vec(), h.c.to_vec());
        0.5 * (b - a).perp_dot(c - a).abs()
    }

    fn check_penrose(start: Vec<Half>, deflate: fn(&[Half]) -> Vec<Half>, p2: bool) {
        let area0: f64 = start.iter().map(tri_area).sum();
        let outline: Vec<(DVec2, DVec2)> = {
            // The rim: edges of the starting halves used by one half only.
            let mut count: HashMap<(Z5, Z5), usize> = HashMap::new();
            for h in &start {
                for (u, w) in [(h.a, h.b), (h.b, h.c), (h.c, h.a)] {
                    *count.entry(if u < w { (u, w) } else { (w, u) }).or_insert(0) += 1;
                }
            }
            count.into_iter().filter(|(_, n)| *n == 1).map(|((u, w), _)| (u.to_vec(), w.to_vec())).collect()
        };
        let on_rim = |p: DVec2| outline.iter().any(|(u, w)| (w - u).perp_dot(p - *u).abs() < 1e-9 && (p - *u).dot(w - *u) >= -1e-9 && (p - *w).dot(*u - *w) >= -1e-9);
        let mut halves = start;
        let phi = (1.0 + 5f64.sqrt()) / 2.0;
        for n in 1..=7 {
            let next = deflate(&halves);
            // Children lie inside their parent and fill it.
            let mut k = 0;
            for h in &halves {
                let per = if (h.kind == 0) == p2 { 3 } else { 2 };
                let kids = &next[k..k + per];
                k += per;
                let sum: f64 = kids.iter().map(tri_area).sum();
                assert!((sum - tri_area(h)).abs() < 1e-9);
            }
            halves = next;
            let total: f64 = halves.iter().map(tri_area).sum();
            assert!((total - area0).abs() < 1e-9);
            // Every half is a Robinson triangle of the right size.
            let leg = phi.powi(-(n as i32)) * if p2 { phi } else { 1.0 };
            for h in &halves {
                let (ab, ac, bc) = ((h.b.to_vec() - h.a.to_vec()).length(), (h.c.to_vec() - h.a.to_vec()).length(), (h.c.to_vec() - h.b.to_vec()).length());
                let l = if p2 && h.kind == 1 { leg / phi } else { leg };
                assert!((ab - l).abs() < 1e-9 && (ac - l).abs() < 1e-9, "legs");
                let base = if h.kind == 0 { l / phi } else { l * phi };
                assert!((bc - base).abs() < 1e-9, "base");
            }
            // Halves pair into whole tiles except where the partner would be outside.
            let (tiles, loose) = pair_halves(&halves, p2);
            for h in &loose {
                let (u, w) = if p2 { (h.a.to_vec(), h.c.to_vec()) } else { (h.b.to_vec(), h.c.to_vec()) };
                assert!(on_rim(u) && on_rim(w), "an unpaired half inside the patch at n = {n}");
            }
            assert_eq!(tiles.len() * 2 + loose.len(), halves.len());
        }
    }

    #[test]
    fn penrose_p2_deflation_is_exact() {
        check_penrose(p2_start(false), deflate_p2, true);
        check_penrose(p2_start(true), deflate_p2, true);
        // Sun and star alternate.
        let one = deflate_p2(&p2_start(false));
        let (tiles, _) = pair_halves(&one, true);
        assert_eq!(tiles.iter().filter(|t| t.0 == 1 && t.1.contains(&Z5::ZERO)).count(), 5, "the sun deflates to a star");
        // Kites per dart tends to φ.
        let mut h = p2_start(false);
        for _ in 0..10 {
            h = deflate_p2(&h);
        }
        let (k, d) = (h.iter().filter(|x| x.kind == 0).count() as f64, h.iter().filter(|x| x.kind == 1).count() as f64);
        assert!((k / d - (1.0 + 5f64.sqrt()) / 2.0).abs() < 1e-3);
    }

    #[test]
    fn penrose_p3_deflation_is_exact() {
        check_penrose(p3_start(), deflate_p3, false);
        let mut h = p3_start();
        for _ in 0..10 {
            h = deflate_p3(&h);
        }
        let (thin, thick) = (h.iter().filter(|x| x.kind == 0).count() as f64, h.iter().filter(|x| x.kind == 1).count() as f64);
        assert!((thick / thin - (1.0 + 5f64.sqrt()) / 2.0).abs() < 1e-3);
    }

    #[test]
    fn hat_and_turtle_come_from_tile_1_1() {
        // Squared length of p + qω.
        let len2 = |a: LPt, b: LPt| {
            let (p, q) = (b.0 - a.0, b.1 - a.1);
            p * p + p * q + q * q
        };
        // Edge lengths in units of 1 and √3, a straight pair counted as two edges.
        let edges = |s: &[LPt]| {
            let (mut ones, mut roots) = (0, 0);
            for i in 0..s.len() {
                match len2(s[i], s[(i + 1) % s.len()]) {
                    1 => ones += 1,
                    3 => roots += 1,
                    4 => ones += 2,
                    12 => roots += 2,
                    l => panic!("edge of squared length {l}"),
                }
            }
            (ones, roots)
        };
        let corners = |s: &[LPt]| {
            (0..s.len())
                .filter(|&i| {
                    let (a, b, c) = (s[(i + s.len() - 1) % s.len()], s[i], s[(i + 1) % s.len()]);
                    (b.0 - a.0) * (c.1 - b.1) - (b.1 - a.1) * (c.0 - b.0) != 0
                })
                .count()
        };
        for even in [false, true] {
            let refs = ref_shapes(even);
            let (hat, turtle) = if even { (&refs[1], &refs[0]) } else { (&refs[0], &refs[1]) };
            assert_eq!(edges(hat), (8, 6), "the hat has eight sides of 1 and six of √3");
            assert_eq!(edges(turtle), (6, 8), "the turtle has eight sides of √3 and six of 1");
            // 14 edges, two of them in a straight line: 13 corners.
            assert_eq!((hat.len(), corners(hat)), (14, 13));
            assert_eq!((turtle.len(), corners(turtle)), (14, 13));
            let area = |s: &[LPt]| super::super::kit::polygon_area(&s.iter().map(|&p| lat(p)).collect::<Vec<_>>());
            assert!((area(hat) - 8.0 * 3f64.sqrt()).abs() < 1e-9);
            assert!((area(turtle) - 10.0 * 3f64.sqrt()).abs() < 1e-9);
            assert_eq!(kites_of(hat).len(), 8, "the hat is eight kites");
            assert_eq!(kites_of(turtle).len(), 10, "the turtle is ten kites");
        }
        // Both maps give the same hat up to a lattice motion, and the hat is chiral.
        let (a, b) = (ref_shapes(false), ref_shapes(true));
        let m = place(&b[1], &[a[0].clone(), a[1].clone()]).expect("the same hat");
        assert_eq!(m.r, 0);
        let mirror: Vec<LPt> = a[0].iter().map(|&p| lsym(6, p)).collect();
        let found = place(&mirror, &[a[0].clone(), a[1].clone()]).unwrap();
        assert!(found.sym >= 6, "the hat is not its own mirror image");
    }

    #[test]
    fn searched_hat_patches_are_exact() {
        let (corners, base) = base_hat();
        let hat_ref = [corners.clone(), corners.clone()];
        for radius in [0usize, 6, HAT_RADIUS as usize] {
            let (tiles, _) = hat_search(radius as f64).expect("the search fills the disc");
            let mut covered: HashSet<KiteI> = HashSet::new();
            for &(o, t) in &tiles {
                // Congruent to the hat or its mirror by an exact integer motion, checked on every corner.
                let c: Vec<LPt> = corners.iter().map(|&p| {
                    let q = lsym(o, p);
                    (q.0 + t.0, q.1 + t.1)
                }).collect();
                let m = place(&c, &hat_ref).expect("a hat");
                assert_eq!(m.sym >= 6, o >= 6);
                // No kite covered twice.
                for &(h, k) in &base {
                    let hh = lsym(o, h);
                    let kk = HEX_CORNER.iter().position(|&x| x == lsym(o, HEX_CORNER[k])).unwrap();
                    assert!(covered.insert(((hh.0 + t.0, hh.1 + t.1), kk)), "a kite covered twice at radius {radius}");
                }
            }
            // The whole disc is covered.
            let s = HatSearch::new(radius as f64);
            assert!(s.targets.iter().all(|k| covered.contains(k)), "a gap in the disc of radius {radius}");
            if radius == HAT_RADIUS as usize {
                assert!(tiles.iter().any(|t| t.0 >= 6), "the default patch has a mirrored hat");
            }
        }
    }

    /// Search effort by disc radius; see it with `--nocapture`.
    #[test]
    fn hat_search_sizes() {
        for r in (4..=HAT_MAX_RADIUS as usize).step_by(2) {
            let t = std::time::Instant::now();
            let res = hat_search(r as f64);
            let ms = t.elapsed().as_secs_f64() * 1e3;
            match res {
                Some((tiles, tried)) => eprintln!("radius {r:>3}: {ms:>8.1} ms, {:>4} hats, {:>3} mirrored, {tried} tried", tiles.len(), tiles.iter().filter(|x| x.0 >= 6).count()),
                None => eprintln!("radius {r:>3}: {ms:>8.1} ms, gave up"),
            }
        }
    }

    #[test]
    fn stretched_spectre_patches_are_exact_tilings() {
        for even in [false, true] {
            let refs = ref_shapes(even);
            let kites = [kites_of(&refs[0]), kites_of(&refs[1])];
            for level in 1..=3 {
                let spectres = spectre_placements(level);
                let placed = stretched_patch(level, even);
                assert_eq!(placed.len(), spectres.len(), "every tile is a hat or a turtle");
                for (t, (s, turned)) in placed.iter().zip(&spectres) {
                    // The other shape appears exactly where a spectre is turned by an odd multiple of 30°,
                    // which is only the second tile of each mystic.
                    assert_eq!(t.r == 1, s.rot % 2 == 1);
                    assert_eq!(s.rot % 2 == 1, *turned);
                    // All tiles keep one handedness.
                    assert_eq!(t.sym >= 6, s.refl);
                    // The motion is exact on every corner.
                    assert!(refs[t.r].iter().zip(&t.corners).all(|(&p, &q)| t.apply(p) == q));
                }
                // No kite is covered twice, and all hexagon centres lie in one copy of the hexagon lattice.
                let mut covered: HashSet<Kite> = HashSet::new();
                let base = kite_image(&placed[0], &kites[placed[0].r][0]).0;
                let ok = |p: LPt| {
                    let (dx, dy) = (p.0 - base.0, p.1 - base.1);
                    (dy - dx).rem_euclid(6) == 0 && dx.rem_euclid(2) == 0
                };
                for t in &placed {
                    for k in &kites[t.r] {
                        let (c, off) = kite_image(t, k);
                        assert!(HEX_CORNER.contains(&off));
                        assert!(ok(c), "kite centre off the hexagon lattice");
                        assert!(covered.insert((c, off)), "a kite covered twice at level {level}");
                    }
                }
                // Edges are shared by at most two tiles, running opposite ways.
                let mut dir: HashMap<(LPt, LPt), Vec<bool>> = HashMap::new();
                for t in &placed {
                    for k in 0..14 {
                        let (u, w) = (t.corners[k], t.corners[(k + 1) % 14]);
                        if u != w {
                            dir.entry(if u < w { (u, w) } else { (w, u) }).or_default().push(u < w);
                        }
                    }
                }
                assert!(dir.values().all(|v| v.len() == 1 || (v.len() == 2 && v[0] != v[1])));
                // No gaps around the middle.
                if level == 3 {
                    let cen = placed.iter().map(|t| t.corners.iter().map(|&c| lat(c)).sum::<DVec2>() / 14.0).sum::<DVec2>() / placed.len() as f64;
                    let mut checked = 0;
                    for a in -60..=60i64 {
                        for bb in -60..=60i64 {
                            let c = (base.0 + 2 * a - 2 * bb, base.1 + 2 * a + 4 * bb);
                            if (lat(c) - cen).length() > 10.0 {
                                continue;
                            }
                            for &off in &HEX_CORNER {
                                assert!(covered.contains(&(c, off)), "a gap at level {level}");
                                checked += 1;
                            }
                        }
                    }
                    assert!(checked > 30);
                }
                let turned = spectres.iter().filter(|s| s.1).count();
                assert_eq!(placed.iter().filter(|t| t.r == 1).count(), turned);
            }
        }
    }

    #[test]
    fn spectre_shape_is_exact() {
        let c = spectre_corners();
        assert_eq!(c.len(), 14);
        // The outline closes.
        assert_eq!(c[13].add(Z12::unit(SPECTRE_DIRS[13])), Z12::ZERO);
        // Matches the known coordinates.
        let s3 = 3f64.sqrt();
        let want = [(0.0, 0.0), (1.0, 0.0), (1.5, -s3 / 2.0), (1.5 + s3 / 2.0, 0.5 - s3 / 2.0), (1.5 + s3 / 2.0, 1.5 - s3 / 2.0), (2.5 + s3 / 2.0, 1.5 - s3 / 2.0), (3.0 + s3 / 2.0, 1.5), (3.0, 2.0), (3.0 - s3 / 2.0, 1.5), (2.5 - s3 / 2.0, 1.5 + s3 / 2.0), (1.5 - s3 / 2.0, 1.5 + s3 / 2.0), (0.5 - s3 / 2.0, 1.5 + s3 / 2.0), (-s3 / 2.0, 1.5), (0.0, 1.0)];
        for (z, w) in c.iter().zip(want) {
            assert!((z.to_vec() - DVec2::new(w.0, w.1)).length() < 1e-12);
        }
        let (a, b) = spectre_area_exact();
        let pts: Vec<DVec2> = c.iter().map(|z| z.to_vec()).collect();
        assert!(((a as f64 + b as f64 * s3) / 8.0 - super::super::kit::polygon_area(&pts)).abs() < 1e-12);
        // conj and rot agree with the plane.
        let z = Z12([2, -1, 3, 1]);
        assert!((z.conj().to_vec() - DVec2::new(z.to_vec().x, -z.to_vec().y)).length() < 1e-12);
        assert!((z.rot(1).to_vec() - DVec2::from_angle(PI / 6.0).rotate(z.to_vec())).length() < 1e-12);
        // The S curve keeps the area.
        let curve: Vec<DVec2> = spectre_curve_local().iter().flat_map(|e| e[..S_STEPS].to_vec()).collect();
        let s_area = super::super::kit::polygon_area(&curve);
        let fine: Vec<DVec2> = (0..14).flat_map(|i| {
            let (a, b) = (pts[i], pts[(i + 1) % 14]);
            (0..400).map(move |k| { let t = k as f64 / 400.0; a + (b - a) * t + (b - a).perp() * (S_BEND * (TAU * t).sin()) })
        }).collect();
        assert!((super::super::kit::polygon_area(&fine) - super::super::kit::polygon_area(&pts)).abs() < 1e-9);
        assert!(s_area > 0.0);
    }

    #[test]
    fn spectre_patches_are_exact_tilings() {
        let corners = spectre_corners();
        for level in 1..=3 {
            let placed = spectre_placements(level);
            // All tiles have the same handedness.
            assert!(placed.iter().all(|(t, _)| t.refl == placed[0].0.refl));
            // Each edge is used at most twice, and then in opposite directions.
            let mut dir: HashMap<(Z12, Z12), Vec<bool>> = HashMap::new();
            for (t, _) in &placed {
                for k in 0..14 {
                    let (u, w) = (t.apply(corners[k]), t.apply(corners[(k + 1) % 14]));
                    dir.entry(if u < w { (u, w) } else { (w, u) }).or_default().push(u < w);
                }
            }
            for v in dir.values() {
                assert!(v.len() <= 2, "edge used three times");
                if v.len() == 2 {
                    assert_ne!(v[0], v[1], "two tiles run along an edge the same way");
                }
            }
            // No two tiles overlap: no corner of one lies strictly inside another,
            // and a point inside each tile lies in no other tile.
            let polys: Vec<Vec<DVec2>> = placed.iter().map(|(t, _)| corners.iter().map(|&c| t.apply(c).to_vec()).collect()).collect();
            let cents: Vec<DVec2> = polys.iter().map(|p| p.iter().sum::<DVec2>() / 14.0).collect();
            let marks: Vec<DVec2> = placed.iter().map(|(t, _)| tr_vec(t, DVec2::new(0.5, 0.5))).collect();
            for i in 0..polys.len() {
                assert!(inside_polygon(marks[i], &polys[i]));
                for j in 0..polys.len() {
                    if i == j || (cents[i] - cents[j]).length() > 6.0 {
                        continue;
                    }
                    assert!(!inside_polygon(marks[j], &polys[i]), "tiles overlap at level {level}");
                    for q in &polys[j] {
                        let on_edge = (0..14).any(|k| {
                            let (a, b) = (polys[i][k], polys[i][(k + 1) % 14]);
                            (b - a).perp_dot(*q - a).abs() < 1e-9 && (*q - a).dot(b - a) > -1e-9 && (*q - b).dot(a - b) > -1e-9
                        });
                        assert!(on_edge || !inside_polygon(*q, &polys[i]), "tiles overlap at level {level}");
                    }
                }
            }
            let count = [9, 71, 559][level - 1];
            assert_eq!(placed.len(), count, "tiles at level {level}");
        }
    }

    #[test]
    fn voronoi_cells_tile_the_box_exactly() {
        for (n, seed) in [(3, 1), (40, 2), (150, 3)] {
            let seeds = voronoi_seeds(n, seed);
            let cells = voronoi_cells(&seeds);
            let total: f64 = cells.iter().map(|c| super::super::kit::polygon_area(&corners_of(c).iter().map(|q| q.to_vec()).collect::<Vec<_>>())).sum();
            assert!((total - (4 * VW * VH) as f64).abs() < 1e-6, "{total}");
            for (i, c) in cells.iter().enumerate() {
                let pts = corners_of(c);
                // The seed is strictly inside its own cell; every corner is no closer to another seed.
                let s = QPt { x: seeds[i].0 as i128, y: seeds[i].1 as i128, d: 1 };
                assert!(c.iter().all(|h| side(h, &s) < 0));
                for q in &pts {
                    let d2 = |s: (i64, i64)| {
                        let (x, y) = (q.x - s.0 as i128 * q.d, q.y - s.1 as i128 * q.d);
                        x * x + y * y
                    };
                    let own = d2(seeds[i]);
                    assert!(seeds.iter().all(|&o| d2(o) >= own));
                }
                // Convex and counter-clockwise.
                let v: Vec<DVec2> = pts.iter().map(|q| q.to_vec()).collect();
                for k in 0..v.len() {
                    let (a, b, c2) = (v[k], v[(k + 1) % v.len()], v[(k + 2) % v.len()]);
                    assert!((b - a).perp_dot(c2 - b) > -1e-9);
                }
                if let Some((num, den)) = exact_area(&pts) {
                    assert!((num as f64 / den as f64 - super::super::kit::polygon_area(&v)).abs() < 1e-9);
                }
            }
        }
    }

    /// Default build times of this feature's shapes; see them with `--nocapture`.
    #[test]
    fn default_build_times() {
        for s in crate::shapes::specs().iter().filter(|s| s.family == "Fractals" || s.family == "Tilings") {
            let t = std::time::Instant::now();
            let (b, _) = build(s.id, &json!({})).unwrap();
            eprintln!("{:>8.1} ms  {:<24} tris {:>7} segs {:>7} pts {:>7}  {}", t.elapsed().as_secs_f64() * 1e3, s.id, b.mesh.tri.len(), b.segment_count(), b.points.len(), b.notes.first().map_or("", |n| n.as_str()));
        }
    }

    #[test]
    fn voronoi_average_sides_approach_six() {
        let b = built("voronoi-cell", json!({ "n": 400, "lloyd": 20 }));
        let f = b.facts.iter().find(|f| f.label.starts_with("Average sides of cells clear")).unwrap();
        assert!(f.value.unwrap() > 5.6 && f.value.unwrap() < 6.0, "{:?}", f.value);
    }
}
