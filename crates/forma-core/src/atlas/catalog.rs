//! The Math Atlas: a searchable catalogue of formulas, each with its
//! variables, units, assumptions, worked steps and an interactive model.

use serde::Deserialize;
use std::sync::OnceLock;

/// The catalogue as shipped. Handed to the UI verbatim.
pub const CATALOG_JSON: &str = include_str!("catalog.json");

#[derive(Debug, Clone, Deserialize)]
pub struct Variable {
    pub symbol: String,
    pub name: String,
    pub unit: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Model {
    pub mode: String,
    pub params: serde_json::Value,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Entry {
    pub id: String,
    pub title: String,
    pub level: String,
    pub subject: String,
    pub formula: String,
    pub summary: String,
    pub variables: Vec<Variable>,
    pub assumptions: Vec<String>,
    pub steps: Vec<String>,
    pub keywords: Vec<String>,
    pub model: Model,
}

pub fn entries() -> &'static [Entry] {
    static CELL: OnceLock<Vec<Entry>> = OnceLock::new();
    CELL.get_or_init(|| serde_json::from_str(CATALOG_JSON).expect("catalog.json is valid"))
}

const STOPWORDS: &[&str] = &[
    "a", "an", "the", "of", "to", "in", "on", "for", "and", "or", "is", "are", "do", "does", "i", "how", "what", "much", "many", "it", "with", "my", "find",
    "get", "need", "by", "from", "that", "this", "be", "at",
];

fn tokens(s: &str) -> Vec<String> {
    s.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|t| !t.is_empty()).map(str::to_string).collect()
}

fn score(e: &Entry, query: &[String], raw: &str) -> u32 {
    let title = e.title.to_lowercase();
    let summary = e.summary.to_lowercase();
    let formula = e.formula.to_lowercase();
    let subject = e.subject.to_lowercase();
    let mut total = 0;
    for q in query {
        let mut best = 0;
        if title.split(|c: char| !c.is_alphanumeric()).any(|w| w == q) {
            best = best.max(6);
        } else if q.len() >= 3 && title.contains(q.as_str()) {
            best = best.max(4);
        }
        if e.variables.iter().any(|v| v.symbol.to_lowercase() == *q) {
            best = best.max(4);
        }
        if e.variables.iter().any(|v| v.name.to_lowercase().split(' ').any(|w| w == q)) {
            best = best.max(3);
        }
        for k in &e.keywords {
            if k == q {
                best = best.max(5);
            } else if q.len() >= 3 && k.contains(q.as_str()) {
                best = best.max(3);
            }
        }
        if q.len() >= 3 && subject.contains(q.as_str()) {
            best = best.max(3);
        }
        if q.len() >= 3 && summary.contains(q.as_str()) {
            best = best.max(1);
        }
        total += best;
    }
    // Whole phrases and typed formulas.
    let raw = raw.trim().to_lowercase();
    if raw.len() >= 3 {
        if e.keywords.iter().any(|k| *k == raw) {
            total += 6;
        }
        if title.contains(&raw) {
            total += 4;
        }
        // Compare formulas in one spelling: typed ASCII against typeset symbols.
        let squash = |s: &str| {
            s.chars()
                .filter(|c| !c.is_whitespace())
                .map(|c| match c {
                    '²' => "^2".to_string(),
                    '³' => "^3".to_string(),
                    '×' | '·' => "*".to_string(),
                    '−' => "-".to_string(),
                    'π' => "pi".to_string(),
                    '½' => "0.5".to_string(),
                    other => other.to_string(),
                })
                .collect::<String>()
        };
        if raw.chars().any(|c| "=^*/+".contains(c)) && squash(&formula).contains(&squash(&raw)) {
            total += 8;
        }
    }
    total
}

