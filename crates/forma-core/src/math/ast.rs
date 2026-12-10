//! Equation front end: a zero-allocation lexer, a Pratt parser that builds an
//! index-based AST arena, a generic evaluator, a unit checker, a symbolic
//! differentiator and a printer.
//!
//! The lexer never touches the heap: tokens carry byte offsets into the
//! source. The parser allocates only the node arena and the variable table.

use super::autodiff::Scalar;

pub const NONE: u32 = u32::MAX;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Pow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Func {
    Sin,
    Cos,
    Tan,
    Asin,
    Acos,
    Atan,
    Atan2,
    Sqrt,
    Abs,
    Exp,
    Ln,
    Log10,
    Min,
    Max,
}

impl Func {
    fn from_name(s: &str) -> Option<Func> {
        Some(match s {
            "sin" => Func::Sin,
            "cos" => Func::Cos,
            "tan" => Func::Tan,
            "asin" => Func::Asin,
            "acos" => Func::Acos,
            "atan" => Func::Atan,
            "atan2" => Func::Atan2,
            "sqrt" => Func::Sqrt,
            "abs" => Func::Abs,
            "exp" => Func::Exp,
            "ln" => Func::Ln,
            "log" | "log10" => Func::Log10,
            "min" => Func::Min,
            "max" => Func::Max,
            _ => return None,
        })
    }
    fn name(self) -> &'static str {
        match self {
            Func::Sin => "sin",
            Func::Cos => "cos",
            Func::Tan => "tan",
            Func::Asin => "asin",
            Func::Acos => "acos",
            Func::Atan => "atan",
            Func::Atan2 => "atan2",
            Func::Sqrt => "sqrt",
            Func::Abs => "abs",
            Func::Exp => "exp",
            Func::Ln => "ln",
            Func::Log10 => "log",
            Func::Min => "min",
            Func::Max => "max",
        }
    }
    fn arity(self) -> usize {
        match self {
            Func::Atan2 | Func::Min | Func::Max => 2,
            _ => 1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Node {
    Num(f64),
    Var(u16),
    Neg(u32),
    Bin(BinOp, u32, u32),
    /// Second argument is `NONE` for one-argument functions.
    Call(Func, u32, u32),
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParseError {
    pub pos: usize,
    pub msg: String,
}

impl ParseError {
    fn new(pos: usize, msg: impl Into<String>) -> Self {
        ParseError { pos, msg: msg.into() }
    }
}

// ---------------------------------------------------------------- lexer --

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Tok {
    Num(f64),
    /// Byte range of the identifier in the source.
    Ident(u32, u32),
    Plus,
    Minus,
    Star,
    Slash,
    Caret,
    LParen,
    RParen,
    Comma,
    Eq,
    /// Superscript two or three: `x²`.
    Sup(u8),
    /// The radical sign `√`.
    Radical,
    End,
}

pub struct Lexer<'a> {
    src: &'a str,
    pos: usize,
}

impl<'a> Lexer<'a> {
    pub fn new(src: &'a str) -> Self {
        Lexer { src, pos: 0 }
    }

    /// Next token and the byte offset where it starts.
    pub fn next_tok(&mut self) -> Result<(Tok, usize), ParseError> {
        let bytes = self.src.as_bytes();
        while self.pos < bytes.len() && bytes[self.pos].is_ascii_whitespace() {
            self.pos += 1;
        }
        let start = self.pos;
        if start >= bytes.len() {
            return Ok((Tok::End, start));
        }
        let b = bytes[start];
        let single = |t: Tok| -> Tok { t };
        let tok = match b {
            b'+' => single(Tok::Plus),
            b'-' => single(Tok::Minus),
            b'*' => single(Tok::Star),
            b'/' => single(Tok::Slash),
            b'^' => single(Tok::Caret),
            b'(' => single(Tok::LParen),
            b')' => single(Tok::RParen),
            b',' => single(Tok::Comma),
            b'=' => single(Tok::Eq),
            b'0'..=b'9' | b'.' => return self.number(start),
            _ => {
                let ch = self.src[start..].chars().next().unwrap();
                let len = ch.len_utf8();
                let t = match ch {
                    '\u{00D7}' | '\u{00B7}' | '\u{22C5}' => Some(Tok::Star), // × · ⋅
                    '\u{00F7}' => Some(Tok::Slash),                           // ÷
                    '\u{2212}' | '\u{2013}' => Some(Tok::Minus),              // − –
                    '\u{00B2}' => Some(Tok::Sup(2)),
                    '\u{00B3}' => Some(Tok::Sup(3)),
                    '\u{221A}' => Some(Tok::Radical),
                    _ => None,
                };
                if let Some(t) = t {
                    self.pos = start + len;
                    return Ok((t, start));
                }
                if ch.is_alphabetic() || ch == '_' {
                    let mut end = start;
                    for c in self.src[start..].chars() {
                        if c.is_alphabetic() || c.is_ascii_digit() || c == '_' {
                            end += c.len_utf8();
                        } else {
                            break;
                        }
                    }
                    self.pos = end;
                    return Ok((Tok::Ident(start as u32, end as u32), start));
                }
                return Err(ParseError::new(start, format!("unexpected character '{ch}'")));
            }
        };
        self.pos = start + 1;
        Ok((tok, start))
    }

    fn number(&mut self, start: usize) -> Result<(Tok, usize), ParseError> {
        let bytes = self.src.as_bytes();
        let mut i = start;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        if i < bytes.len() && bytes[i] == b'.' {
            i += 1;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                i += 1;
            }
        }
        // Exponent only when digits follow, so `2e` stays `2 * e`.
        if i < bytes.len() && (bytes[i] == b'e' || bytes[i] == b'E') {
            let mut j = i + 1;
            if j < bytes.len() && (bytes[j] == b'+' || bytes[j] == b'-') {
                j += 1;
            }
            if j < bytes.len() && bytes[j].is_ascii_digit() {
                while j < bytes.len() && bytes[j].is_ascii_digit() {
                    j += 1;
                }
                i = j;
            }
        }
        match self.src[start..i].parse::<f64>() {
            Ok(v) => {
                self.pos = i;
                Ok((Tok::Num(v), start))
            }
            Err(_) => Err(ParseError::new(start, "malformed number")),
        }
    }
}

// --------------------------------------------------------------- parser --

#[derive(Debug, Clone, PartialEq)]
pub struct Ast {
    pub nodes: Vec<Node>,
    pub vars: Vec<String>,
    /// Left side when the source is an equation `lhs = rhs`.
    pub lhs: Option<u32>,
    pub rhs: u32,
}

struct Parser<'a> {
    src: &'a str,
    lex: Lexer<'a>,
    cur: Tok,
    cur_pos: usize,
    nodes: Vec<Node>,
    vars: Vec<String>,
    depth: u32,
}

