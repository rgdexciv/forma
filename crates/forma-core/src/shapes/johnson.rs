//! The 92 Johnson solids: convex polyhedra with regular faces that are not uniform.
//!
//! Every solid starts as an exact vertex set: caps (pyramids, cupolae, the
//! pentagonal rotunda) on regular rings, with a prism or an antiprism between
//! two caps; pyramids and cupolae glued onto faces of prisms, Platonic and
//! Archimedean solids; vertices or cupolae cut from the icosahedron and the
//! rhombicosidodecahedron, or cupolae turned a tenth of a turn. The elementary
//! solids J84–J92 come from closed forms or from a Gauss–Newton solve of their
//! edge equations. Faces are then read off the convex hull, coplanar triangles
//! merged into one face, so every face is exactly the polygon the vertices make.

use super::kit::{newell, plane_basis, Polyhedron};
use super::{Built, Fact, Kind, Param, Spec, P};
use glam::{DQuat, DVec3};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::f64::consts::{FRAC_1_SQRT_2, PI, TAU};

const PHI: f64 = 1.618_033_988_749_895;

// ------------------------------------------------------------------ the list

struct J {
    id: &'static str,
    name: &'static str,
    aka: &'static [&'static str],
    about: &'static str,
    how: &'static str,
}

const fn j(id: &'static str, name: &'static str, aka: &'static [&'static str], about: &'static str, how: &'static str) -> J {
    J { id, name, aka, about, how }
}

