// Every tool, study and layer in one table. The palette, the command list, the
// keyboard and the hints all read from here, so they cannot disagree.

import type { ReactNode } from "react";
import type { Mode, SolidTool } from "@/store/scene";
import type { Layer, State, Tool } from "@/store/store";
import * as I from "./icons";

export interface ToolDef {
  tool: Tool;
  name: string;
  /** What it does, for the tooltip. */
  about: string;
  /** What to do next, shown on the canvas while it is in the hand. */
  hint: string;
  key: string;
  icon: ReactNode;
}
export interface StudyDef {
  study: Exclude<SolidTool, "none">;
  name: string;
  about: string;
  icon: ReactNode;
}
export interface LayerDef {
  layer: Layer | "eigen";
  name: string;
  about: string;
  icon: ReactNode;
  key?: string;
}
export type Item = ToolDef | StudyDef | LayerDef;

const orbit: ToolDef = { tool: "orbit", name: "Orbit", about: "Drag to turn the view. Right-drag does the same in every tool.", hint: "Drag to orbit. Scroll to zoom. Shift-drag to pan.", key: "O", icon: <I.Orbit /> };
const look: ToolDef = { tool: "select", name: "Select", about: "Move the handles on the model.", hint: "Drag a handle, or drag empty space to orbit.", key: "V", icon: <I.Select /> };

export const BENCHES: { value: Mode; label: string; about: string; icon: ReactNode }[] = [
  { value: "solid", label: "Solid", about: "Sketch a shape, pull it into 3D, bind equations to it.", icon: <I.BenchSolid /> },
  { value: "surface", label: "Surface", about: "Plot z = f(x, y) and roll a point downhill.", icon: <I.BenchSurface /> },
  { value: "field", label: "Field", about: "Watch a vector field flow and measure its flux.", icon: <I.BenchField /> },
  { value: "matrix", label: "Matrix", about: "See a 3 by 3 matrix bend space, with its eigenvectors.", icon: <I.BenchMatrix /> },
  { value: "truss", label: "Truss", about: "Build a truss and read the force in every member.", icon: <I.BenchTruss /> },
  { value: "shapes", label: "Shapes", about: "Every named shape, exact: from a circle to the 600-cell.", icon: <I.BenchShapes /> },
];