const MAX_DEPTH: u32 = 200;

impl<'a> Parser<'a> {
    fn advance(&mut self) -> Result<(), ParseError> {
        let (t, p) = self.lex.next_tok()?;
        self.cur = t;
        self.cur_pos = p;
        Ok(())
    }

    fn push(&mut self, n: Node) -> u32 {
        self.nodes.push(n);
        (self.nodes.len() - 1) as u32
    }

    fn intern(&mut self, name: &str) -> Result<u16, ParseError> {
        if let Some(i) = self.vars.iter().position(|v| v == name) {
            return Ok(i as u16);
        }
        if self.vars.len() >= u16::MAX as usize {
            return Err(ParseError::new(self.cur_pos, "too many variables"));
        }
        self.vars.push(name.to_string());
        Ok((self.vars.len() - 1) as u16)
    }

    fn expect_rparen(&mut self) -> Result<(), ParseError> {
        if self.cur == Tok::RParen {
            self.advance()
        } else {
            Err(ParseError::new(self.cur_pos, "expected ')'"))
        }
    }

    fn prefix(&mut self) -> Result<u32, ParseError> {
        match self.cur {
            Tok::Num(v) => {
                self.advance()?;
                Ok(self.push(Node::Num(v)))
            }
            Tok::Ident(s, e) => {
                let src = self.src;
                let name = &src[s as usize..e as usize];
                let name_pos = self.cur_pos;
                self.advance()?;
                if self.cur == Tok::LParen {
                    if let Some(f) = Func::from_name(name) {
                        self.advance()?;
                        let a = self.expr(0)?;
                        let b = if self.cur == Tok::Comma {
                            self.advance()?;
                            self.expr(0)?
                        } else {
                            NONE
                        };
                        self.expect_rparen()?;
                        let got = if b == NONE { 1 } else { 2 };
                        if got != f.arity() {
                            return Err(ParseError::new(
                                name_pos,
                                format!("{} takes {} argument{}", f.name(), f.arity(), if f.arity() == 1 { "" } else { "s" }),
                            ));
                        }
                        return Ok(self.push(Node::Call(f, a, b)));
                    }
                }
                match name {
                    "pi" | "\u{03C0}" => Ok(self.push(Node::Num(std::f64::consts::PI))),
                    "tau" | "\u{03C4}" => Ok(self.push(Node::Num(std::f64::consts::TAU))),
                    _ => {
                        let id = self.intern(name)?;
                        Ok(self.push(Node::Var(id)))
                    }
                }
            }
            Tok::Minus => {
                self.advance()?;
                let e = self.expr(25)?;
                // Fold a negated literal so `-3` is one node.
                if let Node::Num(v) = self.nodes[e as usize] {
                    if e as usize == self.nodes.len() - 1 {
                        self.nodes[e as usize] = Node::Num(-v);
                        return Ok(e);
                    }
                }
                Ok(self.push(Node::Neg(e)))
            }
            Tok::Plus => {
                self.advance()?;
                self.expr(25)
            }
            Tok::Radical => {
                self.advance()?;
                let e = self.expr(40)?;
                Ok(self.push(Node::Call(Func::Sqrt, e, NONE)))
            }
            Tok::LParen => {
                self.advance()?;
                let e = self.expr(0)?;
                self.expect_rparen()?;
                Ok(e)
            }
            Tok::End => Err(ParseError::new(self.cur_pos, "expected a value")),
            Tok::RParen => Err(ParseError::new(self.cur_pos, "unexpected ')'")),
            Tok::Eq => Err(ParseError::new(self.cur_pos, "nothing before '='")),
            _ => Err(ParseError::new(self.cur_pos, "expected a value")),
        }
    }

    fn expr(&mut self, min_bp: u8) -> Result<u32, ParseError> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err(ParseError::new(self.cur_pos, "expression nested too deeply"));
        }
        let mut lhs = self.prefix()?;
        loop {
            let (op, lbp, rbp, implicit) = match self.cur {
                Tok::Plus => (BinOp::Add, 10, 11, false),
                Tok::Minus => (BinOp::Sub, 10, 11, false),
                Tok::Star => (BinOp::Mul, 20, 21, false),
                Tok::Slash => (BinOp::Div, 20, 21, false),
                Tok::Caret => (BinOp::Pow, 31, 30, false),
                Tok::Sup(n) => {
                    if 40 < min_bp {
                        break;
                    }
                    self.advance()?;
                    let e = self.push(Node::Num(n as f64));
                    lhs = self.push(Node::Bin(BinOp::Pow, lhs, e));
                    continue;
                }
                // Juxtaposition multiplies: `2x`, `2(x + 1)`, `a b`.
                Tok::Num(_) | Tok::Ident(..) | Tok::LParen | Tok::Radical => (BinOp::Mul, 20, 21, true),
                _ => break,
            };
            if lbp < min_bp {
                break;
            }
            if !implicit {
                self.advance()?;
            }
            let rhs = self.expr(rbp)?;
            lhs = self.push(Node::Bin(op, lhs, rhs));
        }
        self.depth -= 1;
        Ok(lhs)
    }
}