const JS: [J; 92] = [
    j("j1-square-pyramid", "square pyramid", &["J1", "equilateral square pyramid"], "Four equilateral triangles rising from a square to a point.", "Pyramid"),
    j("j2-pentagonal-pyramid", "pentagonal pyramid", &["J2"], "Five equilateral triangles rising from a regular pentagon to a point; a cap cut from the icosahedron.", "Pyramid"),
    j("j3-triangular-cupola", "triangular cupola", &["J3"], "A triangle above a hexagon, joined by three squares and three triangles; half of a cuboctahedron.", "Cupola"),
    j("j4-square-cupola", "square cupola", &["J4"], "A square above an octagon, joined by four squares and four triangles; a cap cut from the rhombicuboctahedron.", "Cupola"),
    j("j5-pentagonal-cupola", "pentagonal cupola", &["J5"], "A pentagon above a decagon, joined by five squares and five triangles; a cap cut from the rhombicosidodecahedron.", "Cupola"),
    j("j6-pentagonal-rotunda", "pentagonal rotunda", &["J6"], "Half of an icosidodecahedron, cut through its decagonal waist.", "Rotunda"),
    j("j7-elongated-triangular-pyramid", "elongated triangular pyramid", &["J7"], "A regular tetrahedron standing on a triangular prism.", "Elongated pyramid: a pyramid on a prism"),
    j("j8-elongated-square-pyramid", "elongated square pyramid", &["J8"], "A square pyramid standing on a cube.", "Elongated pyramid: a pyramid on a prism"),
    j("j9-elongated-pentagonal-pyramid", "elongated pentagonal pyramid", &["J9"], "A pentagonal pyramid standing on a pentagonal prism.", "Elongated pyramid: a pyramid on a prism"),
    j("j10-gyroelongated-square-pyramid", "gyroelongated square pyramid", &["J10"], "A square pyramid standing on a square antiprism.", "Gyroelongated pyramid: a pyramid on an antiprism"),
    j("j11-gyroelongated-pentagonal-pyramid", "gyroelongated pentagonal pyramid", &["J11", "diminished icosahedron"], "A pentagonal pyramid standing on a pentagonal antiprism: an icosahedron with one vertex cut away.", "Gyroelongated pyramid: a pyramid on an antiprism"),
    j("j12-triangular-bipyramid", "triangular bipyramid", &["J12", "triangular dipyramid"], "Two regular tetrahedra glued face to face.", "Bipyramid"),
    j("j13-pentagonal-bipyramid", "pentagonal bipyramid", &["J13", "pentagonal dipyramid"], "Two pentagonal pyramids glued base to base.", "Bipyramid"),
    j("j14-elongated-triangular-bipyramid", "elongated triangular bipyramid", &["J14", "elongated triangular dipyramid"], "A tetrahedron on each end of a triangular prism.", "Elongated bipyramid"),
    j("j15-elongated-square-bipyramid", "elongated square bipyramid", &["J15", "elongated square dipyramid", "elongated octahedron"], "A square pyramid on each end of a cube.", "Elongated bipyramid"),
    j("j16-elongated-pentagonal-bipyramid", "elongated pentagonal bipyramid", &["J16", "elongated pentagonal dipyramid"], "A pentagonal pyramid on each end of a pentagonal prism.", "Elongated bipyramid"),
    j("j17-gyroelongated-square-bipyramid", "gyroelongated square bipyramid", &["J17", "gyroelongated square dipyramid"], "A square pyramid on each end of a square antiprism.", "Gyroelongated bipyramid"),
    j("j18-elongated-triangular-cupola", "elongated triangular cupola", &["J18"], "A triangular cupola standing on a hexagonal prism.", "Elongated cupola"),
    j("j19-elongated-square-cupola", "elongated square cupola", &["J19"], "A square cupola standing on an octagonal prism.", "Elongated cupola"),
    j("j20-elongated-pentagonal-cupola", "elongated pentagonal cupola", &["J20"], "A pentagonal cupola standing on a decagonal prism.", "Elongated cupola"),
    j("j21-elongated-pentagonal-rotunda", "elongated pentagonal rotunda", &["J21"], "A pentagonal rotunda standing on a decagonal prism.", "Elongated rotunda"),
    j("j22-gyroelongated-triangular-cupola", "gyroelongated triangular cupola", &["J22"], "A triangular cupola standing on a hexagonal antiprism.", "Gyroelongated cupola"),
    j("j23-gyroelongated-square-cupola", "gyroelongated square cupola", &["J23"], "A square cupola standing on an octagonal antiprism.", "Gyroelongated cupola"),
    j("j24-gyroelongated-pentagonal-cupola", "gyroelongated pentagonal cupola", &["J24"], "A pentagonal cupola standing on a decagonal antiprism.", "Gyroelongated cupola"),
    j("j25-gyroelongated-pentagonal-rotunda", "gyroelongated pentagonal rotunda", &["J25"], "A pentagonal rotunda standing on a decagonal antiprism.", "Gyroelongated rotunda"),
    j("j26-gyrobifastigium", "gyrobifastigium", &["J26", "digonal gyrobicupola"], "Two triangular prisms glued on a square face, one turned a quarter turn against the other.", "Gyrobicupola of two digonal cupolae"),
    j("j27-triangular-orthobicupola", "triangular orthobicupola", &["J27", "anticuboctahedron"], "Two triangular cupolae glued base to base as mirror images, so triangles meet triangles and squares meet squares.", "Orthobicupola"),
    j("j28-square-orthobicupola", "square orthobicupola", &["J28"], "Two square cupolae glued base to base as mirror images.", "Orthobicupola"),
    j("j29-square-gyrobicupola", "square gyrobicupola", &["J29"], "Two square cupolae glued base to base, one turned an eighth of a turn so triangles meet squares.", "Gyrobicupola"),
    j("j30-pentagonal-orthobicupola", "pentagonal orthobicupola", &["J30"], "Two pentagonal cupolae glued base to base as mirror images.", "Orthobicupola"),
    j("j31-pentagonal-gyrobicupola", "pentagonal gyrobicupola", &["J31"], "Two pentagonal cupolae glued base to base, one turned a tenth of a turn so triangles meet squares.", "Gyrobicupola"),
    j("j32-pentagonal-orthocupolarotunda", "pentagonal orthocupolarotunda", &["J32"], "A pentagonal cupola and a pentagonal rotunda glued base to base with their top pentagons lined up.", "Orthocupolarotunda"),
    j("j33-pentagonal-gyrocupolarotunda", "pentagonal gyrocupolarotunda", &["J33"], "A pentagonal cupola and a pentagonal rotunda glued base to base, the cupola turned a tenth of a turn from the lined-up position.", "Gyrocupolarotunda"),
    j("j34-pentagonal-orthobirotunda", "pentagonal orthobirotunda", &["J34"], "Two pentagonal rotundae glued base to base as mirror images: an icosidodecahedron with one half turned.", "Orthobirotunda"),
    j("j35-elongated-triangular-orthobicupola", "elongated triangular orthobicupola", &["J35"], "A triangular cupola on each end of a hexagonal prism, the two lined up as mirror images.", "Elongated orthobicupola"),
    j("j36-elongated-triangular-gyrobicupola", "elongated triangular gyrobicupola", &["J36"], "A triangular cupola on each end of a hexagonal prism, one turned a sixth of a turn.", "Elongated gyrobicupola"),
    j("j37-elongated-square-gyrobicupola", "elongated square gyrobicupola", &["J37", "pseudo-rhombicuboctahedron", "pseudorhombicuboctahedron", "Miller's solid"], "A square cupola on each end of an octagonal prism, one turned an eighth of a turn: a rhombicuboctahedron with one cap twisted.", "Elongated gyrobicupola"),
    j("j38-elongated-pentagonal-orthobicupola", "elongated pentagonal orthobicupola", &["J38"], "A pentagonal cupola on each end of a decagonal prism, the two lined up as mirror images.", "Elongated orthobicupola"),
    j("j39-elongated-pentagonal-gyrobicupola", "elongated pentagonal gyrobicupola", &["J39"], "A pentagonal cupola on each end of a decagonal prism, one turned a tenth of a turn.", "Elongated gyrobicupola"),
    j("j40-elongated-pentagonal-orthocupolarotunda", "elongated pentagonal orthocupolarotunda", &["J40"], "A pentagonal cupola and a pentagonal rotunda on the ends of a decagonal prism, their top pentagons lined up.", "Elongated orthocupolarotunda"),
    j("j41-elongated-pentagonal-gyrocupolarotunda", "elongated pentagonal gyrocupolarotunda", &["J41"], "A pentagonal cupola and a pentagonal rotunda on the ends of a decagonal prism, the cupola turned a tenth of a turn from lined up.", "Elongated gyrocupolarotunda"),
    j("j42-elongated-pentagonal-orthobirotunda", "elongated pentagonal orthobirotunda", &["J42"], "A pentagonal rotunda on each end of a decagonal prism, the two lined up as mirror images.", "Elongated orthobirotunda"),
    j("j43-elongated-pentagonal-gyrobirotunda", "elongated pentagonal gyrobirotunda", &["J43"], "A pentagonal rotunda on each end of a decagonal prism, one turned a tenth of a turn.", "Elongated gyrobirotunda"),
    j("j44-gyroelongated-triangular-bicupola", "gyroelongated triangular bicupola", &["J44"], "A triangular cupola on each end of a hexagonal antiprism; it comes in left- and right-handed forms.", "Gyroelongated bicupola"),
    j("j45-gyroelongated-square-bicupola", "gyroelongated square bicupola", &["J45"], "A square cupola on each end of an octagonal antiprism; it comes in left- and right-handed forms.", "Gyroelongated bicupola"),
    j("j46-gyroelongated-pentagonal-bicupola", "gyroelongated pentagonal bicupola", &["J46"], "A pentagonal cupola on each end of a decagonal antiprism; it comes in left- and right-handed forms.", "Gyroelongated bicupola"),
    j("j47-gyroelongated-pentagonal-cupolarotunda", "gyroelongated pentagonal cupolarotunda", &["J47"], "A pentagonal cupola and a pentagonal rotunda on the ends of a decagonal antiprism; it comes in left- and right-handed forms.", "Gyroelongated cupolarotunda"),
    j("j48-gyroelongated-pentagonal-birotunda", "gyroelongated pentagonal birotunda", &["J48"], "A pentagonal rotunda on each end of a decagonal antiprism; it comes in left- and right-handed forms.", "Gyroelongated birotunda"),
    j("j49-augmented-triangular-prism", "augmented triangular prism", &["J49"], "A square pyramid on one square face of a triangular prism.", "Augmented prism"),
    j("j50-biaugmented-triangular-prism", "biaugmented triangular prism", &["J50"], "Square pyramids on two square faces of a triangular prism.", "Augmented prism"),
    j("j51-triaugmented-triangular-prism", "triaugmented triangular prism", &["J51", "tricapped trigonal prism"], "Square pyramids on all three square faces of a triangular prism.", "Augmented prism"),
    j("j52-augmented-pentagonal-prism", "augmented pentagonal prism", &["J52"], "A square pyramid on one square face of a pentagonal prism.", "Augmented prism"),
    j("j53-biaugmented-pentagonal-prism", "biaugmented pentagonal prism", &["J53"], "Square pyramids on two non-adjacent square faces of a pentagonal prism.", "Augmented prism"),
    j("j54-augmented-hexagonal-prism", "augmented hexagonal prism", &["J54"], "A square pyramid on one square face of a hexagonal prism.", "Augmented prism"),
    j("j55-parabiaugmented-hexagonal-prism", "parabiaugmented hexagonal prism", &["J55"], "Square pyramids on two opposite square faces of a hexagonal prism.", "Augmented prism"),
    j("j56-metabiaugmented-hexagonal-prism", "metabiaugmented hexagonal prism", &["J56"], "Square pyramids on two square faces of a hexagonal prism with one square between them.", "Augmented prism"),
    j("j57-triaugmented-hexagonal-prism", "triaugmented hexagonal prism", &["J57"], "Square pyramids on every other square face of a hexagonal prism.", "Augmented prism"),
    j("j58-augmented-dodecahedron", "augmented dodecahedron", &["J58"], "A pentagonal pyramid on one face of a regular dodecahedron.", "Augmented Platonic solid"),
    j("j59-parabiaugmented-dodecahedron", "parabiaugmented dodecahedron", &["J59"], "Pentagonal pyramids on two opposite faces of a regular dodecahedron.", "Augmented Platonic solid"),
    j("j60-metabiaugmented-dodecahedron", "metabiaugmented dodecahedron", &["J60"], "Pentagonal pyramids on two faces of a regular dodecahedron that are neither adjacent nor opposite.", "Augmented Platonic solid"),
    j("j61-triaugmented-dodecahedron", "triaugmented dodecahedron", &["J61"], "Pentagonal pyramids on three faces of a regular dodecahedron, no two of them adjacent.", "Augmented Platonic solid"),
    j("j62-metabidiminished-icosahedron", "metabidiminished icosahedron", &["J62"], "A regular icosahedron with two vertices cut away, neither adjacent nor opposite, each leaving a pentagon.", "Diminished Platonic solid"),
    j("j63-tridiminished-icosahedron", "tridiminished icosahedron", &["J63"], "A regular icosahedron with three vertices cut away, no two of them adjacent, each leaving a pentagon.", "Diminished Platonic solid"),
    j("j64-augmented-tridiminished-icosahedron", "augmented tridiminished icosahedron", &["J64"], "A tridiminished icosahedron with a regular tetrahedron on the triangle ringed by its three pentagons.", "Diminished and augmented Platonic solid"),
    j("j65-augmented-truncated-tetrahedron", "augmented truncated tetrahedron", &["J65"], "A triangular cupola on one hexagonal face of a truncated tetrahedron.", "Augmented Archimedean solid"),
    j("j66-augmented-truncated-cube", "augmented truncated cube", &["J66"], "A square cupola on one octagonal face of a truncated cube.", "Augmented Archimedean solid"),
    j("j67-biaugmented-truncated-cube", "biaugmented truncated cube", &["J67"], "Square cupolae on two opposite octagonal faces of a truncated cube.", "Augmented Archimedean solid"),
    j("j68-augmented-truncated-dodecahedron", "augmented truncated dodecahedron", &["J68"], "A pentagonal cupola on one decagonal face of a truncated dodecahedron.", "Augmented Archimedean solid"),
    j("j69-parabiaugmented-truncated-dodecahedron", "parabiaugmented truncated dodecahedron", &["J69"], "Pentagonal cupolae on two opposite decagonal faces of a truncated dodecahedron.", "Augmented Archimedean solid"),
    j("j70-metabiaugmented-truncated-dodecahedron", "metabiaugmented truncated dodecahedron", &["J70"], "Pentagonal cupolae on two decagonal faces of a truncated dodecahedron that are neither adjacent nor opposite.", "Augmented Archimedean solid"),
    j("j71-triaugmented-truncated-dodecahedron", "triaugmented truncated dodecahedron", &["J71"], "Pentagonal cupolae on three decagonal faces of a truncated dodecahedron, no two of them adjacent.", "Augmented Archimedean solid"),
    j("j72-gyrate-rhombicosidodecahedron", "gyrate rhombicosidodecahedron", &["J72"], "A rhombicosidodecahedron with one pentagonal cupola turned a tenth of a turn.", "Gyrate Archimedean solid"),
    j("j73-parabigyrate-rhombicosidodecahedron", "parabigyrate rhombicosidodecahedron", &["J73"], "A rhombicosidodecahedron with two opposite pentagonal cupolae turned a tenth of a turn.", "Gyrate Archimedean solid"),
    j("j74-metabigyrate-rhombicosidodecahedron", "metabigyrate rhombicosidodecahedron", &["J74"], "A rhombicosidodecahedron with two pentagonal cupolae, neither adjacent nor opposite, turned a tenth of a turn.", "Gyrate Archimedean solid"),
    j("j75-trigyrate-rhombicosidodecahedron", "trigyrate rhombicosidodecahedron", &["J75"], "A rhombicosidodecahedron with three pentagonal cupolae, no two of them adjacent, turned a tenth of a turn.", "Gyrate Archimedean solid"),
    j("j76-diminished-rhombicosidodecahedron", "diminished rhombicosidodecahedron", &["J76"], "A rhombicosidodecahedron with one pentagonal cupola cut away, leaving a decagon.", "Diminished Archimedean solid"),
    j("j77-paragyrate-diminished-rhombicosidodecahedron", "paragyrate diminished rhombicosidodecahedron", &["J77"], "A rhombicosidodecahedron with one pentagonal cupola cut away and the opposite one turned a tenth of a turn.", "Gyrate and diminished Archimedean solid"),
    j("j78-metagyrate-diminished-rhombicosidodecahedron", "metagyrate diminished rhombicosidodecahedron", &["J78"], "A rhombicosidodecahedron with one pentagonal cupola cut away and another, neither adjacent nor opposite, turned a tenth of a turn.", "Gyrate and diminished Archimedean solid"),
    j("j79-bigyrate-diminished-rhombicosidodecahedron", "bigyrate diminished rhombicosidodecahedron", &["J79"], "A rhombicosidodecahedron with one pentagonal cupola cut away and two others turned a tenth of a turn, no two of the three adjacent.", "Gyrate and diminished Archimedean solid"),
    j("j80-parabidiminished-rhombicosidodecahedron", "parabidiminished rhombicosidodecahedron", &["J80"], "A rhombicosidodecahedron with two opposite pentagonal cupolae cut away.", "Diminished Archimedean solid"),
    j("j81-metabidiminished-rhombicosidodecahedron", "metabidiminished rhombicosidodecahedron", &["J81"], "A rhombicosidodecahedron with two pentagonal cupolae cut away, neither adjacent nor opposite.", "Diminished Archimedean solid"),
    j("j82-gyrate-bidiminished-rhombicosidodecahedron", "gyrate bidiminished rhombicosidodecahedron", &["J82"], "A rhombicosidodecahedron with two pentagonal cupolae cut away and a third turned a tenth of a turn, no two of the three adjacent.", "Gyrate and diminished Archimedean solid"),
    j("j83-tridiminished-rhombicosidodecahedron", "tridiminished rhombicosidodecahedron", &["J83"], "A rhombicosidodecahedron with three pentagonal cupolae cut away, no two of them adjacent.", "Diminished Archimedean solid"),
    j("j84-snub-disphenoid", "snub disphenoid", &["J84", "siamese dodecahedron", "triangular dodecahedron"], "Twelve equilateral triangles around eight vertices, placed by a root of 2q³ + 11q² + 4q − 1 = 0.", "Elementary solid: coordinates from a root of a cubic"),
    j("j85-snub-square-antiprism", "snub square antiprism", &["J85"], "A square antiprism snubbed: two squares and twenty-four triangles, placed by solving the edge equations.", "Elementary solid: coordinates solved by Gauss–Newton"),
    j("j86-sphenocorona", "sphenocorona", &["J86"], "Two squares meeting on a ridge, wrapped in a crown of twelve triangles, placed by a root of a quartic.", "Elementary solid: coordinates from a root of a quartic"),
    j("j87-augmented-sphenocorona", "augmented sphenocorona", &["J87"], "A square pyramid on one square of a sphenocorona.", "Augmented elementary solid: a pyramid on the sphenocorona"),
    j("j88-sphenomegacorona", "sphenomegacorona", &["J88"], "Two squares meeting on a ridge, wrapped in a larger crown of sixteen triangles, placed by solving the edge equations.", "Elementary solid: coordinates solved by Gauss–Newton"),
    j("j89-hebesphenomegacorona", "hebesphenomegacorona", &["J89"], "Three squares in a row, bent over two ridges and wrapped in eighteen triangles, placed by solving the edge equations.", "Elementary solid: coordinates solved by Gauss–Newton"),
    j("j90-disphenocingulum", "disphenocingulum", &["J90"], "Two roofs of two squares each, crossed at a right angle and joined by a belt of twenty triangles, placed by solving the edge equations.", "Elementary solid: coordinates solved by Gauss–Newton"),
    j("j91-bilunabirotunda", "bilunabirotunda", &["J91"], "Two lunes, each a square between two triangles, and four pentagons in a closed band; its coordinates are exact in the golden ratio.", "Elementary solid: coordinates exact in √5"),
    j("j92-triangular-hebesphenorotunda", "triangular hebesphenorotunda", &["J92"], "A hexagon ringed by squares, pentagons and triangles, closed by one triangle on top; its coordinates are exact in √5.", "Elementary solid: coordinates exact in √5"),
];

