// Forma's own tool glyphs, drawn on a 24 unit grid with a 1.5 stroke. Each one
// shows the geometry the tool makes, and one facet is filled with `--facet`:
// faint at rest, amber on the tool in the hand. Solids share one isometric block:
// top (12,3), sides (20,7.5) and (4,7.5), front corner (12,12), foot (12,21).

import type { ReactNode } from "react";

function G({ children, size = 22 }: { children: ReactNode; size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      {children}
    </svg>
  );
}
const F = ({ d }: { d: string }) => <path d={d} fill="var(--facet)" stroke="none" />;
const Dot = ({ x, y, r = 1.6 }: { x: number; y: number; r?: number }) => <circle cx={x} cy={y} r={r} fill="currentColor" stroke="none" />;

const BLOCK = "M12 3l8 4.5v9L12 21l-8-4.5v-9z";
const INNER = "M4 7.5l8 4.5 8-4.5M12 12v9";

/** The mark: a glass block with one lit face. */
export const Mark = ({ size = 24 }: { size?: number }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinejoin="round" aria-hidden="true">
    <path d="M12 12l8-4.5v9L12 21z" fill="var(--amber)" stroke="none" />
    <path d="M12 3l8 4.5-8 4.5-8-4.5z" fill="currentColor" fillOpacity="0.14" stroke="none" />
    <path d={BLOCK} />
    <path d={INNER} />
  </svg>
);

// ---------------------------------------------------------------- benches

export const BenchSolid = () => (
  <G size={18}>
    <F d="M12 3l8 4.5-8 4.5-8-4.5z" />
    <path d={BLOCK} />
    <path d={INNER} />
  </G>
);
export const BenchSurface = () => (
  <G size={18}>
    <F d="M2.5 15C6 9 8.500 9 12 12s6 3 9.500-3L18 18c-3 2-6 1-8-.5S5.500 15.500 2.500 15z" />
    <path d="M2.500 15C6 9 8.500 9 12 12s6 3 9.500-3" />
    <path d="M2.500 15c3 .5 5.500 1 7.500 2.500S15 20 18 18l3.500-9" />
    <path d="M7.200 10.200c.8 2.300 1.600 4.500 2.800 7.300M14.800 13.400c.2 1.900 0 3.700-.4 5.600" strokeWidth="1.1" />
  </G>
);
export const BenchField = () => (
  <G size={18}>
    <circle cx="12" cy="12" r="2.400" fill="var(--facet)" stroke="none" />
    <path d="M12 4.500a7.500 7.500 0 017.200 5.400M19.500 14a7.500 7.500 0 01-6.300 5.400M9 18.900A7.500 7.500 0 014.500 12M5.700 8A7.500 7.500 0 018 5.700" />
    <path d="M20.600 6.800l-1.200 3.300-3.200-1.200M10.200 16.700L9 18.900l2.200 1.300" />
  </G>
);
export const BenchMatrix = () => (
  <G size={18}>
    <path d="M6.500 3.500h-3v17h3M17.500 3.500h3v17h-3" />
    <path d="M8 16.500L10.500 8h6L14 16.500z" fill="var(--facet)" />
  </G>
);
export const BenchTruss = () => (
  <G size={18}>
    <F d="M3 17L8.500 7 14 17z" />
    <path d="M3 17h18L15.500 7h-7zM8.500 7L14 17l1.500-10M3 17L8.500 7" />
    <path d="M3 17l-1 3h3zM21 17l-1 3h3z" strokeWidth="1.1" />
  </G>
);

/** An icosahedron seen down a vertex: the library of every shape. */
export const BenchShapes = () => (
  <G size={18}>
    <F d="M12 7.600l4.600 7.600H7.400z" />
    <path d="M12 2.500l8.200 4.750v9.500L12 21.500l-8.200-4.750v-9.500z" />
    <path d="M12 7.600l4.600 7.600H7.400zM12 2.500v5.100M3.800 7.250L12 7.600l8.200-.350M20.200 7.250l-3.600 7.950 3.600 1.550M3.800 7.250l3.600 7.950-3.600 1.550M7.400 15.200L12 21.500l4.600-6.300" strokeWidth="1.1" />
  </G>
);