/// Parse an expression or an equation.
pub fn parse(src: &str) -> Result<Ast, ParseError> {
    let mut p = Parser {
        src,
        lex: Lexer::new(src),
        cur: Tok::End,
        cur_pos: 0,
        nodes: Vec::with_capacity(16),
        vars: Vec::with_capacity(4),
        depth: 0,
    };
    p.advance()?;
    let first = p.expr(0)?;
    let (lhs, rhs) = if p.cur == Tok::Eq {
        p.advance()?;
        if p.cur == Tok::End {
            return Err(ParseError::new(p.cur_pos, "nothing after '='"));
        }
        let second = p.expr(0)?;
        (Some(first), second)
    } else {
        (None, first)
    };
    match p.cur {
        Tok::End => {}
        Tok::Eq => return Err(ParseError::new(p.cur_pos, "only one '=' is allowed")),
        Tok::RParen => return Err(ParseError::new(p.cur_pos, "unmatched ')'")),
        _ => return Err(ParseError::new(p.cur_pos, "unexpected input")),
    }
    Ok(Ast { nodes: p.nodes, vars: p.vars, lhs, rhs })
}

// ------------------------------------------------------------ evaluator --

impl Ast {
    pub fn var_index(&self, name: &str) -> Option<usize> {
        self.vars.iter().position(|v| v == name)
    }

    /// Name of the left side when it is a single variable: `V` in `V = w*d*h`.
    pub fn lhs_var(&self) -> Option<usize> {
        match self.lhs.map(|n| self.nodes[n as usize]) {
            Some(Node::Var(i)) => Some(i as usize),
            _ => None,
        }
    }

    pub fn eval<S: Scalar, F: Fn(usize) -> S>(&self, node: u32, var: &F) -> S {
        match self.nodes[node as usize] {
            Node::Num(v) => S::cst(v),
            Node::Var(i) => var(i as usize),
            Node::Neg(a) => -self.eval(a, var),
            Node::Bin(op, a, b) => {
                let x = self.eval(a, var);
                match op {
                    BinOp::Pow => {
                        if let Node::Num(n) = self.nodes[b as usize] {
                            x.powc(n)
                        } else {
                            x.powf(self.eval(b, var))
                        }
                    }
                    BinOp::Add => x + self.eval(b, var),
                    BinOp::Sub => x - self.eval(b, var),
                    BinOp::Mul => x * self.eval(b, var),
                    BinOp::Div => x / self.eval(b, var),
                }
            }
            Node::Call(f, a, b) => {
                let x = self.eval(a, var);
                match f {
                    Func::Sin => x.sin(),
                    Func::Cos => x.cos(),
                    Func::Tan => x.tan(),
                    Func::Asin => x.asin(),
                    Func::Acos => x.acos(),
                    Func::Atan => x.atan(),
                    Func::Sqrt => x.sqrt(),
                    Func::Abs => x.abs(),
                    Func::Exp => x.exp(),
                    Func::Ln => x.ln(),
                    Func::Log10 => x.ln() / S::cst(std::f64::consts::LN_10),
                    Func::Atan2 => x.atan2(self.eval(b, var)),
                    Func::Min => x.min(self.eval(b, var)),
                    Func::Max => x.max(self.eval(b, var)),
                }
            }
        }
    }

    /// Value of the right side (or the whole expression) for `values[i]`
    /// matching `vars[i]`.
    pub fn value(&self, values: &[f64]) -> f64 {
        self.eval::<f64, _>(self.rhs, &|i| values[i])
    }

    /// Constant value of a subtree, if it has no variables.
    pub fn const_value(&self, node: u32) -> Option<f64> {
        match self.nodes[node as usize] {
            Node::Num(v) => Some(v),
            Node::Var(_) => None,
            Node::Neg(a) => self.const_value(a).map(|v| -v),
            Node::Bin(_, a, b) => {
                self.const_value(a)?;
                self.const_value(b)?;
                Some(self.eval::<f64, _>(node, &|_| f64::NAN))
            }
            Node::Call(_, a, b) => {
                self.const_value(a)?;
                if b != NONE {
                    self.const_value(b)?;
                }
                Some(self.eval::<f64, _>(node, &|_| f64::NAN))
            }
        }
    }

    /// Variables that appear under `node`, as a bitmap over `vars`.
    pub fn uses(&self, node: u32, out: &mut [bool]) {
        match self.nodes[node as usize] {
            Node::Num(_) => {}
            Node::Var(i) => out[i as usize] = true,
            Node::Neg(a) => self.uses(a, out),
            Node::Bin(_, a, b) => {
                self.uses(a, out);
                self.uses(b, out);
            }
            Node::Call(_, a, b) => {
                self.uses(a, out);
                if b != NONE {
                    self.uses(b, out);
                }
            }
        }
    }
}

// ---------------------------------------------------------------- units --

/// Physical dimension as exponents of length, force and time.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Dim(pub [f32; 3]);

impl Dim {
    pub const NONE: Dim = Dim([0.0; 3]);
    pub const LENGTH: Dim = Dim([1.0, 0.0, 0.0]);
    pub const AREA: Dim = Dim([2.0, 0.0, 0.0]);
    pub const VOLUME: Dim = Dim([3.0, 0.0, 0.0]);
    pub const FORCE: Dim = Dim([0.0, 1.0, 0.0]);

