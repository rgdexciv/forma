// Materials and units for mass properties. The engine works per unit
// density in model units; here that is turned into kilograms.

export interface Material {
  id: string;
  name: string;
  /** kg/m³; NaN for a density typed by hand. */
  density: number;
}

export const MATERIALS: Material[] = [
  { id: "steel", name: "Steel", density: 7850 },
  { id: "aluminium", name: "Aluminium", density: 2700 },
  { id: "concrete", name: "Concrete", density: 2400 },
  { id: "glass", name: "Glass", density: 2500 },
  { id: "oak", name: "Oak", density: 700 },
  { id: "water", name: "Water", density: 1000 },
  { id: "custom", name: "Custom", density: NaN },
];

export const LENGTH_UNITS = ["mm", "cm", "m", "in"] as const;
export type LengthUnit = (typeof LENGTH_UNITS)[number];

/** Metres in one of each length unit. */
export const METRES: Record<LengthUnit, number> = { mm: 1e-3, cm: 1e-2, m: 1, in: 0.0254 };

export const metresIn = (unit: string) => METRES[unit as LengthUnit] ?? 1;

/** The density in use: the material's own, or the one typed for Custom. */
export function densityOf(material: string, custom: number): number {
  const m = MATERIALS.find((x) => x.id === material);
  return m && Number.isFinite(m.density) ? m.density : custom;
}

/** Engine answer, per unit density in model units. */
export interface MassProps {
  ok: boolean;
  volume: number;
  area: number;
  centroid: [number, number, number];
  inertia: number[];
  principal: [number, number, number];
  axes: [number, number, number][];
  gyration: [number, number, number];
  bounds: [number, number, number, number, number, number];
  triangles: number;
}

/** The section of a closed shape, as a plane figure. */
export interface CutProps {
  area: number;
  perimeter: number;
  loops: number;
  holes: number;
  open: number;
  centroid: [number, number, number];
  iu: number;
  iv: number;
  iuv: number;
  i1: number;
  i2: number;
  angle: number;
}