export const Faces = () => (
  <G>
    <F d="M12 4l8 14H4z" />
    <path d="M12 4l8 14H4z" />
  </G>
);
export const Edges = () => (
  <G>
    <path d="M12 4l8 14H4z" strokeDasharray="0" />
    <Dot x={12} y={4} />
    <Dot x={20} y={18} />
    <Dot x={4} y={18} />
  </G>
);

// ------------------------------------------------------------------- draw

export const Sketch = () => (
  <G>
    <path d="M3.500 18.500c2.600-3 4.200.8 6.600-1 1.600-1.200 2.400-.6 3.400.2" />
    <path d="M18.200 3.300a1.900 1.900 0 012.600 2.700l-8 8.200-3.700 1 1-3.700z" fill="var(--facet)" />
    <path d="M16.300 5.300l2.600 2.600" />
  </G>
);
export const Rect = () => (
  <G>
    <path d="M5 7h14v10H5z" fill="var(--facet)" />
    <Dot x={5} y={17} r={2} />
    <Dot x={19} y={7} r={2} />
  </G>
);
export const Circle = () => (
  <G>
    <circle cx="12" cy="12" r="8" fill="var(--facet)" />
    <path d="M12 12h8" strokeWidth="1.2" />
    <Dot x={12} y={12} />
    <Dot x={20} y={12} r={2} />
  </G>
);
export const Ngon = () => (
  <G>
    <path d="M8 4.700h8l4 7.300-4 7.300H8L4 12z" fill="var(--facet)" />
    <path d="M12 12h8" strokeWidth="1.2" />
    <Dot x={12} y={12} />
    <Dot x={20} y={12} r={2} />
  </G>
);

// ------------------------------------------------------------------ shape

export const Select = () => (
  <G>
    <path d="M5 3.800l14 6.700-6 2.200-2.300 6z" fill="var(--facet)" />
    <path d="M13.500 13.500l5.500 5.700" />
  </G>
);
export const Pull = () => (
  <G>
    <path d="M12 21l8-4.500-8-4.500-8 4.500z" fill="var(--facet)" />
    <path d="M12 16.500V3M8.300 6.500L12 2.800l3.700 3.700" />
    <path d="M4 16.500V12M20 16.500V12" strokeWidth="1.200" strokeDasharray="1.500 2.500" />
  </G>
);
export const Measure = () => (
  <G>
    <path d="M3.500 16.200L16.200 3.500l4.300 4.300L7.800 20.500z" fill="var(--facet)" />
    <path d="M6.700 13l2 2M9.500 10.200l3 3M12.300 7.400l2 2M15.100 4.600l1 1" strokeWidth="1.300" />
  </G>
);
export const Orbit = () => (
  <G>
    <circle cx="12" cy="12" r="3.200" fill="var(--facet)" />
    <path d="M20.500 12c0 2.200-3.800 4-8.500 4s-8.500-1.800-8.500-4 3.800-4 8.500-4c1.400 0 2.700.2 3.900.4" />
    <path d="M13.700 5.700l2.500 2.700-2.900 2.200" />
  </G>
);

/** A protractor: two arms from a corner, the angle between them filled. */
export const Angle = () => (
  <G>
    <path d="M4 19.500h7.500A7.500 7.500 0 009.300 14.200z" fill="var(--facet)" stroke="none" />
    <path d="M20.500 19.500H4L15.200 5.200" />
    <path d="M11.500 19.500a7.500 7.500 0 00-2.200-5.300" strokeWidth="1.200" />
    <Dot x={15.200} y={5.200} r={1.400} />
    <Dot x={20.500} y={19.500} r={1.400} />
  </G>
);

// ---------------------------------------------------------------- studies

export const Cubes = () => (
  <G>
    <F d="M12 12l4-2.250v4.500L12 16.500zM12 3l4 2.250L12 7.500 8 5.250z" />
    <path d={BLOCK} />
    <path d={INNER} />
    <path d="M8 5.250l8 4.500v9M16 5.250l-8 4.500v9M4 12l8 4.500 8-4.500" strokeWidth="1.100" />
  </G>
);
export const Net = () => (
  <G>
    <F d="M9 9h6v6H9z" />
    <path d="M9 3h6v18H9zM3 9h18v6H3z" />
  </G>
);
export const Slice = () => (
  <G>
    <path d="M12 3l8 4.500v9L12 21l-8-4.500v-9z" />
    <path d="M1.800 13.600L12 8.200l10.200 3L12 17z" fill="var(--facet)" />
  </G>
);
export const Optimize = () => (
  <G>
    <path d="M4 4v16h16" />
    <path d="M7 5.500c.6 6.500 2.200 9.500 5 9.500 3 0 4.500-2.600 7.500-7" />
    <circle cx="12" cy="15" r="2.300" fill="var(--facet)" />
  </G>
);