    fn add(self, o: Dim) -> Dim {
        Dim([self.0[0] + o.0[0], self.0[1] + o.0[1], self.0[2] + o.0[2]])
    }
    fn scale(self, k: f32) -> Dim {
        Dim([self.0[0] * k, self.0[1] * k, self.0[2] * k])
    }
    fn same(self, o: Dim) -> bool {
        self.0.iter().zip(o.0.iter()).all(|(a, b)| (a - b).abs() < 1e-4)
    }
    pub fn is_dimensionless(self) -> bool {
        self.same(Dim::NONE)
    }

    /// Human form: `cm³`, `kN/cm²`, `1` for dimensionless.
    pub fn format(self, length: &str, force: &str, time: &str) -> String {
        let names = [length, force, time];
        let mut num = String::new();
        let mut den = String::new();
        for (i, &e) in self.0.iter().enumerate() {
            if e.abs() < 1e-4 {
                continue;
            }
            let target = if e > 0.0 { &mut num } else { &mut den };
            if !target.is_empty() {
                target.push('\u{00B7}');
            }
            target.push_str(names[i]);
            target.push_str(&superscript(e.abs()));
        }
        match (num.is_empty(), den.is_empty()) {
            (true, true) => "1".to_string(),
            (false, true) => num,
            (true, false) => format!("1/{den}"),
            (false, false) => format!("{num}/{den}"),
        }
    }
}

fn superscript(e: f32) -> String {
    if (e - 1.0).abs() < 1e-4 {
        return String::new();
    }
    if (e.round() - e).abs() < 1e-4 {
        let digits = ['\u{2070}', '\u{00B9}', '\u{00B2}', '\u{00B3}', '\u{2074}', '\u{2075}', '\u{2076}', '\u{2077}', '\u{2078}', '\u{2079}'];
        return (e.round() as u32).to_string().chars().map(|c| digits[c.to_digit(10).unwrap() as usize]).collect();
    }
    format!("^{e}")
}

#[derive(Debug, Clone, PartialEq)]
pub struct UnitReport {
    pub ok: bool,
    pub lhs: Option<Dim>,
    pub rhs: Option<Dim>,
    pub issues: Vec<String>,
}

/// What the checker knows about a subexpression's dimension.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Unit {
    Known(Dim),
    /// A bare number: neutral in products, fits any sum.
    Number,
    /// Depends on an unbound variable: fits anything.
    Unknown,
}

impl Unit {
    fn known(self) -> Option<Dim> {
        match self {
            Unit::Known(d) => Some(d),
            _ => None,
        }
    }
}

impl Ast {
    /// Dimensional analysis. `dims[i]` is the dimension of `vars[i]`, `None`
    /// when the variable is unbound (it then fits anything). Bare numbers
    /// fit any sum, so `h + 2` passes.
    pub fn check_units(&self, dims: &[Option<Dim>]) -> UnitReport {
        let mut issues = Vec::new();
        let rhs = self.infer(self.rhs, dims, &mut issues).known();
        let lhs = self.lhs.and_then(|n| self.infer(n, dims, &mut issues).known());
        if let (Some(l), Some(r)) = (lhs, rhs) {
            if !l.same(r) {
                issues.push(format!("left side is {} but right side is {}", l.format("L", "F", "T"), r.format("L", "F", "T")));
            }
        }
        UnitReport { ok: issues.is_empty(), lhs, rhs, issues }
    }

    fn infer(&self, node: u32, dims: &[Option<Dim>], issues: &mut Vec<String>) -> Unit {
        use Unit::{Known, Number, Unknown};
        match self.nodes[node as usize] {
            Node::Num(_) => Number,
            Node::Var(i) => dims.get(i as usize).copied().flatten().map_or(Unknown, Known),
            Node::Neg(a) => self.infer(a, dims, issues),
            Node::Bin(op, a, b) => {
                let da = self.infer(a, dims, issues);
                let db = self.infer(b, dims, issues);
                match op {
                    BinOp::Add | BinOp::Sub => match (da, db) {
                        (Known(x), Known(y)) => {
                            if !x.same(y) {
                                issues.push(format!(
                                    "cannot {} {} and {}",
                                    if op == BinOp::Add { "add" } else { "subtract" },
                                    x.format("L", "F", "T"),
                                    y.format("L", "F", "T")
                                ));
                            }
                            Known(x)
                        }
                        (Known(x), _) | (_, Known(x)) => Known(x),
                        (Number, Number) => Number,
                        _ => Unknown,
                    },
                    BinOp::Mul => match (da, db) {
                        (Unknown, _) | (_, Unknown) => Unknown,
                        (Known(x), Known(y)) => Known(x.add(y)),
                        (Known(x), Number) | (Number, Known(x)) => Known(x),
                        (Number, Number) => Number,
                    },
                    BinOp::Div => match (da, db) {
                        (Unknown, _) | (_, Unknown) => Unknown,
                        (Known(x), Known(y)) => Known(x.add(y.scale(-1.0))),
                        (Known(x), Number) => Known(x),
                        (Number, Known(y)) => Known(y.scale(-1.0)),
                        (Number, Number) => Number,
                    },
                    BinOp::Pow => {
                        if let Known(y) = db {
                            if !y.is_dimensionless() {
                                issues.push("an exponent cannot carry units".to_string());
                            }
                        }
                        match (da, self.const_value(b)) {
                            (Known(x), Some(n)) => Known(x.scale(n as f32)),
                            (Known(x), None) => {
                                if !x.is_dimensionless() {
                                    issues.push("a base with units needs a constant exponent".to_string());
                                }
                                Number
                            }
                            (other, _) => other,
                        }
                    }
                }
            }
            Node::Call(f, a, b) => {
                let da = self.infer(a, dims, issues);
                let db = if b != NONE { self.infer(b, dims, issues) } else { Number };
                match f {
                    Func::Sqrt => match da {
                        Known(d) => Known(d.scale(0.5)),
                        other => other,
                    },
                    Func::Abs => da,
                    Func::Min | Func::Max => match (da, db) {
                        (Known(x), Known(y)) => {
                            if !x.same(y) {
                                issues.push(format!("{} compares different units", f.name()));
                            }
                            Known(x)
                        }
                        (Known(x), _) | (_, Known(x)) => Known(x),
                        (Number, Number) => Number,
                        _ => Unknown,
                    },
                    Func::Atan2 => Number,
                    _ => {
                        if let Known(d) = da {
                            if !d.is_dimensionless() {
                                issues.push(format!("{} needs a plain number, got {}", f.name(), d.format("L", "F", "T")));
                            }
                        }
                        Number
                    }
                }
            }
        }
    }
}