export const TOOLSET: Record<Mode, { title: string; items: Item[] }[]> = {
  solid: [
    {
      title: "Draw",
      items: [
        { tool: "sketch", name: "Sketch", about: "Draw by hand. Rough shapes are straightened and snapped.", hint: "Draw a closed shape on the grid. Rough is fine: it will be straightened and snapped.", key: "S", icon: <I.Sketch /> },
        { tool: "rect", name: "Rectangle", about: "Drag from corner to corner. Shift makes a square.", hint: "Drag from corner to corner. Hold Shift for a square.", key: "R", icon: <I.Rect /> },
        { tool: "circle", name: "Circle", about: "Drag out from the centre.", hint: "Press at the centre and drag out the radius.", key: "C", icon: <I.Circle /> },
        { tool: "ngon", name: "Polygon", about: "A regular polygon with 3 to 24 sides.", hint: "Press at the centre and drag out a corner.", key: "G", icon: <I.Ngon /> },
      ],
    },
    {
      title: "Shape",
      items: [
        { tool: "select", name: "Select", about: "Drag handles, or type into a dimension.", hint: "Drag a handle, or type into a dimension. Hold Alt to move without snapping.", key: "V", icon: <I.Select /> },
        { tool: "pull", name: "Pull", about: "Drag the shape upward into a solid.", hint: "Drag the shape upward to give it height.", key: "P", icon: <I.Pull /> },
        { tool: "measure", name: "Measure", about: "The distance between any two points. Corners and midpoints are magnetic.", hint: "Click two points. Corners, midpoints and edges are magnetic.", key: "M", icon: <I.Measure /> },
        { tool: "angle", name: "Angle", about: "The angle at a corner, between any two points. Corners and midpoints are magnetic.", hint: "Click a point, then the corner, then a second point. Esc puts the tool away.", key: "N", icon: <I.Angle /> },
        orbit,
      ],
    },
    {
      title: "Study",
      items: [
        { study: "cubes", name: "Unit cubes", about: "Fill the solid with cubes and peel the layers.", icon: <I.Cubes /> },
        { study: "unfold", name: "Net", about: "Open the solid out flat.", icon: <I.Net /> },
        { study: "slice", name: "Slice", about: "Cut with a plane at any height and angle.", icon: <I.Slice /> },
        { study: "optimize", name: "Least area", about: "Find the shape that needs the least material for its volume.", icon: <I.Optimize /> },
      ],
    },
    {
      title: "Show",
      items: [
        { layer: "dims", name: "Dimensions", about: "The sizes written on the model. Type into one to change it.", icon: <I.Dimensions />, key: "D" },
        { layer: "axes", name: "Axes", about: "The x, y and z axes from the origin.", icon: <I.Axes /> },
      ],
    },
  ],
  surface: [
    { title: "Tools", items: [{ ...look, name: "Place", about: "Click the surface to set the starting point.", hint: "Click the surface to place the start point. Drag to orbit." }, orbit] },
    {
      title: "Show",
      items: [
        { layer: "contours", name: "Contours", about: "Lines of equal height. Every fifth one is heavier.", icon: <I.Contours /> },
        { layer: "mesh", name: "Mesh", about: "Lines of constant x and y.", icon: <I.MeshLines /> },
        { layer: "floor", name: "Floor map", about: "The same surface seen from above, laid on the floor.", icon: <I.FloorMap /> },
        { layer: "tangent", name: "Tangent plane", about: "The plane that touches the surface at the start point, with the gradient.", icon: <I.Tangent /> },
      ],
    },
  ],
  field: [
    { title: "Tools", items: [look, orbit] },
    {
      title: "Show",
      items: [
        { layer: "flow", name: "Flow", about: "Comets carried along by the field.", icon: <I.Flow /> },
        { layer: "darts", name: "Darts", about: "Direction and strength on a lattice.", icon: <I.Darts /> },
      ],
    },
  ],
  matrix: [
    { title: "Tools", items: [look, orbit] },
    {
      title: "Show",
      items: [
        { layer: "lattice", name: "Lattice", about: "The grid of space, before and after.", icon: <I.Lattice /> },
        { layer: "eigen", name: "Eigenvectors", about: "Directions the matrix stretches but does not turn.", icon: <I.Eigen /> },
        { layer: "sphere", name: "Unit sphere", about: "What the matrix makes of a sphere: an ellipsoid.", icon: <I.Ellipsoid /> },
      ],
    },
  ],
  truss: [
    {
      title: "Build",
      items: [
        { tool: "select", name: "Select", about: "Move joints. Click a member to read its force.", hint: "Drag a joint and watch the forces change. Click a member to read it.", key: "V", icon: <I.Select /> },
        { tool: "node", name: "Joint", about: "Click the grid to add a joint.", hint: "Click the grid to add a joint.", key: "J", icon: <I.Joint /> },
        { tool: "member", name: "Member", about: "Join two joints with a bar.", hint: "Click one joint, then another, to join them.", key: "M", icon: <I.Member /> },
        { tool: "support", name: "Support", about: "Cycle a joint between pin, roller and free.", hint: "Click a joint to cycle its support: pin, roller, none.", key: "U", icon: <I.Support /> },
        { tool: "load", name: "Load", about: "Add or remove a load on a joint.", hint: "Click a joint to add or remove a load.", key: "L", icon: <I.Load /> },
        { tool: "erase", name: "Erase", about: "Remove a joint or a member.", hint: "Click a joint or a member to remove it.", key: "E", icon: <I.Erase /> },
        orbit,
      ],
    },
    {
      title: "Show",
      items: [
        { layer: "forces", name: "Forces", about: "The axial force on every member.", icon: <I.Forces /> },
        { layer: "deflection", name: "Deflection", about: "The loaded shape, magnified until it can be seen.", icon: <I.Deflect /> },
      ],
    },
  ],
  shapes: [
    { title: "Tools", items: [{ ...look, name: "Look", about: "Drag to turn the view around the shape.", hint: "Drag to orbit, scroll to zoom. Press L to open the library." }, orbit] },
    {
      title: "Study",
      items: [{ layer: "section", name: "Section", about: "Cut a closed shape with a plane and read the section: area, perimeter, centroid, second moments.", icon: <I.Section />, key: "X" }],
    },
    {
      title: "Show",
      items: [
        { layer: "faces", name: "Faces", about: "Faces, filled regions and surfaces.", icon: <I.Faces /> },
        { layer: "edges", name: "Edges", about: "Edges, outlines and curves.", icon: <I.Edges /> },
        { layer: "box", name: "Bounding box", about: "The smallest box square to the axes that holds the shape, with its three sizes.", icon: <I.Bounds />, key: "B" },
        { layer: "axes", name: "Axes", about: "The x, y and z axes of the shape's own coordinates.", icon: <I.Axes /> },
        { layer: "corners", name: "Vertices", about: "A point on every corner of a shape with flat faces.", icon: <I.Vertices /> },
      ],
    },
  ],
};

export const toolsFor = (mode: Mode): ToolDef[] => TOOLSET[mode].flatMap((g) => g.items).filter((i): i is ToolDef => "tool" in i);
export const layersFor = (mode: Mode): LayerDef[] => TOOLSET[mode].flatMap((g) => g.items).filter((i): i is LayerDef => "layer" in i);

/** Can this layer be shown now? Some need a certain kind of shape. Returns the reason when not. */
export function layerBlocked(layer: Layer | "eigen", s: State): string | null {
  if (s.scene.mode !== "shapes") return null;
  const info = s.shape;
  if (layer === "section" && !(info?.ok && info.solid)) return "Needs a closed shape, such as a polyhedron or a sphere.";
  if (layer === "corners" && !(info?.ok && (info.corners ?? 0) > 0)) return "Only for shapes with flat faces and up to 2,500 corners.";
  if ((layer === "box" || layer === "axes") && !(info?.ok && info.kind !== "hyper")) return "Not for shapes from four or more dimensions.";
  return null;
}
export const layerReady = (layer: Layer | "eigen", s: State) => !layerBlocked(layer, s);

/** What the person at the canvas should do next. */
export function hintFor(s: State): string {
  const { tool, armed } = s.ui;
  if (armed) return `Click an edge or a face of the model to bind ${armed.name}. Esc cancels.`;
  if (s.scene.mode === "shapes" && s.ui.layers.section && s.shape?.solid) return "Drag the square handle to move the cutting plane. Tilt and turn it in the panel.";
  if (s.scene.mode === "solid" && tool === "pull") {
    if (s.metrics.solid) return "Drag the square handle to change the height.";
    if (!s.scene.solid.shape) return "Draw a shape first.";
  }
  return toolsFor(s.scene.mode).find((t) => t.tool === tool)?.hint ?? orbit.hint;
}
