/* tslint:disable */
/* eslint-disable */

/**
 * Which channel of the set. `Indices` and `TriFace` are `u32`, the rest `f32`.
 */
export enum Chan {
    Positions = 0,
    Normals = 1,
    Uvs = 2,
    Others = 3,
    Params = 4,
    Scalars = 5,
    Indices = 6,
    TriFace = 7,
}

export class Engine {
    free(): void;
    [Symbol.dispose](): void;
    static atlas_catalog(): string;
    /**
     * Ids of matching entries, best first, as a JSON array.
     */
    static atlas_search(query: string, level: string, subject: string): string;
    /**
     * Dimensional analysis. `dims` holds length, force and time exponents
     * per name; a NaN length exponent marks the variable as unbound.
     */
    check_units(src: string, names: string, dims: Float32Array | number[], length_unit: string, force_unit: string): string;
    /**
     * Symbolic derivative of the right side with respect to `var`.
     */
    differentiate(src: string, _var: string): string;
    /**
     * Eigenvalues, eigenvectors, determinant and singular values of a
     * row-major 3x3 matrix.
     */
    eigen(m: Float64Array | number[]): string;
    /**
     * Value of the right side (`side = 0`) or left side (`side = 1`).
     * `names` is comma-separated and lines up with `values`.
     */
    evaluate(src: string, names: string, values: Float64Array | number[], side: number): number;
    /**
     * Raise the outline to `height`. A height of zero removes the solid and
     * leaves the flat sketch.
     */
    extrude(height: number): boolean;
    /**
     * Describe the face a picked triangle belongs to.
     */
    face_info(triangle: number): string;
    /**
     * Sample arrows on a lattice into the Arrows buffer. Returns the
     * largest magnitude.
     */
    field_arrows(per_axis: number, half: number, t: number): number;
    field_flux_sphere(cx: number, cy: number, cz: number, radius: number, t: number): number;
    field_flux_square(cx: number, cy: number, cz: number, nx: number, ny: number, nz: number, half: number, t: number): number;
    /**
     * Field value, divergence and curl at a point.
     */
    field_probe(x: number, y: number, z: number, t: number): string;
    field_seed(count: number, half: number, seed: number): void;
    field_set(fx: string, fy: string, fz: string): string;
    /**
     * Advance the flow particles by `dt` with RK4.
     */
    field_step(t: number, dt: number): void;
    /**
     * Fill the solid with whole cubes of edge `unit`.
     */
    fill_cubes(unit: number): string;
    history_clear(): void;
    history_push(label: string, key: string, state: string): void;
    history_redo(): string | undefined;
    history_seal(): void;
    history_status(): string;
    history_undo(): string | undefined;
    /**
     * Build the reference lattice: grid lines on the three coordinate planes.
     */
    lattice_build(half: number): void;
    /**
     * Number of elements in a buffer.
     */
    len(group: Group, chan: Chan): number;
    /**
     * Mass properties per unit density of the solid (`Group::Solid`) or the
     * closed library shape (`Group::Shape`), by the divergence theorem.
     */
    mass_properties(group: Group): string;
    /**
     * Exact measures of the outline and the solid.
     */
    metrics(): string;
    /**
     * Minimum of the right side over `var` in `[a, b]`.
     */
    minimize(src: string, _var: string, names: string, values: Float64Array | number[], a: number, b: number): string;
    constructor();
    /**
     * Parse an expression or equation and list its variables.
     */
    parse(src: string): string;
    /**
     * The current outline as packed xy pairs.
     */
    profile(): Float64Array;
    /**
     * Address of a buffer in WebAssembly memory.
     */
    ptr(group: Group, chan: Chan): number;
    /**
     * Does the Pythagorean theorem apply to this triangle (packed xy)?
     * `vertex` pins the corner to test, or -1 for the one nearest 90°.
     */
    pythagorean(points: Float64Array | number[], vertex: number): string;
    /**
     * Classify a raw stroke given as packed xy pairs. Returns the shape and
     * its outline as JSON, or `null`.
     */
    rationalize(points: Float32Array | number[], grid: number): string;
    /**
     * Sample the right side over `var` in `[a, b]` into the Samples buffer
     * as xy pairs. Returns the number of points.
     */
    sample(src: string, _var: string, names: string, values: Float64Array | number[], a: number, b: number, n: number): number;
    /**
     * Set the base outline from packed xy pairs.
     */
    set_profile(points: Float64Array | number[]): boolean;
    /**
     * Set the base outline from a shape description. Returns false when the
     * shape has no closed outline.
     */
    set_shape(shape_json: string): boolean;
    /**
     * Build a library shape into the Shape* and Hyper buffers. `params` is
     * a JSON object of values by key. Returns its facts, notes, animation and
     * framing as JSON.
     */
    shape_build(id: string, params: string): string;
    /**
     * Cut the closed library shape with a plane. Fills the ShapeCut and
     * ShapeCutLine buffers and returns the section's properties.
     */
    shape_section(px: number, py: number, pz: number, nx: number, ny: number, nz: number): string;
    /**
     * The shape library: families and every shape with its parameters.
     */
    static shapes_catalog(): string;
    /**
     * Ids of shapes matching the query, best first, as a JSON array.
     */
    static shapes_search(query: string, family: string): string;
    /**
     * Cut the solid with a plane. Fills the section buffers.
     */
    slice(px: number, py: number, pz: number, nx: number, ny: number, nz: number): string;
    /**
     * Solve an equation for `target`, holding the other variables fixed.
     */
    solve(src: string, target: string, names: string, values: Float64Array | number[], lo: number, hi: number): string;
    /**
     * Smooth polyline through control points (packed xy), for open strokes.
     */
    spline(points: Float64Array | number[], closed: boolean): Float64Array;
    /**
     * Gradient descent from `(x, y)`; fills the Path buffer and returns the
     * number of points.
     */
    surface_descend(x: number, y: number, t: number, rate: number, steps: number, half: number): number;
    /**
     * Rebuild the surface mesh on an `n × n` grid over `[-half, half]²`.
     */
    surface_mesh(n: number, half: number, t: number): string;
    /**
     * `[height, ∂f/∂x, ∂f/∂y]` at a point.
     */
    surface_probe(x: number, y: number, t: number): Float64Array;
    surface_set(src: string): string;
    /**
     * Solve a truss given as JSON. Fills the Truss ribbon with one segment
     * per member whose scalar is its utilization (-1 compression .. +1 tension).
     */
    truss_solve(model_json: string): string;
    /**
     * Unfold the solid into its net. `t` runs from 0 (folded) to 1 (flat).
     */
    unfold(t: number, star: boolean): boolean;
    static version(): string;
    /**
     * Deform the lattice and the solid by the matrix, blended from the
     * identity (`k = 0`) to the full map (`k = 1`).
     */
    warp(m: Float64Array | number[], k: number): boolean;
}