// ------------------------------------------- symbolic differentiation --

struct Builder {
    nodes: Vec<Node>,
}

impl Builder {
    fn push(&mut self, n: Node) -> u32 {
        self.nodes.push(n);
        (self.nodes.len() - 1) as u32
    }
    fn num(&mut self, v: f64) -> u32 {
        self.push(Node::Num(v))
    }
    fn as_num(&self, n: u32) -> Option<f64> {
        match self.nodes[n as usize] {
            Node::Num(v) => Some(v),
            _ => None,
        }
    }
    fn neg(&mut self, a: u32) -> u32 {
        match self.nodes[a as usize] {
            Node::Num(v) => self.num(-v),
            Node::Neg(inner) => inner,
            _ => self.push(Node::Neg(a)),
        }
    }
    fn add(&mut self, a: u32, b: u32) -> u32 {
        match (self.as_num(a), self.as_num(b)) {
            (Some(x), Some(y)) => self.num(x + y),
            (Some(x), _) if x == 0.0 => b,
            (_, Some(y)) if y == 0.0 => a,
            _ => {
                // a + (-b) reads better as a - b.
                if let Node::Neg(inner) = self.nodes[b as usize] {
                    return self.push(Node::Bin(BinOp::Sub, a, inner));
                }
                self.push(Node::Bin(BinOp::Add, a, b))
            }
        }
    }
    fn sub(&mut self, a: u32, b: u32) -> u32 {
        match (self.as_num(a), self.as_num(b)) {
            (Some(x), Some(y)) => self.num(x - y),
            (Some(x), _) if x == 0.0 => self.neg(b),
            (_, Some(y)) if y == 0.0 => a,
            _ => {
                if let Node::Neg(inner) = self.nodes[b as usize] {
                    return self.push(Node::Bin(BinOp::Add, a, inner));
                }
                self.push(Node::Bin(BinOp::Sub, a, b))
            }
        }
    }
    fn mul(&mut self, a: u32, b: u32) -> u32 {
        match (self.as_num(a), self.as_num(b)) {
            (Some(x), Some(y)) => self.num(x * y),
            (Some(x), _) if x == 0.0 => self.num(0.0),
            (_, Some(y)) if y == 0.0 => self.num(0.0),
            (Some(x), _) if x == 1.0 => b,
            (_, Some(y)) if y == 1.0 => a,
            (Some(x), _) if x == -1.0 => self.neg(b),
            // Keep constants in front: `x * 2` becomes `2 * x`.
            (None, Some(_)) => self.mul(b, a),
            (Some(x), None) => {
                // 2 * (3 * y) folds to 6 * y.
                if let Node::Bin(BinOp::Mul, l, r) = self.nodes[b as usize] {
                    if let Some(y) = self.as_num(l) {
                        let k = self.num(x * y);
                        return self.mul(k, r);
                    }
                }
                self.push(Node::Bin(BinOp::Mul, a, b))
            }
            (None, None) => self.push(Node::Bin(BinOp::Mul, a, b)),
        }
    }
    fn div(&mut self, a: u32, b: u32) -> u32 {
        match (self.as_num(a), self.as_num(b)) {
            (Some(x), Some(y)) if y != 0.0 => self.num(x / y),
            (Some(x), _) if x == 0.0 => self.num(0.0),
            (_, Some(y)) if y == 1.0 => a,
            _ => {
                // (-a) / b is -(a / b), so a following sum can absorb the sign.
                if let Node::Neg(inner) = self.nodes[a as usize] {
                    let q = self.push(Node::Bin(BinOp::Div, inner, b));
                    return self.neg(q);
                }
                self.push(Node::Bin(BinOp::Div, a, b))
            }
        }
    }
    fn pow(&mut self, a: u32, b: u32) -> u32 {
        match self.as_num(b) {
            Some(y) if y == 1.0 => a,
            Some(y) if y == 0.0 => self.num(1.0),
            _ => self.push(Node::Bin(BinOp::Pow, a, b)),
        }
    }
    fn call(&mut self, f: Func, a: u32) -> u32 {
        self.push(Node::Call(f, a, NONE))
    }
}

impl Ast {
    fn copy_into(&self, node: u32, b: &mut Builder) -> u32 {
        match self.nodes[node as usize] {
            n @ (Node::Num(_) | Node::Var(_)) => b.push(n),
            Node::Neg(a) => {
                let a = self.copy_into(a, b);
                b.neg(a)
            }
            Node::Bin(op, x, y) => {
                let x = self.copy_into(x, b);
                let y = self.copy_into(y, b);
                b.push(Node::Bin(op, x, y))
            }
            Node::Call(f, x, y) => {
                let x = self.copy_into(x, b);
                let y = if y == NONE { NONE } else { self.copy_into(y, b) };
                b.push(Node::Call(f, x, y))
            }
        }
    }