fn b<const N: usize>(p: &P) -> Built {
    make(N, p)
}

macro_rules! builders {
    ($($n:literal)*) => { [$(b::<$n> as fn(&P) -> Built),*] };
}

const BUILDS: [fn(&P) -> Built; 92] = builders!(
    1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 30 31 32 33 34 35 36 37 38 39 40 41 42 43 44 45 46
    47 48 49 50 51 52 53 54 55 56 57 58 59 60 61 62 63 64 65 66 67 68 69 70 71 72 73 74 75 76 77 78 79 80 81 82 83 84 85 86 87 88 89 90 91 92
);

pub fn specs() -> Vec<Spec> {
    JS.iter()
        .zip(BUILDS)
        .map(|(j, build)| Spec {
            id: j.id,
            name: j.name,
            family: "Johnson solids",
            also: &[],
            aka: j.aka,
            about: j.about,
            kind: Kind::Space,
            params: vec![Param::num("a", "Edge length", 0.25, 3.0, 0.01, 1.0)],
            build,
        })
        .collect()
}

/// The solids whose coordinates come from the Gauss–Newton solve.
const SOLVED: [usize; 4] = [85, 88, 89, 90];

fn make(n: usize, p: &P) -> Built {
    let a = p.f("a");
    let mut ph = solid(n);
    ph.scale(a);
    let mut b = Built::new(Kind::Space);
    ph.mesh(&mut b.mesh);
    ph.edge_lines(&mut b.lines);
    b.solid = true;
    let k = kinds(&ph);
    b.fact(Fact::text("Johnson number", &format!("J{n}")));
    b.fact(Fact::text("Construction", JS[n - 1].how));
    b.fact(Fact::len("Edge length a", a));
    b.fact(Fact::count("Vertices", ph.verts.len() as i64));
    b.fact(Fact::count("Edges", ph.edges().len() as i64));
    b.fact(Fact::count("Faces", ph.faces.len() as i64));
    b.fact(Fact::count("Euler characteristic V − E + F", ph.euler()));
    b.fact(Fact::text("Faces by kind", &faces_by_kind(&k)));
    let (area_s, area_v) = area_closed(&k);
    b.fact(Fact::area("Surface area", area_v * a * a).exact(&format!("{area_s} · a²")));
    match volume_closed(n) {
        Some((s, v)) => {
            b.fact(Fact::vol("Volume", v * a * a * a).exact(&format!("{} · a³", wrap(s))));
        }
        None if SOLVED.contains(&n) => {
            b.fact(Fact::vol("Volume (from the solved coordinates)", ph.volume()));
        }
        None => {
            b.fact(Fact::vol("Volume (from the exact coordinates)", ph.volume()));
        }
    }
    if SOLVED.contains(&n) {
        b.note("No closed form is used here: the coordinates come from Gauss–Newton on every edge and face diagonal, started from a symmetric guess and converged until every edge is 1 within 1e-13.");
    }
    b
}

/// The solid with unit edges, centred on its vertices.
fn solid(n: usize) -> Polyhedron {
    let mut ph = hull(&points(n));
    ph.center();
    ph
}

// ------------------------------------------------------------- facts helpers

/// Face counts as [triangles, squares, pentagons, hexagons, octagons, decagons].
fn kinds(ph: &Polyhedron) -> [usize; 6] {
    let mut k = [0; 6];
    for f in &ph.faces {
        match f.len() {
            3 => k[0] += 1,
            4 => k[1] += 1,
            5 => k[2] += 1,
            6 => k[3] += 1,
            8 => k[4] += 1,
            10 => k[5] += 1,
            _ => {}
        }
    }
    k
}

fn faces_by_kind(k: &[usize; 6]) -> String {
    const NAMES: [(&str, &str); 6] = [("triangle", "triangles"), ("square", "squares"), ("pentagon", "pentagons"), ("hexagon", "hexagons"), ("octagon", "octagons"), ("decagon", "decagons")];
    k.iter().zip(NAMES).filter(|(c, _)| **c > 0).map(|(c, (one, many))| format!("{c} {}", if *c == 1 { one } else { many })).collect::<Vec<_>>().join(", ")
}

fn gcd(a: usize, b: usize) -> usize {
    if b == 0 { a } else { gcd(b, a % b) }
}

/// `num/den · radical`, reduced and written as on paper.
fn frac(num: usize, den: usize, rad: &str) -> String {
    let g = gcd(num, den);
    let (num, den) = (num / g, den / g);
    let coef = if num == 1 && !rad.is_empty() { String::new() } else { num.to_string() };
    if den == 1 { format!("{coef}{rad}") } else { format!("{coef}{rad}/{den}") }
}

/// Surface area of a solid with these regular faces and unit edges, as a
/// closed form and its value: n₃·√3/4 + n₄ + n₅·√(25+10√5)/4 + n₆·3√3/2 + n₈·2(1+√2) + n₁₀·5√(5+2√5)/2.
fn area_closed(k: &[usize; 6]) -> (String, f64) {
    let [n3, n4, n5, n6, n8, n10] = *k;
    let mut terms = Vec::new();
    if n4 + 2 * n8 > 0 {
        terms.push((n4 + 2 * n8).to_string());
    }
    if n8 > 0 {
        terms.push(frac(2 * n8, 1, "√2"));
    }
    if n3 + 6 * n6 > 0 {
        terms.push(frac(n3 + 6 * n6, 4, "√3"));
    }
    if n5 > 0 {
        terms.push(frac(n5, 4, "√(25 + 10√5)"));
    }
    if n10 > 0 {
        terms.push(frac(5 * n10, 2, "√(5 + 2√5)"));
    }
    let s = terms.join(" + ");
    let s = if terms.len() > 1 { format!("({s})") } else { s };
    let (s2, s3, s5) = (2f64.sqrt(), 3f64.sqrt(), 5f64.sqrt());
    let v = n3 as f64 * s3 / 4.0 + n4 as f64 + n5 as f64 * (25.0 + 10.0 * s5).sqrt() / 4.0 + n6 as f64 * 1.5 * s3 + n8 as f64 * 2.0 * (1.0 + s2) + n10 as f64 * 2.5 * (5.0 + 2.0 * s5).sqrt();
    (s, v)
}

/// Put a sum in brackets before it is multiplied by a power of `a`.
fn wrap(s: &str) -> String {
    let mut depth = 0i32;
    let b = s.as_bytes();
    for (i, c) in s.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            '+' if depth == 0 && i > 0 && b[i - 1] == b' ' => return format!("({s})"),
            _ => {}
        }
    }
    s.to_string()
}

/// Volume for unit edge in closed form, where one is known, with its value.
fn volume_closed(n: usize) -> Option<(&'static str, f64)> {
    let (s2, s3, s5) = (2f64.sqrt(), 3f64.sqrt(), 5f64.sqrt());
    let pent = (25.0 + 10.0 * s5).sqrt() / 4.0;
    let dec = 2.5 * (5.0 + 2.0 * s5).sqrt();
    let anti4 = (4.0 + 3.0 * s2).sqrt();
    let j22 = (30.5 + 18.0 * s3 + 30.0 * (1.0 + s3).sqrt()).sqrt() / 3.0;
    let anti8 = 2.0 * (4.0 + 2.0 * s2 + 2.0 * (146.0 + 103.0 * s2).sqrt()).sqrt() / 3.0;
    Some(match n {
        1 | 12 => ("√2/6", s2 / 6.0),
        2 => ("(5 + √5)/24", (5.0 + s5) / 24.0),
        3 => ("5√2/6", 5.0 * s2 / 6.0),
        4 => ("1 + 2√2/3", 1.0 + 2.0 * s2 / 3.0),
        5 => ("(5 + 4√5)/6", (5.0 + 4.0 * s5) / 6.0),
        6 => ("(45 + 17√5)/12", (45.0 + 17.0 * s5) / 12.0),
        7 => ("(√2 + 3√3)/12", (s2 + 3.0 * s3) / 12.0),
        8 => ("1 + √2/6", 1.0 + s2 / 6.0),
        9 => ("(5 + √5)/24 + √(25 + 10√5)/4", (5.0 + s5) / 24.0 + pent),
        10 => ("(√2 + 2√(4 + 3√2))/6", (s2 + 2.0 * anti4) / 6.0),
        11 => ("(25 + 9√5)/24", (25.0 + 9.0 * s5) / 24.0),
        13 => ("(5 + √5)/12", (5.0 + s5) / 12.0),
        14 => ("(2√2 + 3√3)/12", (2.0 * s2 + 3.0 * s3) / 12.0),
        15 => ("1 + √2/3", 1.0 + s2 / 3.0),
        16 => ("(5 + √5)/12 + √(25 + 10√5)/4", (5.0 + s5) / 12.0 + pent),
        17 => ("(√2 + √(4 + 3√2))/3", (s2 + anti4) / 3.0),
        18 => ("5√2/6 + 3√3/2", 5.0 * s2 / 6.0 + 1.5 * s3),
        19 => ("3 + 8√2/3", 3.0 + 8.0 * s2 / 3.0),
        20 => ("(5 + 4√5)/6 + 5√(5 + 2√5)/2", (5.0 + 4.0 * s5) / 6.0 + dec),
        21 => ("(45 + 17√5)/12 + 5√(5 + 2√5)/2", (45.0 + 17.0 * s5) / 12.0 + dec),
        22 => ("√(61/2 + 18√3 + 30√(1 + √3))/3", j22),
        23 => ("1 + 2√2/3 + 2√(4 + 2√2 + 2√(146 + 103√2))/3", 1.0 + 2.0 * s2 / 3.0 + anti8),
        26 => ("√3/2", s3 / 2.0),
        27 => ("5√2/3", 5.0 * s2 / 3.0),
        28 | 29 => ("2 + 4√2/3", 2.0 + 4.0 * s2 / 3.0),
        30 | 31 => ("(5 + 4√5)/3", (5.0 + 4.0 * s5) / 3.0),
        32 | 33 => ("(55 + 25√5)/12", (55.0 + 25.0 * s5) / 12.0),
        34 => ("(45 + 17√5)/6", (45.0 + 17.0 * s5) / 6.0),
        35 | 36 => ("5√2/3 + 3√3/2", 5.0 * s2 / 3.0 + 1.5 * s3),
        37 => ("4 + 10√2/3", 4.0 + 10.0 * s2 / 3.0),
        38 | 39 => ("(5 + 4√5)/3 + 5√(5 + 2√5)/2", (5.0 + 4.0 * s5) / 3.0 + dec),
        40 | 41 => ("(55 + 25√5)/12 + 5√(5 + 2√5)/2", (55.0 + 25.0 * s5) / 12.0 + dec),
        42 | 43 => ("(45 + 17√5)/6 + 5√(5 + 2√5)/2", (45.0 + 17.0 * s5) / 6.0 + dec),
        44 => ("5√2/6 + √(61/2 + 18√3 + 30√(1 + √3))/3", 5.0 * s2 / 6.0 + j22),
        45 => ("2 + 4√2/3 + 2√(4 + 2√2 + 2√(146 + 103√2))/3", 2.0 + 4.0 * s2 / 3.0 + anti8),
        49 => ("√2/6 + √3/4", s2 / 6.0 + s3 / 4.0),
        50 => ("√2/3 + √3/4", s2 / 3.0 + s3 / 4.0),
        51 => ("√2/2 + √3/4", s2 / 2.0 + s3 / 4.0),
        52 => ("√2/6 + √(25 + 10√5)/4", s2 / 6.0 + pent),
        53 => ("√2/3 + √(25 + 10√5)/4", s2 / 3.0 + pent),
        54 => ("√2/6 + 3√3/2", s2 / 6.0 + 1.5 * s3),
        55 | 56 => ("√2/3 + 3√3/2", s2 / 3.0 + 1.5 * s3),
        57 => ("√2/2 + 3√3/2", s2 / 2.0 + 1.5 * s3),
        58 => ("(95 + 43√5)/24", (95.0 + 43.0 * s5) / 24.0),
        59 | 60 => ("(25 + 11√5)/6", (25.0 + 11.0 * s5) / 6.0),
        61 => ("(35 + 15√5)/8", (35.0 + 15.0 * s5) / 8.0),
        62 => ("(5 + 2√5)/6", (5.0 + 2.0 * s5) / 6.0),
        63 => ("(15 + 7√5)/24", (15.0 + 7.0 * s5) / 24.0),
        64 => ("(15 + 7√5)/24 + √2/12", (15.0 + 7.0 * s5) / 24.0 + s2 / 12.0),
        65 => ("11√2/4", 11.0 * s2 / 4.0),
        66 => ("8 + 16√2/3", 8.0 + 16.0 * s2 / 3.0),
        67 => ("9 + 6√2", 9.0 + 6.0 * s2),
        68 => ("(505 + 243√5)/12", (505.0 + 243.0 * s5) / 12.0),
        69 | 70 => ("(515 + 251√5)/12", (515.0 + 251.0 * s5) / 12.0),
        71 => ("(525 + 259√5)/12", (525.0 + 259.0 * s5) / 12.0),
        72..=75 => ("(60 + 29√5)/3", (60.0 + 29.0 * s5) / 3.0),
        76..=79 => ("(115 + 54√5)/6", (115.0 + 54.0 * s5) / 6.0),
        80..=82 => ("(55 + 25√5)/3", (55.0 + 25.0 * s5) / 3.0),
        83 => ("(105 + 46√5)/6", (105.0 + 46.0 * s5) / 6.0),
        91 => ("(17 + 9√5)/12", (17.0 + 9.0 * s5) / 12.0),
        92 => ("(15 + 7√5)/6", (15.0 + 7.0 * s5) / 6.0),
        _ => return None,
    })
}