/**
 * Which buffer set to read.
 */
export enum Group {
    Solid = 0,
    Footprint = 1,
    Edges = 2,
    Ink = 3,
    Section = 4,
    SectionLine = 5,
    Unfold = 6,
    UnfoldLine = 7,
    Cubes = 8,
    Surface = 9,
    Path = 10,
    Particles = 11,
    Arrows = 12,
    Lattice = 13,
    Warp = 14,
    WarpEdges = 15,
    Truss = 16,
    Samples = 17,
    /**
     * A library shape: its faces and surfaces.
     */
    Shape = 18,
    /**
     * A library shape's lines, by tone.
     */
    ShapeInk = 19,
    ShapeFaint = 20,
    ShapeAccent = 21,
    /**
     * A library shape's point cloud.
     */
    ShapePoints = 22,
    /**
     * A shape in four or more dimensions: `Positions` holds `dim` coordinates
     * per vertex, `Indices` its surface triangles.
     */
    Hyper = 23,
    /**
     * Edges of the same shape, as index pairs in `Indices`.
     */
    HyperEdges = 24,
    /**
     * A plane's cut through a closed library shape: the filled section.
     */
    ShapeCut = 25,
    /**
     * The same cut's outline.
     */
    ShapeCutLine = 26,
    /**
     * Corners of a faceted library shape, one point each.
     */
    ShapeCorners = 27,
}

export type InitInput = RequestInfo | URL | Response | BufferSource | WebAssembly.Module;

