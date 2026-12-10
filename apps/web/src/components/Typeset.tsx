"use client";

// Typesets the plain-text expressions people type: real fractions, raised
// powers, radicals, italic variables and upright functions. It reads the same
// grammar as the Rust parser, with the same binding powers, so what is shown
// always groups the way it is computed. Anything it cannot read falls back to
// the source text.

import { Fragment, useMemo, type ReactNode } from "react";
import { pretty } from "@/lib/format";

type Node =
  | { t: "num"; v: string }
  | { t: "var"; n: string }
  | { t: "neg"; a: Node }
  | { t: "bin"; op: "+" | "-" | "*" | "/" | "^"; a: Node; b: Node }
  | { t: "call"; f: string; args: Node[] };

const FUNCS = new Set(["sin", "cos", "tan", "asin", "acos", "atan", "atan2", "sqrt", "abs", "exp", "ln", "log", "log10", "min", "max"]);
const GREEK: Record<string, string> = {
  pi: "π", tau: "τ", alpha: "α", beta: "β", gamma: "γ", delta: "δ", epsilon: "ε", theta: "θ", lambda: "λ", mu: "μ", rho: "ρ", sigma: "σ", phi: "φ", omega: "ω", eta: "η",
};
const TOKEN = /\s*(?:(\d+\.?\d*(?:[eE][+-]?\d+)?|\.\d+(?:[eE][+-]?\d+)?)|([\p{L}_][\p{L}0-9_]*)|([+*/^(),=²³√×·⋅÷−–-]))/uy;
const SAME: Record<string, string> = { "×": "*", "·": "*", "⋅": "*", "÷": "/", "−": "-", "–": "-" };

type Tok = { k: "num" | "id" | "op" | "end"; v: string };

function lex(src: string): Tok[] {
  const out: Tok[] = [];
  TOKEN.lastIndex = 0;
  let at = 0;
  while (at < src.length && src.slice(at).trim() !== "") {
    TOKEN.lastIndex = at;
    const m = TOKEN.exec(src);
    if (!m) throw new Error("unreadable");
    out.push(m[1] ? { k: "num", v: m[1] } : m[2] ? { k: "id", v: m[2] } : { k: "op", v: SAME[m[3]] ?? m[3] });
    at = TOKEN.lastIndex;
  }
  out.push({ k: "end", v: "" });
  return out;
}

function parse(src: string): Node[] {
  const toks = lex(src);
  let i = 0;
  let depth = 0;
  const eat = (v: string) => {
    if (toks[i].v !== v || toks[i].k !== "op") throw new Error("expected " + v);
    i++;
  };
  const prefix = (): Node => {
    const t = toks[i++];
    if (t.k === "num") return { t: "num", v: t.v };
    if (t.k === "id") {
      if (FUNCS.has(t.v) && toks[i].k === "op" && toks[i].v === "(") {
        i++;
        const args = [expr(0)];
        while (toks[i].v === "," && toks[i].k === "op") {
          i++;
          args.push(expr(0));
        }
        eat(")");
        return { t: "call", f: t.v, args };
      }
      return { t: "var", n: t.v };
    }
    if (t.v === "-") return { t: "neg", a: expr(25) };
    if (t.v === "+") return expr(25);
    if (t.v === "√") return { t: "call", f: "sqrt", args: [expr(40)] };
    if (t.v === "(") {
      const e = expr(0);
      eat(")");
      return e;
    }
    throw new Error("expected a value");
  };
  const expr = (min: number): Node => {
    if (++depth > 120) throw new Error("too deep");
    let a = prefix();
    for (;;) {
      const t = toks[i];
      if (t.k === "op" && (t.v === "²" || t.v === "³")) {
        if (40 < min) break;
        i++;
        a = { t: "bin", op: "^", a, b: { t: "num", v: t.v === "²" ? "2" : "3" } };
        continue;
      }
      const implied = t.k === "num" || t.k === "id" || (t.k === "op" && (t.v === "(" || t.v === "√"));
      const bind: [number, number] | null = implied ? [20, 21] : t.k !== "op" ? null : t.v === "+" || t.v === "-" ? [10, 11] : t.v === "*" || t.v === "/" ? [20, 21] : t.v === "^" ? [31, 30] : null;
      if (!bind || bind[0] < min) break;
      if (!implied) i++;
      a = { t: "bin", op: implied ? "*" : (t.v as "+"), a, b: expr(bind[1]) };
    }
    depth--;
    return a;
  };
  const sides = [expr(0)];
  while (toks[i].k === "op" && toks[i].v === "=") {
    i++;
    sides.push(expr(0));
  }
  if (toks[i].k !== "end") throw new Error("left over");
  return sides;
}

const rank = (n: Node): number => (n.t === "bin" ? (n.op === "+" || n.op === "-" ? 1 : n.op === "^" ? 4 : n.op === "/" ? 3 : 2) : n.t === "neg" ? 1.5 : 5);
/** Does the printed form of `n` begin with a digit, or with a minus? Then a factor before it needs a visible sign. */
const leads = (n: Node): "num" | "neg" | "other" => (n.t === "num" ? "num" : n.t === "neg" ? "neg" : n.t === "bin" && (n.op === "*" || n.op === "^") ? leads(n.a) : "other");
const trails = (n: Node): Node => (n.t === "bin" && n.op === "*" ? trails(n.b) : n);

