/** Trimmed number for canvas labels: `8`, `8.5`, `3.14`. */
export function short(v: number, digits = 2): string {
  if (!Number.isFinite(v)) return "—";
  const r = Math.round(v * 10 ** digits) / 10 ** digits;
  return String(Object.is(r, -0) ? 0 : r);
}

/** Fixed decimals for readouts: `8.00`. Large and tiny values switch to 4 significant digits. */
export function fixed(v: number, digits = 2): string {
  if (!Number.isFinite(v)) return "—";
  const a = Math.abs(v);
  // Rounding residue is zero, not 5.7e-14.
  if (a < 1e-9) return (0).toFixed(digits);
  if ((a >= 1e6 || a < 10 ** -digits)) return v.toPrecision(4);
  return v.toFixed(digits);
}

export const deg = (rad: number) => (rad * 180) / Math.PI;
export const rad = (d: number) => (d * Math.PI) / 180;

// ------------------------------------------------------------ number style --
// One setting for every readout in the inspector and the status line. Left at
// its default, `num` is exactly `fixed`, so each readout keeps its own places.

export interface NumberPrefs {
  /** Decimal places or significant figures; null keeps each readout's own default. */
  places: number | null;
  count: "dp" | "sf";
  /** Fixed, scientific, or engineering (powers of ten in steps of three). */
  notation: "fixed" | "sci" | "eng";
  angle: "deg" | "rad";
}

export const DEFAULT_NUMBERS: NumberPrefs = { places: null, count: "dp", notation: "fixed", angle: "deg" };

let prefs: NumberPrefs = DEFAULT_NUMBERS;
export const setNumberPrefs = (p: NumberPrefs) => void (prefs = p);
export const numberPrefs = () => prefs;
export const isDefaultNumbers = (p: NumberPrefs = prefs) => p.places === null && p.count === "dp" && p.notation === "fixed";

const SUP: Record<string, string> = { "-": "⁻", "0": "⁰", "1": "¹", "2": "²", "3": "³", "4": "⁴", "5": "⁵", "6": "⁶", "7": "⁷", "8": "⁸", "9": "⁹" };
export const superscript = (n: number) => String(n).split("").map((c) => SUP[c] ?? c).join("");

/** Significant figures without switching to an exponent. */
function sigFixed(v: number, n: number): string {
  const r = Number(v.toPrecision(n));
  if (r === 0) return (0).toFixed(Math.max(0, n - 1));
  const e = Math.floor(Math.log10(Math.abs(r)));
  return r.toFixed(Math.min(20, Math.max(0, n - 1 - e)));
}

/** Mantissa times a power of ten; `step` 3 gives engineering notation. */
function powered(v: number, n: number, sf: boolean, step: 1 | 3): string {
  const a = Math.abs(v);
  if (a < 1e-15) return (0).toFixed(sf ? Math.max(0, n - 1) : n);
  let e = Math.floor(Math.log10(a));
  e = step === 3 ? Math.floor(e / 3) * 3 : e;
  for (let pass = 0; pass < 2; pass++) {
    const m = v / 10 ** e;
    const lead = Math.floor(Math.log10(Math.abs(m)));
    const d = sf ? Math.max(0, n - 1 - lead) : n;
    const text = m.toFixed(Math.min(20, d));
    // Rounding can carry into the next power: 9.999 to 10.00, or 999.9 to 1000.
    if (Math.abs(Number(text)) >= (step === 3 ? 1000 : 10) && pass === 0) {
      e += step;
      continue;
    }
    return e === 0 ? text : `${text} × 10${superscript(e)}`;
  }
  return v.toExponential(n);
}

/** A reading in the chosen style. `digits` is the readout's own default number of places. */
export function num(v: number, digits = 2): string {
  if (!Number.isFinite(v)) return "—";
  const p = prefs;
  const sf = p.count === "sf";
  const n = p.places ?? (sf ? Math.max(3, digits + 2) : digits);
  if (p.notation === "fixed") {
    if (!sf) return fixed(v, n);
    if (Math.abs(v) < 1e-9) return (0).toFixed(Math.max(0, n - 1));
    if (Math.abs(v) >= 1e15) return powered(v, n, true, 1);
    return sigFixed(v, n);
  }
  return powered(v, n, sf, p.notation === "eng" ? 3 : 1);
}

/** An angle given in radians, in the chosen unit, with its sign. */
export function angleText(radians: number, digits = 1): string {
  if (!Number.isFinite(radians)) return "—";
  return prefs.angle === "rad" ? `${num(radians, digits + 2)} rad` : `${num(deg(radians), digits)}°`;
}

/** An angle given in degrees, in the chosen unit. */
export const degText = (degrees: number, digits = 1) => angleText(rad(degrees), digits);

export function clamp(v: number, lo: number, hi: number): number {
  return Math.min(hi, Math.max(lo, v));
}

/** Typeset a plain-text expression: `w * d` becomes `w × d`, `^2` becomes `²`. */
export function pretty(src: string): string {
  return src
    .replace(/\^2(?![0-9.])/g, "²")
    .replace(/\^3(?![0-9.])/g, "³")
    .replace(/\s*\*\s*/g, " · ")
    .replace(/\bpi\b/g, "π")
    .replace(/(?<=[\w)²³]) - /g, " − ");
}

export const reducedMotion = () => typeof matchMedia !== "undefined" && matchMedia("(prefers-reduced-motion: reduce)").matches;
