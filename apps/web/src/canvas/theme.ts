// Canvas colours come from the same CSS variables as the chrome, so the
// drawing and the interface can never drift apart.

export type RGB = [number, number, number];

export interface Theme {
  dark: boolean;
  paper: RGB;
  /** The pool of light under the model, and the fall-off at the corners. */
  pool: RGB;
  vignette: RGB;
  ink: RGB;
  ink2: RGB;
  ink3: RGB;
  amber: RGB;
  tension: RGB;
  compression: RGB;
  glass: RGB;
  clay: RGB;
  shade: RGB;
}

function hex(v: string): RGB {
  const m = v.trim().replace("#", "");
  const full = m.length === 3 ? m.split("").map((c) => c + c).join("") : m;
  const n = parseInt(full, 16);
  return [((n >> 16) & 255) / 255, ((n >> 8) & 255) / 255, (n & 255) / 255];
}

export function readTheme(): Theme {
  const css = getComputedStyle(document.documentElement);
  const get = (name: string) => hex(css.getPropertyValue(name));
  return {
    dark: document.documentElement.dataset.theme === "dark",
    paper: get("--paper"),
    pool: get("--pool"),
    vignette: get("--vignette"),
    ink: get("--ink"),
    ink2: get("--ink-2"),
    ink3: get("--ink-3"),
    amber: get("--amber"),
    tension: get("--tension"),
    compression: get("--compression"),
    glass: get("--glass"),
    clay: get("--clay"),
    shade: get("--shade"),
  };
}

/** Steepness, flat to steep: blue to amber, rising in lightness the whole way. */
export const SLOPE_RAMP = ["#1f3f94", "#3f73cf", "#93a6c4", "#e2a744", "#ffd067"];
export const slopeRamp = (): RGB[] => SLOPE_RAMP.map(hex);

export const mixRGB = (a: RGB, b: RGB, t: number): RGB => [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t];

/** The heatmap ramp the line shader uses, for labels that must match it. */
export function heatColor(theme: Theme, scalar: number): RGB {
  const t = Math.max(-1, Math.min(1, scalar));
  return mixRGB(theme.ink3, t < 0 ? theme.compression : theme.tension, Math.pow(Math.abs(t), 0.7));
}

export const cssRGB = (c: RGB) => `rgb(${Math.round(c[0] * 255)} ${Math.round(c[1] * 255)} ${Math.round(c[2] * 255)})`;