// -------------------------------------------------------------- vertex sets

/// The exact vertices of solid J`n` with unit edges.
fn points(n: usize) -> Vec<DVec3> {
    use Cap::*;
    use Mid::*;
    match n {
        1 => stack(None, Join, Some(Pyr(4)), false),
        2 => stack(None, Join, Some(Pyr(5)), false),
        3 => stack(None, Join, Some(Cup(3)), false),
        4 => stack(None, Join, Some(Cup(4)), false),
        5 => stack(None, Join, Some(Cup(5)), false),
        6 => stack(None, Join, Some(Rot), false),
        7 => stack(None, Prism, Some(Pyr(3)), false),
        8 => stack(None, Prism, Some(Pyr(4)), false),
        9 => stack(None, Prism, Some(Pyr(5)), false),
        10 => stack(None, Anti, Some(Pyr(4)), false),
        11 => stack(None, Anti, Some(Pyr(5)), false),
        12 => stack(Some(Pyr(3)), Join, Some(Pyr(3)), false),
        13 => stack(Some(Pyr(5)), Join, Some(Pyr(5)), false),
        14 => stack(Some(Pyr(3)), Prism, Some(Pyr(3)), false),
        15 => stack(Some(Pyr(4)), Prism, Some(Pyr(4)), false),
        16 => stack(Some(Pyr(5)), Prism, Some(Pyr(5)), false),
        17 => stack(Some(Pyr(4)), Anti, Some(Pyr(4)), false),
        18 => stack(None, Prism, Some(Cup(3)), false),
        19 => stack(None, Prism, Some(Cup(4)), false),
        20 => stack(None, Prism, Some(Cup(5)), false),
        21 => stack(None, Prism, Some(Rot), false),
        22 => stack(None, Anti, Some(Cup(3)), false),
        23 => stack(None, Anti, Some(Cup(4)), false),
        24 => stack(None, Anti, Some(Cup(5)), false),
        25 => stack(None, Anti, Some(Rot), false),
        26 => gyrobifastigium(),
        // Bicupolae and birotundae: "ortho" is the mirror image (no turn).
        27 => stack(Some(Cup(3)), Join, Some(Cup(3)), false),
        28 => stack(Some(Cup(4)), Join, Some(Cup(4)), false),
        29 => stack(Some(Cup(4)), Join, Some(Cup(4)), true),
        30 => stack(Some(Cup(5)), Join, Some(Cup(5)), false),
        31 => stack(Some(Cup(5)), Join, Some(Cup(5)), true),
        // Cupolarotundae: "ortho" lines up the two top pentagons, which needs
        // the cupola turned a tenth of a turn from its canonical place.
        32 => stack(Some(Cup(5)), Join, Some(Rot), true),
        33 => stack(Some(Cup(5)), Join, Some(Rot), false),
        34 => stack(Some(Rot), Join, Some(Rot), false),
        35 => stack(Some(Cup(3)), Prism, Some(Cup(3)), false),
        36 => stack(Some(Cup(3)), Prism, Some(Cup(3)), true),
        37 => stack(Some(Cup(4)), Prism, Some(Cup(4)), true),
        38 => stack(Some(Cup(5)), Prism, Some(Cup(5)), false),
        39 => stack(Some(Cup(5)), Prism, Some(Cup(5)), true),
        40 => stack(Some(Cup(5)), Prism, Some(Rot), true),
        41 => stack(Some(Cup(5)), Prism, Some(Rot), false),
        42 => stack(Some(Rot), Prism, Some(Rot), false),
        43 => stack(Some(Rot), Prism, Some(Rot), true),
        44 => stack(Some(Cup(3)), Anti, Some(Cup(3)), false),
        45 => stack(Some(Cup(4)), Anti, Some(Cup(4)), false),
        46 => stack(Some(Cup(5)), Anti, Some(Cup(5)), false),
        47 => stack(Some(Cup(5)), Anti, Some(Rot), false),
        48 => stack(Some(Rot), Anti, Some(Rot), false),
        49 => aug_prism(3, &[0]),
        50 => aug_prism(3, &[0, 1]),
        51 => aug_prism(3, &[0, 1, 2]),
        52 => aug_prism(5, &[0]),
        53 => aug_prism(5, &[0, 2]),
        54 => aug_prism(6, &[0]),
        55 => aug_prism(6, &[0, 3]),
        56 => aug_prism(6, &[0, 2]),
        57 => aug_prism(6, &[0, 2, 4]),
        58 => augment(dodecahedron(), 5, Pick::Meta(1), false),
        59 => augment(dodecahedron(), 5, Pick::Para, false),
        60 => augment(dodecahedron(), 5, Pick::Meta(2), false),
        61 => augment(dodecahedron(), 5, Pick::Meta(3), false),
        62 => diminished_icosahedron(2, false),
        63 => diminished_icosahedron(3, false),
        64 => diminished_icosahedron(3, true),
        65 => augment(truncated_tetrahedron(), 6, Pick::Meta(1), true),
        66 => augment(truncated_cube(), 8, Pick::Meta(1), true),
        67 => augment(truncated_cube(), 8, Pick::Para, true),
        68 => augment(truncated_dodecahedron(), 10, Pick::Meta(1), true),
        69 => augment(truncated_dodecahedron(), 10, Pick::Para, true),
        70 => augment(truncated_dodecahedron(), 10, Pick::Meta(2), true),
        71 => augment(truncated_dodecahedron(), 10, Pick::Meta(3), true),
        72 => rhombicosidodecahedron_with(&[Op::Turn], false),
        73 => rhombicosidodecahedron_with(&[Op::Turn, Op::Turn], true),
        74 => rhombicosidodecahedron_with(&[Op::Turn, Op::Turn], false),
        75 => rhombicosidodecahedron_with(&[Op::Turn, Op::Turn, Op::Turn], false),
        76 => rhombicosidodecahedron_with(&[Op::Cut], false),
        77 => rhombicosidodecahedron_with(&[Op::Cut, Op::Turn], true),
        78 => rhombicosidodecahedron_with(&[Op::Cut, Op::Turn], false),
        79 => rhombicosidodecahedron_with(&[Op::Cut, Op::Turn, Op::Turn], false),
        80 => rhombicosidodecahedron_with(&[Op::Cut, Op::Cut], true),
        81 => rhombicosidodecahedron_with(&[Op::Cut, Op::Cut], false),
        82 => rhombicosidodecahedron_with(&[Op::Cut, Op::Cut, Op::Turn], false),
        83 => rhombicosidodecahedron_with(&[Op::Cut, Op::Cut, Op::Cut], false),
        84 => snub_disphenoid(),
        85 | 88 | 89 | 90 => solved(n).0,
        86 => sphenocorona(),
        87 => {
            let base = sphenocorona();
            let ph = hull(&base);
            let sq = (0..ph.faces.len()).find(|&f| ph.faces[f].len() == 4).expect("a square");
            let mut v = base;
            v.push(apex_on(&ph, sq));
            v
        }
        91 => bilunabirotunda(),
        92 => triangular_hebesphenorotunda(),
        _ => unreachable!("there are 92 Johnson solids"),
    }
}

/// Circumradius of a regular `m`-gon with unit edges.
fn circ(m: usize) -> f64 {
    0.5 / (PI / m as f64).sin()
}

/// Inradius (apothem) of a regular `m`-gon with unit edges.
fn apo(m: usize) -> f64 {
    0.5 / (PI / m as f64).tan()
}

fn cyl(r: f64, angle: f64, z: f64) -> DVec3 {
    DVec3::new(r * angle.cos(), r * angle.sin(), z)
}

fn spin(p: DVec3, angle: f64) -> DVec3 {
    let (s, c) = angle.sin_cos();
    DVec3::new(c * p.x - s * p.y, s * p.x + c * p.y, p.z)
}

/// A regular `m`-gon with unit edges in the plane `z`, a vertex at angle `phase`.
fn ring(m: usize, z: f64, phase: f64) -> Vec<DVec3> {
    (0..m).map(|k| cyl(circ(m), phase + TAU * k as f64 / m as f64, z)).collect()
}