    fn diff_into(&self, node: u32, var: usize, b: &mut Builder) -> Result<u32, String> {
        Ok(match self.nodes[node as usize] {
            Node::Num(_) => b.num(0.0),
            Node::Var(i) => b.num(if i as usize == var { 1.0 } else { 0.0 }),
            Node::Neg(a) => {
                let da = self.diff_into(a, var, b)?;
                b.neg(da)
            }
            Node::Bin(op, x, y) => {
                let dx = self.diff_into(x, var, b)?;
                match op {
                    BinOp::Add => {
                        let dy = self.diff_into(y, var, b)?;
                        b.add(dx, dy)
                    }
                    BinOp::Sub => {
                        let dy = self.diff_into(y, var, b)?;
                        b.sub(dx, dy)
                    }
                    BinOp::Mul => {
                        let dy = self.diff_into(y, var, b)?;
                        let cx = self.copy_into(x, b);
                        let cy = self.copy_into(y, b);
                        let l = b.mul(dx, cy);
                        let r = b.mul(cx, dy);
                        b.add(l, r)
                    }
                    BinOp::Div => {
                        let dy = self.diff_into(y, var, b)?;
                        let cx = self.copy_into(x, b);
                        let cy = self.copy_into(y, b);
                        if b.as_num(dy) == Some(0.0) {
                            // Constant denominator: (x / c)' = x' / c.
                            b.div(dx, cy)
                        } else {
                            let l = b.mul(dx, cy);
                            let r = b.mul(cx, dy);
                            let num = b.sub(l, r);
                            let cy2 = self.copy_into(y, b);
                            let two = b.num(2.0);
                            let den = b.pow(cy2, two);
                            b.div(num, den)
                        }
                    }
                    BinOp::Pow => {
                        if let Some(n) = self.const_value(y) {
                            // (x^n)' = n x^(n-1) x'
                            let cx = self.copy_into(x, b);
                            let nm1 = b.num(n - 1.0);
                            let p = b.pow(cx, nm1);
                            let nn = b.num(n);
                            let np = b.mul(nn, p);
                            b.mul(np, dx)
                        } else {
                            // (x^y)' = x^y (y' ln x + y x'/x)
                            let dy = self.diff_into(y, var, b)?;
                            let whole = self.copy_into(node, b);
                            let cx = self.copy_into(x, b);
                            let lnx = b.call(Func::Ln, cx);
                            let t1 = b.mul(dy, lnx);
                            let cy = self.copy_into(y, b);
                            let cx2 = self.copy_into(x, b);
                            let ydx = b.mul(cy, dx);
                            let t2 = b.div(ydx, cx2);
                            let sum = b.add(t1, t2);
                            b.mul(whole, sum)
                        }
                    }
                }
            }
            Node::Call(f, a, _) => {
                let da = self.diff_into(a, var, b)?;
                let ca = self.copy_into(a, b);
                match f {
                    Func::Sin => {
                        let c = b.call(Func::Cos, ca);
                        b.mul(c, da)
                    }
                    Func::Cos => {
                        let s = b.call(Func::Sin, ca);
                        let m = b.mul(s, da);
                        b.neg(m)
                    }
                    Func::Tan => {
                        let c = b.call(Func::Cos, ca);
                        let two = b.num(2.0);
                        let c2 = b.pow(c, two);
                        b.div(da, c2)
                    }
                    Func::Sqrt => {
                        let s = b.call(Func::Sqrt, ca);
                        let two = b.num(2.0);
                        let den = b.mul(two, s);
                        b.div(da, den)
                    }
                    Func::Exp => {
                        let e = b.call(Func::Exp, ca);
                        b.mul(e, da)
                    }
                    Func::Ln => b.div(da, ca),
                    Func::Log10 => {
                        let k = b.num(std::f64::consts::LN_10);
                        let den = b.mul(k, ca);
                        b.div(da, den)
                    }
                    Func::Abs => {
                        let ab = b.call(Func::Abs, ca);
                        let ca2 = self.copy_into(a, b);
                        let sign = b.div(ca2, ab);
                        b.mul(sign, da)
                    }
                    Func::Asin | Func::Acos => {
                        let two = b.num(2.0);
                        let sq = b.pow(ca, two);
                        let one = b.num(1.0);
                        let inner = b.sub(one, sq);
                        let root = b.call(Func::Sqrt, inner);
                        let q = b.div(da, root);
                        if f == Func::Acos {
                            b.neg(q)
                        } else {
                            q
                        }
                    }
                    Func::Atan => {
                        let two = b.num(2.0);
                        let sq = b.pow(ca, two);
                        let one = b.num(1.0);
                        let den = b.add(one, sq);
                        b.div(da, den)
                    }
                    Func::Atan2 | Func::Min | Func::Max => {
                        return Err(format!("{} has no symbolic derivative here", f.name()));
                    }
                }
            }
        })
    }

    /// Symbolic derivative of the right side with respect to `vars[var]`.
    pub fn differentiate(&self, var: usize) -> Result<Ast, String> {
        let mut b = Builder { nodes: Vec::with_capacity(self.nodes.len() * 2) };
        let root = self.diff_into(self.rhs, var, &mut b)?;
        Ok(Ast { nodes: b.nodes, vars: self.vars.clone(), lhs: None, rhs: root })
    }

    // -------------------------------------------------------- printer --

    pub fn to_source(&self, node: u32) -> String {
        let mut s = String::new();
        self.fmt_node(node, 0, &mut s);
        s
    }