/// Ids of entries matching the query and filters, best first. An empty query
/// lists everything that passes the filters, in catalogue order.
pub fn search(query: &str, level: &str, subject: &str) -> Vec<&'static str> {
    let words: Vec<String> = tokens(query).into_iter().filter(|t| !STOPWORDS.contains(&t.as_str())).collect();
    let filtered = entries().iter().filter(|e| (level.is_empty() || e.level == level) && (subject.is_empty() || e.subject == subject));
    if words.is_empty() && query.trim().is_empty() {
        return filtered.map(|e| e.id.as_str()).collect();
    }
    let mut hits: Vec<(u32, usize, &'static str)> =
        filtered.enumerate().map(|(i, e)| (score(e, &words, query), i, e.id.as_str())).filter(|h| h.0 > 0).collect();
    hits.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    hits.into_iter().map(|h| h.2).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn catalogue_is_well_formed() {
        let all = entries();
        assert!(all.len() >= 35);
        let ids: HashSet<&str> = all.iter().map(|e| e.id.as_str()).collect();
        assert_eq!(ids.len(), all.len(), "duplicate ids");
        for e in all {
            assert!(["school", "college", "pro"].contains(&e.level.as_str()), "{}", e.id);
            assert!(["solid", "surface", "field", "matrix", "truss"].contains(&e.model.mode.as_str()), "{}", e.id);
            assert!(!e.variables.is_empty() && !e.assumptions.is_empty() && !e.steps.is_empty() && !e.keywords.is_empty(), "{}", e.id);
        }
    }

    #[test]
    fn every_subject_is_covered() {
        let subjects: HashSet<&str> = entries().iter().map(|e| e.subject.as_str()).collect();
        for s in [
            "arithmetic",
            "geometry",
            "trigonometry",
            "calculus",
            "linear algebra",
            "differential equations",
            "probability and statistics",
            "engineering mechanics",
        ] {
            assert!(subjects.contains(s), "missing {s}");
        }
    }

    #[test]
    fn every_model_expression_parses() {
        use crate::engineering::fields::{Surface, VectorField};
        use crate::math::ast::parse;
        for e in entries() {
            let p = &e.model.params;
            match e.model.mode.as_str() {
                "solid" => {
                    for eq in p["equations"].as_array().expect("equations") {
                        let src = eq["src"].as_str().unwrap();
                        let ast = parse(src).unwrap_or_else(|err| panic!("{}: {src}: {}", e.id, err.msg));
                        for v in &ast.vars {
                            assert!(eq["bind"].get(v).is_some(), "{}: {v} is not bound in {src}", e.id);
                        }
                    }
                }
                "surface" => {
                    Surface::new(p["expr"].as_str().unwrap()).unwrap_or_else(|err| panic!("{}: {err}", e.id));
                }
                "field" => {
                    VectorField::new(p["fx"].as_str().unwrap(), p["fy"].as_str().unwrap(), p["fz"].as_str().unwrap()).unwrap_or_else(|err| panic!("{}: {err}", e.id));
                }
                "matrix" => assert_eq!(p["m"].as_array().unwrap().len(), 9, "{}", e.id),
                "truss" => assert!(p["preset"].is_string(), "{}", e.id),
                _ => unreachable!(),
            }
        }
    }

    #[test]
    fn search_by_name_symbol_and_plain_language() {
        assert_eq!(search("pythagoras", "", "")[0], "pythagorean-theorem");
        assert_eq!(search("eigenvalue", "", "")[0], "eigenvectors");
        assert_eq!(search("how much wrapping paper for a box", "", "")[0], "box-surface-area");
        assert_eq!(search("volume of a can", "", "")[0], "cylinder-volume");
        assert_eq!(search("bridge", "", "")[0], "warren-bridge");
        assert_eq!(search("a^2 + b^2 = c^2", "", "")[0], "pythagorean-theorem");
        assert!(search("λ", "", "").contains(&"eigenvectors"));
        assert!(search("zzzzqq", "", "").is_empty());
    }

    #[test]
    fn filters_narrow_results() {
        let all = search("", "", "");
        assert_eq!(all.len(), entries().len());
        let pro = search("", "pro", "");
        assert!(!pro.is_empty() && pro.len() < all.len());
        assert!(pro.iter().all(|id| entries().iter().find(|e| e.id == *id).unwrap().level == "pro"));
        let la = search("", "", "linear algebra");
        assert_eq!(la.len(), 6);
        assert!(search("truss", "school", "").is_empty());
    }
}