/// A cap that sits on a regular ring.
#[derive(Clone, Copy)]
enum Cap {
    /// Pyramid on an n-gon.
    Pyr(usize),
    /// Cupola on a 2n-gon.
    Cup(usize),
    /// Pentagonal rotunda on a decagon.
    Rot,
}

impl Cap {
    fn base(self) -> usize {
        match self {
            Cap::Pyr(n) => n,
            Cap::Cup(n) => 2 * n,
            Cap::Rot => 10,
        }
    }

    /// The cap's vertices above its base ring, which lies in z = 0 with a
    /// vertex at angle 0. Cupola and rotunda both put their triangles on the
    /// base edges centred at angles (2j + 3/2)·π/n.
    fn top(self) -> Vec<DVec3> {
        match self {
            Cap::Pyr(n) => vec![DVec3::new(0.0, 0.0, (1.0 - circ(n).powi(2)).sqrt())],
            Cap::Cup(n) => {
                // A square's top and bottom edges are parallel, both of length 1,
                // so its slant runs straight out by the difference of apothems.
                let d = apo(2 * n) - apo(n);
                let h = (1.0 - d * d).sqrt();
                (0..n).map(|j| cyl(circ(n), (2.0 * j as f64 - 0.5) * PI / n as f64, h)).collect()
            }
            Cap::Rot => {
                // Half an icosidodecahedron: every vertex is φ from the centre.
                // The middle ring sits over the triangle edges of the decagon,
                // the top pentagon over the pentagon edges.
                let r5 = circ(5);
                let z1 = (PHI * PHI - r5 * r5).sqrt();
                let r2 = PHI * PHI / (2.0 * (PI / 10.0).cos());
                let z2 = (PHI * PHI - r2 * r2).sqrt();
                let mut v: Vec<DVec3> = (0..5).map(|j| cyl(r2, (54.0 + 72.0 * j as f64).to_radians(), z2)).collect();
                v.extend((0..5).map(|j| cyl(r5, (18.0 + 72.0 * j as f64).to_radians(), z1)));
                v
            }
        }
    }
}

/// What lies between two caps.
#[derive(Clone, Copy, PartialEq)]
enum Mid {
    /// Nothing: the caps share their base ring.
    Join,
    /// A prism of unit height.
    Prism,
    /// An antiprism, its top ring turned half a step.
    Anti,
}

/// Height of the antiprism on a regular `m`-gon with unit edges.
fn anti_h(m: usize) -> f64 {
    let r = circ(m);
    (1.0 - 2.0 * r * r * (1.0 - (PI / m as f64).cos())).sqrt()
}

/// A bottom cap (mirrored below z = 0), a middle piece and a top cap on one
/// ring size. `turn` turns the bottom cap one step of its ring.
fn stack(bottom: Option<Cap>, mid: Mid, top: Option<Cap>, turn: bool) -> Vec<DVec3> {
    let m = top.or(bottom).map_or(3, Cap::base);
    let (h, psi) = match mid {
        Mid::Join => (0.0, 0.0),
        Mid::Prism => (1.0, 0.0),
        Mid::Anti => (anti_h(m), PI / m as f64),
    };
    let mut v = ring(m, 0.0, 0.0);
    if mid != Mid::Join {
        v.extend(ring(m, h, psi));
    }
    if let Some(c) = top {
        v.extend(c.top().into_iter().map(|p| spin(p, psi) + DVec3::Z * h));
    }
    if let Some(c) = bottom {
        let g = if turn { TAU / m as f64 } else { 0.0 };
        v.extend(c.top().into_iter().map(|p| spin(DVec3::new(p.x, p.y, -p.z), g)));
    }
    v
}

fn gyrobifastigium() -> Vec<DVec3> {
    let h = 3f64.sqrt() / 2.0;
    vec![
        DVec3::new(0.5, 0.5, 0.0),
        DVec3::new(0.5, -0.5, 0.0),
        DVec3::new(-0.5, 0.5, 0.0),
        DVec3::new(-0.5, -0.5, 0.0),
        DVec3::new(0.5, 0.0, h),
        DVec3::new(-0.5, 0.0, h),
        DVec3::new(0.0, 0.5, -h),
        DVec3::new(0.0, -0.5, -h),
    ]
}

/// A right prism on a regular `m`-gon with square pyramids on the listed
/// square faces (face k lies between vertices k and k + 1).
fn aug_prism(m: usize, at: &[usize]) -> Vec<DVec3> {
    let mut v = ring(m, 0.0, 0.0);
    v.extend(ring(m, 1.0, 0.0));
    for &k in at {
        v.push(cyl(apo(m) + FRAC_1_SQRT_2, (k as f64 + 0.5) * TAU / m as f64, 0.5));
    }
    v
}

/// Every sign change of `p`, duplicates (from zero coordinates) left in.
fn signs(p: [f64; 3]) -> impl Iterator<Item = DVec3> {
    (0..8).map(move |s| DVec3::new(if s & 1 == 0 { p[0] } else { -p[0] }, if s & 2 == 0 { p[1] } else { -p[1] }, if s & 4 == 0 { p[2] } else { -p[2] }))
}

/// Points closer than 1e-9 counted once.
fn dedupe(v: Vec<DVec3>) -> Vec<DVec3> {
    let mut out: Vec<DVec3> = Vec::new();
    for p in v {
        if !out.iter().any(|q| (*q - p).length() < 1e-9) {
            out.push(p);
        }
    }
    out
}

/// The three cyclic shifts of every sign change of each triple, scaled.
fn cyclic(triples: &[[f64; 3]], scale: f64) -> Vec<DVec3> {
    let mut v = Vec::new();
    for t in triples {
        for p in signs(*t) {
            v.push(p * scale);
            v.push(DVec3::new(p.y, p.z, p.x) * scale);
            v.push(DVec3::new(p.z, p.x, p.y) * scale);
        }
    }
    dedupe(v)
}

fn icosahedron() -> Vec<DVec3> {
    cyclic(&[[0.0, 1.0, PHI]], 0.5)
}

fn dodecahedron() -> Vec<DVec3> {
    cyclic(&[[1.0, 1.0, 1.0], [0.0, 1.0 / PHI, PHI]], PHI / 2.0)
}

fn truncated_tetrahedron() -> Vec<DVec3> {
    // Shifts of (3, 1, 1) with an even number of minus signs; edge 2√2.
    let v = cyclic(&[[3.0, 1.0, 1.0]], 1.0 / (2.0 * 2f64.sqrt()));
    v.into_iter().filter(|p| p.x * p.y * p.z > 0.0).collect()
}

fn truncated_cube() -> Vec<DVec3> {
    let xi = 2f64.sqrt() - 1.0;
    cyclic(&[[xi, 1.0, 1.0]], 1.0 / (2.0 * xi))
}

fn truncated_dodecahedron() -> Vec<DVec3> {
    cyclic(&[[0.0, 1.0 / PHI, 2.0 + PHI], [1.0 / PHI, PHI, 2.0 * PHI], [PHI, 2.0, PHI + 1.0]], PHI / 2.0)
}

fn rhombicosidodecahedron() -> Vec<DVec3> {
    cyclic(&[[1.0, 1.0, PHI * PHI * PHI], [PHI * PHI, PHI, 2.0 * PHI], [2.0 + PHI, 0.0, PHI * PHI]], 0.5)
}

fn face_center(ph: &Polyhedron, f: usize) -> DVec3 {
    ph.face_points(f).iter().copied().sum::<DVec3>() / ph.faces[f].len() as f64
}

fn face_normal(ph: &Polyhedron, f: usize) -> DVec3 {
    newell(&ph.face_points(f)).0.normalize()
}

/// The apex of a regular-faced pyramid on face `f`.
fn apex_on(ph: &Polyhedron, f: usize) -> DVec3 {
    let k = ph.faces[f].len();
    face_center(ph, f) + face_normal(ph, f) * (1.0 - circ(k).powi(2)).sqrt()
}

/// The top ring of a cupola on the 2n-gon face `f`. Its squares go on the
/// edges next to triangles and its triangles on the edges next to bigger
/// faces; the other way round a triangle of the cupola would lie flat
/// against a triangle of the solid.
fn cupola_on(ph: &Polyhedron, f: usize) -> Vec<DVec3> {
    let face = &ph.faces[f];
    let k = face.len();
    let n = k / 2;
    let c = face_center(ph, f);
    let nrm = face_normal(ph, f);
    let d = apo(2 * n) - apo(n);
    let h = (1.0 - d * d).sqrt();
    let mut owner: HashMap<(usize, usize), usize> = HashMap::new();
    for (g, fg) in ph.faces.iter().enumerate() {
        if g != f {
            for i in 0..fg.len() {
                let (a, b) = (fg[i], fg[(i + 1) % fg.len()]);
                owner.insert((a.min(b), a.max(b)), g);
            }
        }
    }
    let mut out = Vec::new();
    for i in 0..k {
        let (a, b) = (face[i], face[(i + 1) % k]);
        let g = owner[&(a.min(b), a.max(b))];
        if ph.faces[g].len() > 3 {
            let mid = (ph.verts[a] + ph.verts[b]) * 0.5;
            out.push(c + nrm * h + (mid - c).normalize() * circ(n));
        }
    }
    debug_assert_eq!(out.len(), n);
    out
}

/// Which faces (or vertices) to work on, by the directions to them from the centre.
#[derive(Clone, Copy)]
enum Pick {
    /// The first one and the one opposite it.
    Para,
    /// This many, every two at the angle of non-adjacent, non-opposite
    /// five-fold axes (cosine −1/√5).
    Meta(usize),
}

fn choose(dirs: &[DVec3], pick: Pick) -> Vec<usize> {
    match pick {
        Pick::Para => {
            let opp = (1..dirs.len()).min_by(|&a, &b| dirs[0].dot(dirs[a]).total_cmp(&dirs[0].dot(dirs[b]))).expect("two directions");
            vec![0, opp]
        }
        Pick::Meta(k) => {
            let meta = -1.0 / 5f64.sqrt();
            let mut out = vec![0];
            for i in 1..dirs.len() {
                if out.len() == k {
                    break;
                }
                if out.iter().all(|&o| (dirs[o].dot(dirs[i]) - meta).abs() < 1e-6) {
                    out.push(i);
                }
            }
            assert_eq!(out.len(), k, "no such set of faces");
            out
        }
    }
}

/// Pyramids (or cupolae) on chosen faces with `sides` sides.
fn augment(base: Vec<DVec3>, sides: usize, pick: Pick, cupola: bool) -> Vec<DVec3> {
    let ph = hull(&base);
    let idx: Vec<usize> = (0..ph.faces.len()).filter(|&f| ph.faces[f].len() == sides).collect();
    let dirs: Vec<DVec3> = idx.iter().map(|&f| face_normal(&ph, f)).collect();
    let mut v = base;
    for k in choose(&dirs, pick) {
        if cupola {
            v.extend(cupola_on(&ph, idx[k]));
        } else {
            v.push(apex_on(&ph, idx[k]));
        }
    }
    v
}