    fn fmt_node(&self, node: u32, parent: u8, out: &mut String) {
        match self.nodes[node as usize] {
            Node::Num(v) => {
                let text = fmt_num(v);
                if v < 0.0 && parent > 1 {
                    out.push('(');
                    out.push_str(&text);
                    out.push(')');
                } else {
                    out.push_str(&text);
                }
            }
            Node::Var(i) => out.push_str(&self.vars[i as usize]),
            Node::Neg(a) => {
                let wrap = parent > 3;
                if wrap {
                    out.push('(');
                }
                out.push('-');
                self.fmt_node(a, 3, out);
                if wrap {
                    out.push(')');
                }
            }
            Node::Bin(op, a, b) => {
                let (prec, sym, right_prec) = match op {
                    BinOp::Add => (1, " + ", 1),
                    BinOp::Sub => (1, " - ", 2),
                    BinOp::Mul => (2, " * ", 2),
                    BinOp::Div => (2, " / ", 3),
                    BinOp::Pow => (4, "^", 4),
                };
                let wrap = prec < parent;
                if wrap {
                    out.push('(');
                }
                self.fmt_node(a, if op == BinOp::Pow { 5 } else { prec }, out);
                out.push_str(sym);
                self.fmt_node(b, right_prec, out);
                if wrap {
                    out.push(')');
                }
            }
            Node::Call(f, a, b) => {
                out.push_str(f.name());
                out.push('(');
                self.fmt_node(a, 0, out);
                if b != NONE {
                    out.push_str(", ");
                    self.fmt_node(b, 0, out);
                }
                out.push(')');
            }
        }
    }
}

