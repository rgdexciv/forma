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