/// An icosahedron with `k` vertices cut away, no two adjacent or opposite;
/// with `tetra`, a tetrahedron on the triangle the three pentagons ring.
fn diminished_icosahedron(k: usize, tetra: bool) -> Vec<DVec3> {
    let ico = icosahedron();
    let dirs: Vec<DVec3> = ico.iter().map(|p| p.normalize()).collect();
    let gone = choose(&dirs, Pick::Meta(k));
    let mut v: Vec<DVec3> = (0..ico.len()).filter(|i| !gone.contains(i)).map(|i| ico[i]).collect();
    if tetra {
        // The triangle sits on the three-fold axis through the cut vertices.
        let s = gone.iter().map(|&i| dirs[i]).sum::<DVec3>().normalize();
        let mut near = v.clone();
        near.sort_by(|a, b| b.dot(s).total_cmp(&a.dot(s)));
        let c = (near[0] + near[1] + near[2]) / 3.0;
        v.push(c + s * (2.0f64 / 3.0).sqrt());
    }
    v
}

#[derive(Clone, Copy)]
enum Op {
    /// Turn the pentagonal cupola a tenth of a turn.
    Turn,
    /// Cut the pentagonal cupola away.
    Cut,
}

/// The rhombicosidodecahedron with its pentagonal cupolae turned or cut, one
/// operation per cupola: the first two opposite when `para`, otherwise all
/// of them on non-adjacent, non-opposite five-fold axes.
fn rhombicosidodecahedron_with(ops: &[Op], para: bool) -> Vec<DVec3> {
    let base = rhombicosidodecahedron();
    let ph = hull(&base);
    let pents: Vec<usize> = (0..ph.faces.len()).filter(|&f| ph.faces[f].len() == 5).collect();
    let dirs: Vec<DVec3> = pents.iter().map(|&f| face_normal(&ph, f)).collect();
    let chosen = if para { choose(&dirs, Pick::Para) } else { choose(&dirs, Pick::Meta(ops.len())) };
    let mut v = base;
    let mut keep = vec![true; v.len()];
    for (op, &k) in ops.iter().zip(&chosen) {
        // A cupola's only vertices off its decagonal base are its top pentagon.
        let q = DQuat::from_axis_angle(dirs[k], PI / 5.0);
        for &i in &ph.faces[pents[k]] {
            match op {
                Op::Turn => v[i] = q * v[i],
                Op::Cut => keep[i] = false,
            }
        }
    }
    v.into_iter().zip(keep).filter(|(_, k)| *k).map(|(p, _)| p).collect()
}

// ---------------------------------------------------------- elementary solids

/// A root of `f` by Newton's method from `x`, to the last bit.
fn newton(f: impl Fn(f64) -> f64, df: impl Fn(f64) -> f64, mut x: f64) -> f64 {
    for _ in 0..100 {
        let dx = f(x) / df(x);
        x -= dx;
        if dx.abs() <= 1e-17 * x.abs().max(1.0) {
            break;
        }
    }
    x
}

fn snub_disphenoid() -> Vec<DVec3> {
    // q is the positive root of 2q³ + 11q² + 4q − 1 = 0; these give edge 2.
    let q = newton(|x| ((2.0 * x + 11.0) * x + 4.0) * x - 1.0, |x| (6.0 * x + 22.0) * x + 4.0, 0.17);
    let r = q.sqrt();
    let s = ((1.0 - q) / (2.0 * q)).sqrt();
    let t = 2.0 * r * s;
    [(t, r, 0.0), (-t, r, 0.0), (0.0, -r, t), (0.0, -r, -t), (1.0, -s, 0.0), (-1.0, -s, 0.0), (0.0, s, 1.0), (0.0, s, -1.0)].iter().map(|&(x, y, z)| DVec3::new(x, y, z) * 0.5).collect()
}

fn sphenocorona() -> Vec<DVec3> {
    // k is the root near 0.85 of 60k⁴ − 48k³ − 100k² + 56k + 23 = 0; these give edge 2.
    let k = newton(|x| (((60.0 * x - 48.0) * x - 100.0) * x + 56.0) * x + 23.0, |x| ((240.0 * x - 144.0) * x - 200.0) * x + 56.0, 0.85);
    let w = (1.0 - k * k).sqrt();
    let cy = 1.0 + (3.0 - 4.0 * k * k).sqrt() / w;
    let cz = (1.0 - 2.0 * k * k) / w;
    let dz = -(2.0 + 4.0 * k - 4.0 * k * k).sqrt();
    let mut v = Vec::new();
    for s in [1.0, -1.0] {
        v.push(DVec3::new(0.0, s, 2.0 * w));
        v.push(DVec3::new(2.0 * k, s, 0.0));
        v.push(DVec3::new(-2.0 * k, s, 0.0));
        v.push(DVec3::new(0.0, s * cy, cz));
        v.push(DVec3::new(s, 0.0, dz));
    }
    v.into_iter().map(|p| p * 0.5).collect()
}

fn bilunabirotunda() -> Vec<DVec3> {
    let (c0, c1) = (PHI / 2.0, PHI * PHI / 2.0);
    let mut v: Vec<DVec3> = signs([0.5, c0, 0.5]).collect();
    v.extend(signs([c1, 0.5, 0.0]));
    v.extend(signs([0.0, 0.0, c0]));
    dedupe(v)
}

fn triangular_hebesphenorotunda() -> Vec<DVec3> {
    let s5 = 5f64.sqrt();
    let c0 = 3.0 * (3.0 - s5) / 32.0;
    let c1 = 5.0 * (3.0 - s5) / 32.0;
    let c2 = (1.0 + 5.0 * s5) / 32.0;
    let c3 = (7.0 + 3.0 * s5) / 32.0;
    let c4 = (13.0 * s5 - 7.0) / 32.0;
    let c5 = (17.0 + 5.0 * s5) / 32.0;
    let c6 = (23.0 + 3.0 * s5) / 32.0;
    let c7 = (9.0 + 13.0 * s5) / 32.0;
    let c8 = (15.0 + 11.0 * s5) / 32.0;
    let v = [
        (c8, -c2, -c2), (-c2, c8, -c2), (-c2, -c2, c8),
        (c6, c3, -c5), (-c5, c6, c3), (c3, -c5, c6),
        (c3, -c5, -c4), (-c4, c3, -c5), (-c5, -c4, c3),
        (c1, -c0, -c7), (-c7, c1, -c0), (-c0, -c7, c1),
        (c6, c3, c1), (c1, c6, c3), (c3, c1, c6),
        (c6, -c7, c1), (c1, c6, -c7), (-c7, c1, c6),
    ];
    // Stand it on its hexagon: the three-fold axis (1, 1, 1) becomes z.
    let q = DQuat::from_rotation_arc(DVec3::ONE.normalize(), DVec3::Z);
    v.iter().map(|&(x, y, z)| q * DVec3::new(x, y, z)).collect()
}

/// Faces of the solved elementary solids, as vertex indices of their templates.
const J85_FACES: &[&[usize]] = &[
    &[8, 11, 9, 10], &[12, 14, 15, 13], &[0, 12, 13], &[1, 15, 14], &[2, 14, 12], &[3, 13, 15], &[4, 8, 10], &[5, 11, 8], &[6, 10, 9], &[7, 9, 11], &[0, 5, 8], &[0, 8, 4], &[1, 6, 9],
    &[1, 9, 7], &[2, 4, 10], &[2, 10, 6], &[3, 7, 11], &[3, 11, 5], &[4, 2, 12], &[4, 12, 0], &[5, 0, 13], &[5, 13, 3], &[6, 1, 14], &[6, 14, 2], &[7, 3, 15], &[7, 15, 1],
];
const J88_FACES: &[&[usize]] = &[
    &[8, 9, 2, 0], &[9, 8, 1, 3], &[4, 1, 8], &[5, 2, 9], &[4, 8, 0], &[5, 9, 3], &[4, 0, 6], &[5, 3, 7], &[4, 6, 1], &[5, 7, 2], &[10, 6, 0], &[11, 7, 3], &[10, 2, 7], &[11, 1, 6],
    &[10, 0, 2], &[11, 3, 1], &[10, 11, 6], &[11, 10, 7],
];
const J89_FACES: &[&[usize]] = &[
    &[4, 5, 7, 6], &[0, 4, 6, 2], &[3, 7, 5, 1], &[8, 0, 10], &[9, 3, 11], &[8, 10, 1], &[9, 11, 2], &[8, 1, 5], &[9, 2, 6], &[8, 4, 0], &[9, 7, 3], &[10, 0, 12], &[11, 3, 13],
    &[10, 13, 1], &[11, 12, 2], &[8, 5, 4], &[9, 6, 7], &[10, 12, 13], &[11, 13, 12], &[12, 0, 2], &[13, 3, 1],
];
const J90_FACES: &[&[usize]] = &[
    &[8, 9, 3, 1], &[9, 8, 0, 2], &[10, 11, 7, 6], &[11, 10, 4, 5], &[12, 0, 8], &[12, 8, 1], &[13, 3, 9], &[13, 9, 2], &[14, 4, 10], &[14, 10, 6], &[15, 7, 11], &[15, 11, 5],
    &[12, 4, 0], &[12, 1, 5], &[13, 7, 3], &[13, 2, 6], &[14, 6, 2], &[14, 0, 4], &[15, 5, 1], &[15, 3, 7], &[12, 5, 4], &[13, 6, 7], &[14, 2, 0], &[15, 1, 3],
];

fn v3(x: f64, y: f64, z: f64) -> DVec3 {
    DVec3::new(x, y, z)
}