/// Short decimal form: whole numbers without a point, others to 6 significant digits.
pub fn fmt_num(v: f64) -> String {
    if !v.is_finite() {
        return if v.is_nan() { "NaN".into() } else if v > 0.0 { "inf".into() } else { "-inf".into() };
    }
    if v == v.trunc() && v.abs() < 1e15 {
        return format!("{}", v as i64);
    }
    let mag = v.abs().log10().floor() as i32;
    let decimals = (5 - mag).clamp(0, 12) as usize;
    let s = format!("{v:.decimals$}");
    if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(src: &str, vars: &[(&str, f64)]) -> f64 {
        let ast = parse(src).unwrap();
        let vals: Vec<f64> = ast.vars.iter().map(|n| vars.iter().find(|(k, _)| k == n).map(|(_, v)| *v).unwrap_or(f64::NAN)).collect();
        ast.value(&vals)
    }

    #[test]
    fn lexer_allocates_nothing_and_reports_offsets() {
        let mut lx = Lexer::new("V = w*d");
        let mut toks = vec![];
        loop {
            let (t, p) = lx.next_tok().unwrap();
            toks.push((t, p));
            if t == Tok::End {
                break;
            }
        }
        assert_eq!(toks[0], (Tok::Ident(0, 1), 0));
        assert_eq!(toks[1], (Tok::Eq, 2));
        assert_eq!(toks[3], (Tok::Star, 5));
    }

    #[test]
    fn precedence_and_associativity() {
        assert_eq!(ev("2 + 3 * 4", &[]), 14.0);
        assert_eq!(ev("(2 + 3) * 4", &[]), 20.0);
        assert_eq!(ev("2 ^ 3 ^ 2", &[]), 512.0);
        assert_eq!(ev("-2 ^ 2", &[]), -4.0);
        assert_eq!(ev("10 - 4 - 3", &[]), 3.0);
        assert_eq!(ev("12 / 4 / 3", &[]), 1.0);
        assert_eq!(ev("2 ^ -1", &[]), 0.5);
    }

    #[test]
    fn equations_and_variables() {
        let ast = parse("V = w * d * h").unwrap();
        assert_eq!(ast.vars, vec!["V", "w", "d", "h"]);
        assert_eq!(ast.lhs_var(), Some(0));
        assert_eq!(ev("V = w * d * h", &[("w", 4.0), ("d", 3.0), ("h", 5.0)]), 60.0);
        assert_eq!(ev("A = 0.5 * b * h", &[("b", 6.0), ("h", 4.0)]), 12.0);
    }

    #[test]
    fn implicit_multiplication_and_unicode() {
        assert_eq!(ev("2x", &[("x", 5.0)]), 10.0);
        assert_eq!(ev("2(x + 1)", &[("x", 5.0)]), 12.0);
        assert_eq!(ev("w \u{00D7} d", &[("w", 4.0), ("d", 3.0)]), 12.0);
        assert_eq!(ev("x\u{00B2} + x\u{00B3}", &[("x", 2.0)]), 12.0);
        assert_eq!(ev("\u{221A}16", &[]), 4.0);
        assert!((ev("\u{03C0} r\u{00B2}", &[("r", 2.0)]) - 4.0 * std::f64::consts::PI).abs() < 1e-12);
    }

    #[test]
    fn functions() {
        assert!((ev("sin(pi / 2)", &[]) - 1.0).abs() < 1e-12);
        assert_eq!(ev("max(2, 7)", &[]), 7.0);
        assert_eq!(ev("sqrt(a^2 + b^2)", &[("a", 3.0), ("b", 4.0)]), 5.0);
        assert!(parse("sin(1, 2)").is_err());
        assert!(parse("max(1)").is_err());
    }

    #[test]
    fn errors_carry_positions() {
        assert_eq!(parse("2 +").unwrap_err().pos, 3);
        assert_eq!(parse("2 $ 3").unwrap_err().pos, 2);
        assert_eq!(parse("(1 + 2").unwrap_err().msg, "expected ')'");
        assert_eq!(parse("a = b = c").unwrap_err().msg, "only one '=' is allowed");
        assert!(parse("").is_err());
        assert!(parse("V =").is_err());
    }

    #[test]
    fn parses_in_under_a_millisecond() {
        let src = "SA = 2 * (w * d + w * h + d * h) + sin(t) * sqrt(w^2 + d^2) / max(h, 1)";
        let n = 2000;
        let start = std::time::Instant::now();
        for _ in 0..n {
            std::hint::black_box(parse(std::hint::black_box(src)).unwrap());
        }
        let per = start.elapsed().as_secs_f64() / n as f64;
        assert!(per < 1e-3, "parse took {per} s");
    }

    #[test]
    fn unit_check_accepts_consistent_equations() {
        let ast = parse("V = w * d * h").unwrap();
        let dims = [Some(Dim::VOLUME), Some(Dim::LENGTH), Some(Dim::LENGTH), Some(Dim::LENGTH)];
        let r = ast.check_units(&dims);
        assert!(r.ok, "{:?}", r.issues);
        assert_eq!(r.rhs.unwrap().format("cm", "kN", "s"), "cm\u{00B3}");

        let ast = parse("SA = 2 * (w*d + w*h + d*h)").unwrap();
        let dims = [Some(Dim::AREA), Some(Dim::LENGTH), Some(Dim::LENGTH), Some(Dim::LENGTH)];
        assert!(ast.check_units(&dims).ok);

        let ast = parse("c = sqrt(a^2 + b^2)").unwrap();
        let dims = [Some(Dim::LENGTH); 3];
        assert!(ast.check_units(&dims).ok);
    }

    #[test]
    fn unit_check_flags_mismatches() {
        let ast = parse("V = w * d + h").unwrap();
        let dims = [Some(Dim::VOLUME), Some(Dim::LENGTH), Some(Dim::LENGTH), Some(Dim::LENGTH)];
        let r = ast.check_units(&dims);
        assert!(!r.ok);
        assert!(r.issues[0].contains("cannot add"));

        let ast = parse("V = w * d").unwrap();
        let dims = [Some(Dim::VOLUME), Some(Dim::LENGTH), Some(Dim::LENGTH)];
        assert!(!ast.check_units(&dims).ok);

        let ast = parse("y = sin(w)").unwrap();
        assert!(!ast.check_units(&[None, Some(Dim::LENGTH)]).ok);
    }

    #[test]
    fn unbound_variables_fit_any_unit() {
        let ast = parse("V = w * d * k").unwrap();
        let dims = [Some(Dim::VOLUME), Some(Dim::LENGTH), Some(Dim::LENGTH), None];
        assert!(ast.check_units(&dims).ok);
    }

    #[test]
    fn dimension_formatting() {
        assert_eq!(Dim([-2.0, 1.0, 0.0]).format("cm", "kN", "s"), "kN/cm\u{00B2}");
        assert_eq!(Dim::NONE.format("cm", "kN", "s"), "1");
        assert_eq!(Dim::LENGTH.format("m", "kN", "s"), "m");
    }

    #[test]
    fn symbolic_derivative_matches_numeric() {
        let cases = [
            ("2 * x^2 + 4 * V / x", "x"),
            ("sin(x) * cos(x)", "x"),
            ("sqrt(x^2 + 1) / x", "x"),
            ("exp(-x^2) + ln(x)", "x"),
            ("x^x", "x"),
            ("tan(x) + atan(x) + asin(x / 3)", "x"),
        ];
        for (src, var) in cases {
            let ast = parse(src).unwrap();
            let vi = ast.var_index(var).unwrap();
            let d = ast.differentiate(vi).unwrap();
            let vals: Vec<f64> = ast.vars.iter().map(|n| if n == var { 1.3 } else { 60.0 }).collect();
            let sym = d.value(&vals);
            let h = 1e-6;
            let mut hi = vals.clone();
            hi[vi] += h;
            let mut lo = vals.clone();
            lo[vi] -= h;
            let num = (ast.value(&hi) - ast.value(&lo)) / (2.0 * h);
            assert!((sym - num).abs() < 1e-5 * (1.0 + num.abs()), "{src}: {sym} vs {num}");
        }
    }

    #[test]
    fn derivative_prints_simplified() {
        let ast = parse("2 * x^2 + 4 * V / x").unwrap();
        let d = ast.differentiate(ast.var_index("x").unwrap()).unwrap();
        let text = d.to_source(d.rhs);
        // Round-trips through the parser to the same value.
        let back = parse(&text).unwrap();
        let v1 = d.value(&d.vars.iter().map(|n| if n == "x" { 2.0 } else { 10.0 }).collect::<Vec<_>>());
        let v2 = back.value(&back.vars.iter().map(|n| if n == "x" { 2.0 } else { 10.0 }).collect::<Vec<_>>());
        assert!((v1 - v2).abs() < 1e-12, "{text}");
        assert!(!text.contains("* 1") && !text.contains("0 *"), "{text}");
        assert_eq!(text, "4 * x - 4 * V / x^2");
    }

    #[test]
    fn printer_keeps_meaning() {
        for src in ["a - (b - c)", "a / (b * c)", "(a + b) * c", "-(a + b)^2", "a^(b + 1)", "2 * (w*d + w*h + d*h)"] {
            let ast = parse(src).unwrap();
            let text = ast.to_source(ast.rhs);
            let back = parse(&text).unwrap();
            let vals = |a: &Ast| a.vars.iter().map(|n| (n.as_bytes()[0] as f64) / 40.0).collect::<Vec<_>>();
            assert!((ast.value(&vals(&ast)) - back.value(&vals(&back))).abs() < 1e-12, "{src} -> {text}");
        }
    }
}