interface Hooks {
  hot?: string | null;
  onHover?: (name: string | null) => void;
}

function Name({ n, hot, onHover }: { n: string } & Hooks) {
  if (n === "pi" || n === "π" || n === "tau" || n === "τ") return <span>{GREEK[n] ?? n}</span>;
  const [, stem, sub] = /^([\p{L}]+?)_?(\d+|(?<=_)[\p{L}0-9]+)?$/u.exec(n) ?? [null, n, undefined];
  return (
    <var data-hot={hot === n || undefined} style={onHover ? { pointerEvents: "auto" } : undefined} onPointerEnter={onHover && (() => onHover(n))} onPointerLeave={onHover && (() => onHover(null))}>
      {GREEK[stem!] ?? stem}
      {sub && <sub style={{ fontSize: "0.65em", fontStyle: "normal" }}>{sub}</sub>}
    </var>
  );
}

function show(n: Node, h: Hooks, small = false): ReactNode {
  const wrap = (x: Node, need: boolean) =>
    need ? (
      <span className="row">
        <span className="paren">(</span>
        {show(x, h, small)}
        <span className="paren">)</span>
      </span>
    ) : (
      show(x, h, small)
    );
  switch (n.t) {
    case "num":
      return <span>{n.v}</span>;
    case "var":
      return <Name n={n.n} {...h} />;
    case "neg":
      return (
        <>
          <span>−</span>
          {wrap(n.a, rank(n.a) < 2)}
        </>
      );
    case "call": {
      const a = n.args[0];
      if (n.f === "sqrt")
        return (
          <span className="root">
            <svg viewBox="0 0 10 20" preserveAspectRatio="none" fill="none" stroke="currentColor" strokeWidth="1.300" aria-hidden="true">
              <path d="M0.500 12l2-1.200L6 19.200 10 .6" vectorEffect="non-scaling-stroke" />
            </svg>
            <span className="row">{show(a, h, small)}</span>
          </span>
        );
      if (n.f === "abs")
        return (
          <span className="row">
            <span>|</span>
            {show(a, h, small)}
            <span>|</span>
          </span>
        );
      if (n.f === "exp")
        return (
          <span>
            e<sup>{show(a, h, true)}</sup>
          </span>
        );
      const plain = n.args.length === 1 && (a.t === "var" || a.t === "num");
      return (
        <span className="row">
          <span>{n.f === "log10" ? "log" : n.f}</span>
          {plain ? <span>&nbsp;</span> : <span className="paren">(</span>}
          {n.args.map((x, i) => (
            <Fragment key={i}>
              {i > 0 && <span>,&nbsp;</span>}
              {show(x, h, small)}
            </Fragment>
          ))}
          {!plain && <span className="paren">)</span>}
        </span>
      );
    }
    case "bin":
      if (n.op === "^")
        return (
          <span style={{ whiteSpace: "nowrap" }}>
            {wrap(n.a, rank(n.a) < 5)}
            <sup>{show(n.b, h, true)}</sup>
          </span>
        );
      if (n.op === "/") {
        if (small)
          return (
            <>
              {wrap(n.a, rank(n.a) < 2)}
              <span>/</span>
              {wrap(n.b, rank(n.b) < 4)}
            </>
          );
        return (
          <span className="frac">
            <span className="row">{show(n.a, h)}</span>
            <span className="row">{show(n.b, h)}</span>
          </span>
        );
      }
      if (n.op === "*") {
        const left = trails(n.a);
        const start = leads(n.b);
        const word = (x: Node) => x.t === "var" && x.n.length > 1 && !GREEK[x.n] && !/^\p{L}_?\d$/u.test(x.n);
        const sign = start === "num" ? "×" : word(left) || word(n.b) ? "·" : "";
        return (
          <>
            {wrap(n.a, rank(n.a) < 2)}
            <span className={sign ? "op" : "op tight"}>{sign}</span>
            {wrap(n.b, rank(n.b) < 2)}
          </>
        );
      }
      return (
        <>
          {show(n.a, h, small)}
          <span className="op">{n.op === "-" ? "−" : "+"}</span>
          {wrap(n.b, rank(n.b) < 2 && !(n.op === "+" && n.b.t === "bin" && n.b.op === "+"))}
        </>
      );
  }
}

export function Typeset({ src, hot, onHover, className = "" }: { src: string; className?: string } & Hooks) {
  const sides = useMemo(() => {
    try {
      return parse(src);
    } catch {
      return null;
    }
  }, [src]);
  if (!sides) return <span className={`eq ${className}`}>{pretty(src)}</span>;
  return (
    <span className={`eq ${className}`} role="math" aria-label={src}>
      {sides.map((s, i) => (
        <Fragment key={i}>
          {i > 0 && <span className="rel">=</span>}
          {show(s, { hot, onHover })}
        </Fragment>
      ))}
    </span>
  );
}

/** An Atlas formula: already written with real symbols, so only the variables need setting in italics. */
export function Formula({ text, className = "" }: { text: string; className?: string }) {
  const parts = text.split(/(\p{L}+)/u);
  return (
    <span className={`font-math ${className}`}>
      {parts.map((p, i) => (i % 2 && p.length <= 2 && !/^(pi|at|of|or|is|to|in|ln)$/i.test(p) ? <i key={i}>{p}</i> : <Fragment key={i}>{p}</Fragment>))}
    </span>
  );
}