// ------------------------------------------------------------------ truss

export const Joint = () => (
  <G>
    <path d="M4 20l6-6M20 20l-6-6M12 3v6" />
    <circle cx="12" cy="12" r="3.200" fill="var(--facet)" />
  </G>
);
export const Member = () => (
  <G>
    <path d="M8 18.200L18.200 8 16 5.800 5.800 16z" fill="var(--facet)" stroke="none" />
    <path d="M8.200 18L18 8.200M6 15.800L15.800 6" />
    <circle cx="18.300" cy="5.700" r="2.700" />
    <circle cx="5.700" cy="18.300" r="2.700" />
  </G>
);
export const Support = () => (
  <G>
    <path d="M12 5l6.500 11h-13z" fill="var(--facet)" />
    <circle cx="12" cy="4.500" r="1.700" fill="currentColor" stroke="none" />
    <path d="M3 16h18M6 20l2-3M11 20l2-3M16 20l2-3" />
  </G>
);
export const Load = () => (
  <G>
    <path d="M12 3v10M8.300 9.500L12 13.200l3.700-3.700" />
    <circle cx="12" cy="17.500" r="2.800" fill="var(--facet)" />
    <path d="M3 17.500h6M15 17.500h6" />
  </G>
);
export const Erase = () => (
  <G>
    <path d="M14.500 4.200l5.300 5.300-8.600 8.600H7.500l-3.300-3.300z" fill="var(--facet)" />
    <path d="M9.200 9.500l5.300 5.300M4 20.500h16" />
  </G>
);

// ----------------------------------------------------------------- layers

export const Contours = () => (
  <G>
    <path d="M12 4c5 0 8.500 3 8.500 7.500S17 20 12 20s-8.500-3-8.500-7.500S7 4 12 4z" />
    <path d="M12.500 7.500c3 0 4.800 1.800 4.800 4.200s-2 4.800-5 4.800-5-1.800-5-4.300 2.200-4.700 5.200-4.700z" />
    <circle cx="12.500" cy="12" r="1.900" fill="var(--facet)" />
  </G>
);
export const MeshLines = () => (
  <G>
    <path d="M3 8c3-3.500 6-3.500 9-1s6 2.500 9-1v10c-3 3.500-6 3.500-9 1s-6-2.500-9 1z" fill="var(--facet)" />
    <path d="M7.500 5.400v10.300M16.500 8.400v10.300M12 7v10M3 13c3-3.500 6-3.500 9-1s6 2.500 9-1" strokeWidth="1.200" />
  </G>
);
export const FloorMap = () => (
  <G>
    <path d="M4 7.500C7 3.500 9.500 4 12 6s5 2 8-1.500" />
    <path d="M12 20.500l9-4.500-9-4.500L3 16z" fill="var(--facet)" />
    <ellipse cx="12" cy="16" rx="3.800" ry="1.800" strokeWidth="1.200" />
  </G>
);
export const Tangent = () => (
  <G>
    <path d="M3 19C5 9.500 10 7 21 7" />
    <path d="M4.500 14.500L14 4" strokeWidth="1.300" />
    <path d="M9.200 9.300l0 0" />
    <circle cx="8.600" cy="10" r="2.200" fill="var(--facet)" />
  </G>
);
export const Darts = () => (
  <G>
    <path d="M4 8.500h8M9.500 5.500l3 3-3 3M11 16h8.500M17 13l3 3-3 3" />
    <F d="M9.500 5.500l3 3-3 3zM17 13l3 3-3 3z" />
  </G>
);
export const Flow = () => (
  <G>
    <path d="M3 7.500c4-3.500 7 2.500 12.500.5M3 13c4-3.500 8 3 14.500.5M3 18.500c3.500-3 6.500 2 11 .5" />
    <circle cx="18" cy="7" r="1.900" fill="var(--facet)" />
    <circle cx="20" cy="12.500" r="1.700" fill="var(--facet)" />
    <circle cx="16.800" cy="18.200" r="1.700" fill="var(--facet)" />
  </G>
);
export const Lattice = () => (
  <G>
    <F d="M9.700 9.500h5.500l-1 5H8.700z" />
    <path d="M5.500 4.500h15l-2.500 15H3zM10.500 4.500L8 19.500M15.500 4.500L13 19.500M4.700 9.500h15M3.800 14.500h15" />
  </G>
);
export const Eigen = () => (
  <G>
    <path d="M4 20L20 4M15 4h5v5M4 15v5h5" />
    <path d="M6.500 6.500l11 11" strokeWidth="1.200" strokeDasharray="1.500 2.800" />
    <circle cx="12" cy="12" r="2.200" fill="var(--facet)" />
  </G>
);
export const Ellipsoid = () => (
  <G>
    <ellipse cx="12" cy="12" rx="9.200" ry="5.200" transform="rotate(-32 12 12)" fill="var(--facet)" />
    <path d="M7.200 9.200c1.500 2.500 5.500 5 8.800 5.300M9.500 18.200C8.700 15 10.200 8.800 14.500 5.800" strokeWidth="1.200" />
  </G>
);
export const Deflect = () => (
  <G>
    <path d="M3 8h18" strokeDasharray="1.500 3" />
    <path d="M3 8c4 8 14 8 18 0" />
    <path d="M12 8v3.500" strokeWidth="1.200" />
    <circle cx="12" cy="14" r="1.900" fill="var(--facet)" />
  </G>
);
export const Forces = () => (
  <G>
    <path d="M3 8.500h13l5 3.500-5 3.500H3z" fill="var(--facet)" />
    <path d="M6.500 12h6" />
  </G>
);