export interface InitOutput {
    readonly memory: WebAssembly.Memory;
    readonly __wbg_engine_free: (a: number, b: number) => void;
    readonly engine_atlas_catalog: (a: number) => void;
    readonly engine_atlas_search: (a: number, b: number, c: number, d: number, e: number, f: number, g: number) => void;
    readonly engine_check_units: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number, j: number, k: number, l: number) => void;
    readonly engine_differentiate: (a: number, b: number, c: number, d: number, e: number, f: number) => void;
    readonly engine_eigen: (a: number, b: number, c: number, d: number) => void;
    readonly engine_evaluate: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number) => number;
    readonly engine_extrude: (a: number, b: number) => number;
    readonly engine_face_info: (a: number, b: number, c: number) => void;
    readonly engine_field_arrows: (a: number, b: number, c: number, d: number) => number;
    readonly engine_field_flux_sphere: (a: number, b: number, c: number, d: number, e: number, f: number) => number;
    readonly engine_field_flux_square: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number) => number;
    readonly engine_field_probe: (a: number, b: number, c: number, d: number, e: number, f: number) => void;
    readonly engine_field_seed: (a: number, b: number, c: number, d: number) => void;
    readonly engine_field_set: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number) => void;
    readonly engine_field_step: (a: number, b: number, c: number) => void;
    readonly engine_fill_cubes: (a: number, b: number, c: number) => void;
    readonly engine_history_clear: (a: number) => void;
    readonly engine_history_push: (a: number, b: number, c: number, d: number, e: number, f: number, g: number) => void;
    readonly engine_history_redo: (a: number, b: number) => void;
    readonly engine_history_seal: (a: number) => void;
    readonly engine_history_status: (a: number, b: number) => void;
    readonly engine_history_undo: (a: number, b: number) => void;
    readonly engine_lattice_build: (a: number, b: number) => void;
    readonly engine_len: (a: number, b: number, c: number) => number;
    readonly engine_mass_properties: (a: number, b: number, c: number) => void;
    readonly engine_metrics: (a: number, b: number) => void;
    readonly engine_minimize: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number, j: number, k: number, l: number) => void;
    readonly engine_new: () => number;
    readonly engine_parse: (a: number, b: number, c: number, d: number) => void;
    readonly engine_profile: (a: number, b: number) => void;
    readonly engine_ptr: (a: number, b: number, c: number) => number;
    readonly engine_pythagorean: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly engine_rationalize: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly engine_sample: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number, j: number, k: number, l: number) => number;
    readonly engine_set_profile: (a: number, b: number, c: number) => number;
    readonly engine_set_shape: (a: number, b: number, c: number) => number;
    readonly engine_shape_build: (a: number, b: number, c: number, d: number, e: number, f: number) => void;
    readonly engine_shape_section: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number) => void;
    readonly engine_shapes_catalog: (a: number) => void;
    readonly engine_shapes_search: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly engine_slice: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number) => void;
    readonly engine_solve: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number, j: number, k: number, l: number) => void;
    readonly engine_spline: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly engine_surface_descend: (a: number, b: number, c: number, d: number, e: number, f: number, g: number) => number;
    readonly engine_surface_mesh: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly engine_surface_probe: (a: number, b: number, c: number, d: number, e: number) => void;
    readonly engine_surface_set: (a: number, b: number, c: number, d: number) => void;
    readonly engine_truss_solve: (a: number, b: number, c: number, d: number) => void;
    readonly engine_unfold: (a: number, b: number, c: number) => number;
    readonly engine_version: (a: number) => void;
    readonly engine_warp: (a: number, b: number, c: number, d: number) => number;
    readonly __wbindgen_externrefs: WebAssembly.Table;
    readonly __wbindgen_add_to_stack_pointer: (a: number) => number;
    readonly __wbindgen_export: (a: number, b: number, c: number) => void;
    readonly __wbindgen_export2: (a: number, b: number) => number;
    readonly __wbindgen_export3: (a: number, b: number, c: number, d: number) => number;
    readonly __wbindgen_start: () => void;
}

export type SyncInitInput = BufferSource | WebAssembly.Module;

/**
 * Instantiates the given `module`, which can either be bytes or
 * a precompiled `WebAssembly.Module`.
 *
 * @param {{ module: SyncInitInput }} module - Passing `SyncInitInput` directly is deprecated.
 *
 * @returns {InitOutput}
 */
export function initSync(module: { module: SyncInitInput } | SyncInitInput): InitOutput;

/**
 * If `module_or_path` is {RequestInfo} or {URL}, makes a request and
 * for everything else, calls `WebAssembly.instantiate` directly.
 *
 * @param {{ module_or_path: InitInput | Promise<InitInput> }} module_or_path - Passing `InitInput` directly is deprecated.
 *
 * @returns {Promise<InitOutput>}
 */
export default function __wbg_init (module_or_path?: { module_or_path: InitInput | Promise<InitInput> } | InitInput | Promise<InitInput>): Promise<InitOutput>;