/// The vertices of J85, J88, J89 or J90 from their free parameters (each
/// template keeps the solid's mirror symmetries exactly), the faces, and a
/// symmetric starting guess good to about two decimals.
fn template(n: usize) -> (fn(&[f64]) -> Vec<DVec3>, &'static [&'static [usize]], Vec<f64>) {
    match n {
        85 => (
            |c: &[f64]| {
                let s = FRAC_1_SQRT_2;
                vec![
                    v3(c[3], 0.0, c[0]), v3(-c[3], 0.0, c[0]), v3(0.0, c[3], c[0]), v3(0.0, -c[3], c[0]),
                    v3(c[2], c[2], -c[0]), v3(c[2], -c[2], -c[0]), v3(-c[2], c[2], -c[0]), v3(-c[2], -c[2], -c[0]),
                    v3(s, 0.0, -c[1]), v3(-s, 0.0, -c[1]), v3(0.0, s, -c[1]), v3(0.0, -s, -c[1]),
                    v3(0.5, 0.5, c[1]), v3(0.5, -0.5, c[1]), v3(-0.5, 0.5, c[1]), v3(-0.5, -0.5, c[1]),
                ]
            },
            J85_FACES,
            vec![0.19, 0.68, 0.86, 1.21],
        ),
        88 => (
            |c: &[f64]| {
                vec![
                    v3(0.5, c[1], 0.0), v3(0.5, -c[1], 0.0), v3(-0.5, c[1], 0.0), v3(-0.5, -c[1], 0.0),
                    v3(c[6], 0.0, -c[0]), v3(-c[6], 0.0, -c[0]), v3(c[4], 0.0, c[2]), v3(-c[4], 0.0, c[2]),
                    v3(0.5, 0.0, -c[3]), v3(-0.5, 0.0, -c[3]), v3(0.0, 0.5, c[5]), v3(0.0, -0.5, c[5]),
                ]
            },
            J88_FACES,
            vec![0.18, 0.59, 0.72, 0.80, 0.85, 0.86, 1.28],
        ),
        89 => (
            |c: &[f64]| {
                vec![
                    v3(0.5, c[2], 0.0), v3(0.5, -c[2], 0.0), v3(-0.5, c[2], 0.0), v3(-0.5, -c[2], 0.0),
                    v3(0.5, 0.5, -c[5]), v3(0.5, -0.5, -c[5]), v3(-0.5, 0.5, -c[5]), v3(-0.5, -0.5, -c[5]),
                    v3(c[6], 0.0, -c[0]), v3(-c[6], 0.0, -c[0]), v3(c[3], 0.0, c[1]), v3(-c[3], 0.0, c[1]),
                    v3(0.0, 0.5, c[4]), v3(0.0, -0.5, c[4]),
                ]
            },
            J89_FACES,
            vec![0.35, 0.61, 0.72, 0.84, 0.84, 0.98, 1.10],
        ),
        90 => (
            |c: &[f64]| {
                vec![
                    v3(0.5, c[2], c[1]), v3(0.5, -c[2], c[1]), v3(-0.5, c[2], c[1]), v3(-0.5, -c[2], c[1]),
                    v3(c[2], 0.5, -c[1]), v3(c[2], -0.5, -c[1]), v3(-c[2], 0.5, -c[1]), v3(-c[2], -0.5, -c[1]),
                    v3(0.5, 0.0, c[3]), v3(-0.5, 0.0, c[3]), v3(0.0, 0.5, -c[3]), v3(0.0, -0.5, -c[3]),
                    v3(c[4], 0.0, c[0]), v3(-c[4], 0.0, c[0]), v3(0.0, c[4], -c[0]), v3(0.0, -c[4], -c[0]),
                ]
            },
            J90_FACES,
            vec![0.33, 0.46, 0.77, 1.10, 1.13],
        ),
        _ => unreachable!("only J85, J88, J89 and J90 are solved"),
    }
}

/// Solve J85, J88, J89 or J90: the vertices and the largest error left in
/// any edge or face diagonal.
fn solved(n: usize) -> (Vec<DVec3>, f64) {
    let (verts, faces, start) = template(n);
    solve(start, verts, faces)
}

/// Gauss–Newton over the free parameters `c` of a symmetric vertex set, on
/// every distance inside every face: edges 1 and the diagonals of the
/// regular polygon, which also hold each square flat.
fn solve(mut c: Vec<f64>, verts: fn(&[f64]) -> Vec<DVec3>, faces: &[&[usize]]) -> (Vec<DVec3>, f64) {
    let mut pairs: Vec<(usize, usize, f64)> = Vec::new();
    let mut seen = BTreeSet::new();
    for f in faces {
        let k = f.len();
        for i in 0..k {
            for j in i + 1..k {
                let s = (j - i).min(k - (j - i));
                let key = (f[i].min(f[j]), f[i].max(f[j]));
                if seen.insert(key) {
                    pairs.push((key.0, key.1, (PI * s as f64 / k as f64).sin() / (PI / k as f64).sin()));
                }
            }
        }
    }
    let res = |c: &[f64]| -> Vec<f64> {
        let v = verts(c);
        pairs.iter().map(|&(a, b, t)| (v[a] - v[b]).length_squared() - t * t).collect()
    };
    let n = c.len();
    let h = 1e-6;
    for _ in 0..40 {
        let r = res(&c);
        // The residuals are quadratic in c, so central differences are exact
        // up to rounding.
        let mut jac = vec![vec![0.0; n]; r.len()];
        for k in 0..n {
            let (mut cp, mut cm) = (c.clone(), c.clone());
            cp[k] += h;
            cm[k] -= h;
            let (rp, rm) = (res(&cp), res(&cm));
            for e in 0..r.len() {
                jac[e][k] = (rp[e] - rm[e]) / (2.0 * h);
            }
        }
        let mut a = vec![vec![0.0; n + 1]; n];
        for i in 0..n {
            for j in 0..n {
                a[i][j] = (0..r.len()).map(|e| jac[e][i] * jac[e][j]).sum();
            }
            a[i][n] = -(0..r.len()).map(|e| jac[e][i] * r[e]).sum::<f64>();
        }
        let dx = gauss(a);
        for k in 0..n {
            c[k] += dx[k];
        }
        if dx.iter().fold(0.0f64, |m, d| m.max(d.abs())) < 1e-15 {
            break;
        }
    }
    let v = verts(&c);
    let err = pairs.iter().map(|&(a, b, t)| ((v[a] - v[b]).length() - t).abs()).fold(0.0, f64::max);
    (v, err)
}

/// Solve a square system given as rows `[a | b]` by elimination with partial pivoting.
fn gauss(mut a: Vec<Vec<f64>>) -> Vec<f64> {
    let n = a.len();
    for col in 0..n {
        let piv = (col..n).max_by(|&i, &j| a[i][col].abs().total_cmp(&a[j][col].abs())).unwrap_or(col);
        a.swap(col, piv);
        let d = a[col][col];
        if d.abs() < 1e-300 {
            continue;
        }
        for row in col + 1..n {
            let f = a[row][col] / d;
            if f != 0.0 {
                for k in col..=n {
                    a[row][k] -= f * a[col][k];
                }
            }
        }
    }
    let mut x = vec![0.0; n];
    for i in (0..n).rev() {
        let s: f64 = (i + 1..n).map(|k| a[i][k] * x[k]).sum();
        x[i] = if a[i][i].abs() < 1e-300 { 0.0 } else { (a[i][n] - s) / a[i][i] };
    }
    x
}

// ---------------------------------------------------------------- the hull

/// The convex hull of points in convex position, with coplanar triangles
/// merged: every plane through three of the points that has all the others
/// on one side is a face, and its points, ordered round, are that face,
/// counter-clockwise seen from outside.
fn hull(pts: &[DVec3]) -> Polyhedron {
    let n = pts.len();
    assert!(n <= 128, "too many points for the hull");
    let c = pts.iter().copied().sum::<DVec3>() / n as f64;
    let scale = pts.iter().map(|p| (*p - c).length()).fold(0.0, f64::max).max(1e-12);
    let eps = 1e-9 * scale;
    let mut seen: HashSet<u128> = HashSet::new();
    let mut faces = Vec::new();
    for i in 0..n {
        for j in i + 1..n {
            for k in j + 1..n {
                let mut nrm = (pts[j] - pts[i]).cross(pts[k] - pts[i]);
                let l = nrm.length();
                if l < 1e-9 * scale * scale {
                    continue;
                }
                nrm /= l;
                if nrm.dot(pts[i] - c) < 0.0 {
                    nrm = -nrm;
                }
                let d = nrm.dot(pts[i]);
                if pts.iter().any(|p| nrm.dot(*p) - d > eps) {
                    continue;
                }
                let on: Vec<usize> = (0..n).filter(|&m| (nrm.dot(pts[m]) - d).abs() <= eps).collect();
                let mask = on.iter().fold(0u128, |m, &i| m | 1 << i);
                if !seen.insert(mask) {
                    continue;
                }
                let fc = on.iter().map(|&m| pts[m]).sum::<DVec3>() / on.len() as f64;
                let (u, v) = plane_basis(nrm);
                let mut ring: Vec<(f64, usize)> = on.iter().map(|&m| ((pts[m] - fc).dot(v).atan2((pts[m] - fc).dot(u)), m)).collect();
                ring.sort_by(|a, b| a.0.total_cmp(&b.0));
                faces.push(ring.into_iter().map(|(_, m)| m).collect());
            }
        }
    }
    Polyhedron::new(pts.to_vec(), faces)
}

// ------------------------------------------------------------------- tests

#[cfg(test)]
mod tests {
    use super::*;