/** A dimension: witness lines, the line between them with its ticks, and the number above. */
export const Dimensions = () => (
  <G>
    <path d="M8.500 4.500h7v4.500h-7z" fill="var(--facet)" />
    <path d="M4 11v9M20 11v9M4 15.500h16" />
    <path d="M2.800 16.700l2.400-2.400M18.800 16.700l2.400-2.400" strokeWidth="1.200" />
  </G>
);
/** The x, y and z axes from the origin, drawn as on a drawing board. */
export const Axes = () => (
  <G>
    <path d="M12 13.500V3.500M12 13.500l-8 4.600M12 13.500l8 4.600" />
    <path d="M10.200 5.300L12 3.500l1.800 1.800M4.900 15.700L4 18.100l2.500.4M17.500 18.500l2.500-.4-.9-2.400" strokeWidth="1.200" />
    <circle cx="12" cy="13.500" r="2.100" fill="var(--facet)" />
  </G>
);
/** A sphere with the plane's cut through it filled. */
export const Section = () => (
  <G>
    <ellipse cx="12" cy="13" rx="8" ry="2.900" fill="var(--facet)" />
    <path d="M4 13a8 8 0 0116 0M4 13a8 8 0 0016 0" />
    <path d="M1.500 13h1.300M21.200 13h1.300" strokeWidth="1.200" />
  </G>
);
/** The box that holds a shape, dashed, with the shape inside. */
export const Bounds = () => (
  <G>
    <path d="M12 8.600l3.400 1.900v3.900L12 16.300l-3.400-1.900v-3.900z" fill="var(--facet)" stroke="none" />
    <path d={BLOCK} strokeDasharray="2 2.300" strokeWidth="1.200" />
    <path d="M12 8.600l3.400 1.900v3.900L12 16.300l-3.400-1.900v-3.900zM8.600 10.500L12 12.400l3.400-1.900M12 12.400v3.900" />
  </G>
);
/** Corners picked out on a block. */
export const Vertices = () => (
  <G>
    <path d={BLOCK} strokeWidth="1.100" />
    <path d={INNER} strokeWidth="1.100" />
    <Dot x={12} y={3} />
    <Dot x={4} y={7.500} />
    <Dot x={4} y={16.500} />
    <Dot x={12} y={21} />
    <Dot x={20} y={16.500} />
    <Dot x={12} y={12} />
    <circle cx="20" cy="7.500" r="2.400" fill="var(--facet)" />
  </G>
);

// ------------------------------------------------------------------- view

/** A vernier calliper: how finely numbers are read. */
export const Precision = ({ size = 18 }: { size?: number }) => (
  <G size={size}>
    <path d="M14.500 9.500h3.800v8.300l-3.800-2.300z" fill="var(--facet)" />
    <path d="M3 5.500h18v4H3zM3 9.500v9.500l3-2.300V9.500" />
    <path d="M7 5.500v1.700M10 5.500v1.700M13 5.500v1.700M16 5.500v1.700" strokeWidth="1.100" />
  </G>
);
/** The grid with one step of it measured. */
export const GridStep = () => (
  <G>
    <path d="M8 8h8v8H8z" fill="var(--facet)" stroke="none" />
    <path d="M8 3v18M16 3v18M3 8h18M3 16h18" strokeWidth="1.200" />
    <path d="M8 12h8M9.600 10.600L8 12l1.600 1.400M14.400 10.600L16 12l-1.600 1.400" />
  </G>
);

export const Snap = () => (
  <G>
    <path d="M8 3v18M16 3v18M3 8h18M3 16h18" strokeWidth="1.200" />
    <circle cx="16" cy="8" r="3" fill="var(--facet)" />
  </G>
);
export const Frame = () => (
  <G size={19}>
    <path d="M3.500 8V3.500H8M16 3.500h4.500V8M20.500 16v4.500H16M8 20.500H3.500V16" />
    <path d="M12 7.500l4 2.200v4.600l-4 2.200-4-2.200V9.700z" fill="var(--facet)" />
  </G>
);
export const Perspective = () => (
  <G size={19}>
    <path d="M4 5l16 3.500v7L4 19z" fill="var(--facet)" />
    <path d="M12 6.800v10.400M4 12h16" strokeWidth="1.200" />
  </G>
);
export const Parallel = () => (
  <G size={19}>
    <path d="M4 6h16v12H4z" fill="var(--facet)" />
    <path d="M12 6v12M4 12h16" strokeWidth="1.200" />
  </G>
);
export const StyleGlass = () => (
  <G size={19}>
    <F d="M12 12l8-4.500v9L12 21z" />
    <path d={BLOCK} />
    <path d={INNER} />
    <path d="M12 3v9M4 16.500l8-4.500 8 4.500" strokeWidth="1" strokeDasharray="1.200 2.200" />
  </G>
);
export const StyleClay = () => (
  <G size={19}>
    <path d={BLOCK} fill="var(--facet)" />
    <path d={INNER} />
  </G>
);
export const StyleXray = () => (
  <G size={19}>
    <path d={BLOCK} />
    <path d={INNER} />
    <path d="M12 3v9M4 16.500l8-4.500 8 4.500" />
  </G>
);

// ------------------------------------------------------------ starter solids

export const Starter = ({ kind }: { kind: "box" | "cylinder" | "prism" | "hex" }) => (
  <svg viewBox="0 0 48 48" className="h-12 w-12" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinejoin="round" aria-hidden="true">
    {kind === "box" && (
      <>
        <path d="M24 24l14-7.500V31L24 39z" fill="var(--facet)" stroke="none" />
        <path d="M24 9l14 7.500V31L24 39 10 31V16.500z" />
        <path d="M10 16.500L24 24l14-7.500M24 24v15" />
      </>
    )}
    {kind === "cylinder" && (
      <>
        <path d="M24 19c7 0 13-2 13-5v20c0 3-6 5-13 5z" fill="var(--facet)" stroke="none" />
        <ellipse cx="24" cy="14" rx="13" ry="5" />
        <path d="M11 14v20c0 3 6 5 13 5s13-2 13-5V14" />
      </>
    )}
    {kind === "prism" && (
      <>
        <path d="M27 22l13-7v16l-13 8z" fill="var(--facet)" stroke="none" />
        <path d="M9 17l31-2-13 7zM9 17v15l18 7V22M27 39l13-8V15" />
      </>
    )}
    {kind === "hex" && (
      <>
        <path d="M30 19.500l9-5.500v16l-9 6z" fill="var(--facet)" stroke="none" />
        <path d="M9 14l7-4.500h15L39 14l-9 5.500H17z" />
        <path d="M9 14v16l8 6h13l9-6V14M17 19.500V36M30 19.500V36" />
      </>
    )}
  </svg>
);