    /// The standard table: (V, E, F, [triangles, squares, pentagons, hexagons, octagons, decagons]).
    const TABLE: [(usize, usize, usize, [usize; 6]); 92] = [
        (5, 8, 5, [4, 1, 0, 0, 0, 0]),
        (6, 10, 6, [5, 0, 1, 0, 0, 0]),
        (9, 15, 8, [4, 3, 0, 1, 0, 0]),
        (12, 20, 10, [4, 5, 0, 0, 1, 0]),
        (15, 25, 12, [5, 5, 1, 0, 0, 1]),
        (20, 35, 17, [10, 0, 6, 0, 0, 1]),
        (7, 12, 7, [4, 3, 0, 0, 0, 0]),
        (9, 16, 9, [4, 5, 0, 0, 0, 0]),
        (11, 20, 11, [5, 5, 1, 0, 0, 0]),
        (9, 20, 13, [12, 1, 0, 0, 0, 0]),
        (11, 25, 16, [15, 0, 1, 0, 0, 0]),
        (5, 9, 6, [6, 0, 0, 0, 0, 0]),
        (7, 15, 10, [10, 0, 0, 0, 0, 0]),
        (8, 15, 9, [6, 3, 0, 0, 0, 0]),
        (10, 20, 12, [8, 4, 0, 0, 0, 0]),
        (12, 25, 15, [10, 5, 0, 0, 0, 0]),
        (10, 24, 16, [16, 0, 0, 0, 0, 0]),
        (15, 27, 14, [4, 9, 0, 1, 0, 0]),
        (20, 36, 18, [4, 13, 0, 0, 1, 0]),
        (25, 45, 22, [5, 15, 1, 0, 0, 1]),
        (30, 55, 27, [10, 10, 6, 0, 0, 1]),
        (15, 33, 20, [16, 3, 0, 1, 0, 0]),
        (20, 44, 26, [20, 5, 0, 0, 1, 0]),
        (25, 55, 32, [25, 5, 1, 0, 0, 1]),
        (30, 65, 37, [30, 0, 6, 0, 0, 1]),
        (8, 14, 8, [4, 4, 0, 0, 0, 0]),
        (12, 24, 14, [8, 6, 0, 0, 0, 0]),
        (16, 32, 18, [8, 10, 0, 0, 0, 0]),
        (16, 32, 18, [8, 10, 0, 0, 0, 0]),
        (20, 40, 22, [10, 10, 2, 0, 0, 0]),
        (20, 40, 22, [10, 10, 2, 0, 0, 0]),
        (25, 50, 27, [15, 5, 7, 0, 0, 0]),
        (25, 50, 27, [15, 5, 7, 0, 0, 0]),
        (30, 60, 32, [20, 0, 12, 0, 0, 0]),
        (18, 36, 20, [8, 12, 0, 0, 0, 0]),
        (18, 36, 20, [8, 12, 0, 0, 0, 0]),
        (24, 48, 26, [8, 18, 0, 0, 0, 0]),
        (30, 60, 32, [10, 20, 2, 0, 0, 0]),
        (30, 60, 32, [10, 20, 2, 0, 0, 0]),
        (35, 70, 37, [15, 15, 7, 0, 0, 0]),
        (35, 70, 37, [15, 15, 7, 0, 0, 0]),
        (40, 80, 42, [20, 10, 12, 0, 0, 0]),
        (40, 80, 42, [20, 10, 12, 0, 0, 0]),
        (18, 42, 26, [20, 6, 0, 0, 0, 0]),
        (24, 56, 34, [24, 10, 0, 0, 0, 0]),
        (30, 70, 42, [30, 10, 2, 0, 0, 0]),
        (35, 80, 47, [35, 5, 7, 0, 0, 0]),
        (40, 90, 52, [40, 0, 12, 0, 0, 0]),
        (7, 13, 8, [6, 2, 0, 0, 0, 0]),
        (8, 17, 11, [10, 1, 0, 0, 0, 0]),
        (9, 21, 14, [14, 0, 0, 0, 0, 0]),
        (11, 19, 10, [4, 4, 2, 0, 0, 0]),
        (12, 23, 13, [8, 3, 2, 0, 0, 0]),
        (13, 22, 11, [4, 5, 0, 2, 0, 0]),
        (14, 26, 14, [8, 4, 0, 2, 0, 0]),
        (14, 26, 14, [8, 4, 0, 2, 0, 0]),
        (15, 30, 17, [12, 3, 0, 2, 0, 0]),
        (21, 35, 16, [5, 0, 11, 0, 0, 0]),
        (22, 40, 20, [10, 0, 10, 0, 0, 0]),
        (22, 40, 20, [10, 0, 10, 0, 0, 0]),
        (23, 45, 24, [15, 0, 9, 0, 0, 0]),
        (10, 20, 12, [10, 0, 2, 0, 0, 0]),
        (9, 15, 8, [5, 0, 3, 0, 0, 0]),
        (10, 18, 10, [7, 0, 3, 0, 0, 0]),
        (15, 27, 14, [8, 3, 0, 3, 0, 0]),
        (28, 48, 22, [12, 5, 0, 0, 5, 0]),
        (32, 60, 30, [16, 10, 0, 0, 4, 0]),
        (65, 105, 42, [25, 5, 1, 0, 0, 11]),
        (70, 120, 52, [30, 10, 2, 0, 0, 10]),
        (70, 120, 52, [30, 10, 2, 0, 0, 10]),
        (75, 135, 62, [35, 15, 3, 0, 0, 9]),
        (60, 120, 62, [20, 30, 12, 0, 0, 0]),
        (60, 120, 62, [20, 30, 12, 0, 0, 0]),
        (60, 120, 62, [20, 30, 12, 0, 0, 0]),
        (60, 120, 62, [20, 30, 12, 0, 0, 0]),
        (55, 105, 52, [15, 25, 11, 0, 0, 1]),
        (55, 105, 52, [15, 25, 11, 0, 0, 1]),
        (55, 105, 52, [15, 25, 11, 0, 0, 1]),
        (55, 105, 52, [15, 25, 11, 0, 0, 1]),
        (50, 90, 42, [10, 20, 10, 0, 0, 2]),
        (50, 90, 42, [10, 20, 10, 0, 0, 2]),
        (50, 90, 42, [10, 20, 10, 0, 0, 2]),
        (45, 75, 32, [5, 15, 9, 0, 0, 3]),
        (8, 18, 12, [12, 0, 0, 0, 0, 0]),
        (16, 40, 26, [24, 2, 0, 0, 0, 0]),
        (10, 22, 14, [12, 2, 0, 0, 0, 0]),
        (11, 26, 17, [16, 1, 0, 0, 0, 0]),
        (12, 28, 18, [16, 2, 0, 0, 0, 0]),
        (14, 33, 21, [18, 3, 0, 0, 0, 0]),
        (16, 38, 24, [20, 4, 0, 0, 0, 0]),
        (14, 26, 14, [8, 2, 4, 0, 0, 0]),
        (18, 36, 20, [13, 3, 3, 1, 0, 0]),
    ];

    #[test]
    fn ninety_two_named_specs() {
        let all = specs();
        assert_eq!(all.len(), 92);
        let mut names = HashSet::new();
        for (i, s) in all.iter().enumerate() {
            let n = i + 1;
            assert_eq!(s.id, format!("j{n}-{}", s.name.replace(' ', "-")), "J{n} id");
            assert!(s.aka.contains(&format!("J{n}").as_str()), "J{n} aka");
            assert!(names.insert(s.name), "J{n}: name used twice");
            assert_eq!(s.family, "Johnson solids");
            assert_eq!(s.kind, Kind::Space);
        }
    }

    /// Every solid: the standard counts, unit edges, regular faces, convex,
    /// a closed outward mesh, and not vertex-transitive (else it would be uniform).
    #[test]
    fn every_solid_is_its_johnson_solid() {
        let all = specs();
        for n in 1..=92 {
            let ph = solid(n);
            let (v, e, f, k) = TABLE[n - 1];
            assert_eq!(ph.verts.len(), v, "J{n} vertices");
            assert_eq!(ph.edges().len(), e, "J{n} edges");
            assert_eq!(ph.faces.len(), f, "J{n} faces");
            assert_eq!(kinds(&ph), k, "J{n} faces by kind");
            assert_eq!(ph.euler(), 2, "J{n} Euler");
            for [a, b] in ph.edges() {
                let l = (ph.verts[a] - ph.verts[b]).length();
                assert!((l - 1.0).abs() < 1e-9, "J{n}: edge {a}-{b} is {l}");
            }
            for fi in 0..ph.faces.len() {
                let p = ph.face_points(fi);
                let m = p.len();
                let want = PI - TAU / m as f64;
                for i in 0..m {
                    let (p0, p1, p2) = (p[(i + m - 1) % m], p[i], p[(i + 1) % m]);
                    assert!(((p2 - p1).length() - 1.0).abs() < 1e-9, "J{n}: face {fi} side");
                    let ang = (p0 - p1).angle_between(p2 - p1);
                    assert!((ang - want).abs() < 1e-9, "J{n}: face {fi} ({m} sides) angle {ang} not {want}");
                }
                let nrm = face_normal(&ph, fi);
                let c = face_center(&ph, fi);
                for q in &ph.verts {
                    assert!(nrm.dot(*q - c) <= 1e-9, "J{n}: not convex at face {fi}");
                }
            }
            let b = make(n, &P::defaults(&all[n - 1]));
            assert!(b.solid && b.kind == Kind::Space);
            let mut m = b.mesh.clone();
            m.weld(1e-9);
            assert_eq!(m.boundary_edges(), 0, "J{n}: open mesh");
            assert!(m.volume() > 0.0, "J{n}: mesh faces inward");
            assert!((m.volume() - ph.volume()).abs() < 1e-9, "J{n}: mesh volume");
            assert_eq!(b.lines.len(), e, "J{n}: one ink line per edge");
            let profile = |i: usize| {
                let mut d: Vec<f64> = ph.verts.iter().map(|q| (*q - ph.verts[i]).length()).collect();
                d.sort_by(f64::total_cmp);
                d
            };
            let first = profile(0);
            let varied = (1..v).any(|i| profile(i).iter().zip(&first).any(|(x, y)| (x - y).abs() > 1e-7));
            assert!(varied, "J{n}: every vertex looks alike, so it would be uniform");
        }
    }

    #[test]
    fn closed_forms_agree_with_the_coordinates() {
        for n in 1..=92 {
            let ph = solid(n);
            let (s, v) = area_closed(&kinds(&ph));
            assert!((v - ph.area()).abs() < 1e-9, "J{n}: area {s} = {v} but the faces give {}", ph.area());
            if let Some((s, v)) = volume_closed(n) {
                assert!((v - ph.volume()).abs() < 1e-9, "J{n}: volume {s} = {v} but the coordinates give {}", ph.volume());
            }
        }
        assert_eq!(area_closed(&[8, 6, 0, 0, 0, 0]).0, "(6 + 2√3)");
        assert_eq!(area_closed(&[25, 5, 1, 0, 0, 11]).0, "(5 + 25√3/4 + √(25 + 10√5)/4 + 55√(5 + 2√5)/2)");
        assert_eq!(wrap("1 + 2√2/3"), "(1 + 2√2/3)");
        assert_eq!(wrap("(5 + √5)/24"), "(5 + √5)/24");
    }

    #[test]
    fn no_two_are_congruent() {
        let shapes: Vec<Vec<f64>> = (1..=92)
            .map(|n| {
                let ph = solid(n);
                let mut d = Vec::new();
                for i in 0..ph.verts.len() {
                    for j in i + 1..ph.verts.len() {
                        d.push((ph.verts[i] - ph.verts[j]).length());
                    }
                }
                d.sort_by(f64::total_cmp);
                d
            })
            .collect();
        for a in 0..92 {
            for b in a + 1..92 {
                if shapes[a].len() == shapes[b].len() {
                    let differ = shapes[a].iter().zip(&shapes[b]).any(|(x, y)| (x - y).abs() > 1e-7);
                    assert!(differ, "J{} and J{} are congruent", a + 1, b + 1);
                }
            }
        }
    }

    #[test]
    fn numerical_solves_converge() {
        for n in SOLVED {
            let (_, err) = solved(n);
            eprintln!("J{n}: largest edge or diagonal error {err:.1e}");
            assert!(err < 1e-13, "J{n}: edge error {err}");
        }
    }

    /// Run with `--nocapture` to see the slowest default build.
    #[test]
    fn default_builds_are_quick() {
        let all = specs();
        let mut slowest = (0.0, 0);
        for n in 1..=92 {
            let t = std::time::Instant::now();
            let _ = make(n, &P::defaults(&all[n - 1]));
            let ms = t.elapsed().as_secs_f64() * 1e3;
            if ms > slowest.0 {
                slowest = (ms, n);
            }
        }
        eprintln!("slowest default build: J{} in {:.2} ms", slowest.1, slowest.0);
        assert!(slowest.0 < 400.0);
    }

    #[test]
    fn edge_length_scales_everything() {
        let all = specs();
        let one = make(37, &P::defaults(&all[36]));
        let two = make(37, &P::with(&all[36], &[("a", 2.0)]));
        let fact = |b: &Built, l: &str| b.facts.iter().find(|f| f.label == l).and_then(|f| f.value).unwrap();
        assert!((fact(&two, "Volume") - 8.0 * fact(&one, "Volume")).abs() < 1e-9);
        assert!((fact(&two, "Surface area") - 4.0 * fact(&one, "Surface area")).abs() < 1e-9);
        assert!((two.mesh.volume() - 8.0 * one.mesh.volume()).abs() < 1e-9);
        for l in &two.lines {
            assert!(((l.pts[1] - l.pts[0]).length() - 2.0).abs() < 1e-9);
        }
    }
}
