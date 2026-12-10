# Forma

Sketch a 2D shape, pull it into 3D, and bind live equations to it. Drag the model and the math follows. Type a target value into an equation and the model reshapes to meet it.

Free to use in the browser, with no accounts, tiers or paywalls. A first visit needs no network beyond loading the page: work is saved in the browser.

## What it does

**Solid bench**

- Freehand strokes are recognised as rectangles, circles, triangles, regular polygons, irregular polygons or curves, then straightened and snapped to the grid.
- Pull a shape upward to extrude it. The camera tilts from the flat drafting view into 3D as the solid rises.
- Dimension callouts sit on the model and can be typed into. A callout also accepts an expression of time, such as `4 + 2*sin(t)`.
- Equations are parsed as you type. Variables bind to edges, faces and measures of the model, by name or by clicking the model. Units are checked.
- Forward: change a dimension and every equation updates. Backward: type a value for a result, and the solver finds the free dimension that produces it. If several are free, you choose which gives way. Locks hold a dimension still.
- A formula's assumptions are checked against the model. Skew a right triangle and the Pythagorean theorem explains why it no longer applies and offers the Law of Cosines.
- Studies: fill with unit cubes and peel layers, unfold into a net, slice with a plane (live area and perimeter), and find the least surface area at fixed volume on a linked graph.

**Surface bench**: plot `z = f(x, y)`, coloured by slope with level contours, and roll a point downhill by gradient descent.

**Field bench**: a 3D vector field as arrows and RK4 flow particles, with flux through a sphere or square, divergence and curl.

**Matrix bench**: a 3x3 matrix deforms the lattice and a solid, blended in from the identity. Eigenvalues (real and complex) and eigenvector axes.

**Truss bench**: build a plane or space truss with pinned and roller supports and loads. Members are solved by the direct stiffness method on every edit and coloured by axial force: blue for tension, red for compression.

**Math Atlas**: 40 formulas across arithmetic, geometry, trigonometry, calculus, linear algebra, differential equations, probability and statistics, and engineering mechanics. Each lists its variables, units, assumptions and worked steps, and loads an interactive model.

**Classroom**: presentation mode, hidden answers, step-by-step working, prediction polls, and freeze-and-fork. An instructor freezes a scene and shares a link; each student gets an independent copy and can send it back for side-by-side comparison.

## How it is built

```
crates/forma-core        Rust. Geometry, equations and solvers, compiled to WebAssembly.
  geometry/              sketch (stroke rationalizer), brep (half-edge solids),
                         slice (plane sections), unfold (hinged nets), ribbon (line quads)
  math/                  ast (lexer, parser, units, symbolic derivative), autodiff (dual
                         numbers), solver (damped Newton, Gauss-Newton), proof (assumptions)
  engineering/           linalg (eigen, SVD, sparse CG), fields (RK4, flux, surfaces),
                         truss (direct stiffness)
  atlas/                 the formula catalogue and its search
  history.rs             undo and redo
apps/web                 TypeScript. Next.js, Three.js, GSAP, Tailwind.
  src/wasm               the compiled package and a typed wrapper
  src/shaders            GLSL: drafting grid, glass solid, constant-width lines (plain, ink
                         reveal, stress heatmap), surface heatmap, flow particles
  src/canvas             stage, camera rig, HTML overlay, one view per bench
  src/store              scene graph, actions, IndexedDB, share links, classroom rooms
  src/components         tool dock, inspector panels, Atlas, Classroom
supabase/migrations      optional table for stored classroom scenes
```

The engine owns its vertex, index and scalar buffers. The browser reads them as typed-array views directly on WebAssembly memory, so a drag rewrites a buffer in place and the GPU upload is the only copy. Small structured answers (measures, solver results) cross as JSON.

## Run it

The compiled WebAssembly is checked in, so the web app runs without a Rust toolchain.

```bash
cd apps/web
npm install
npm run dev          # http://localhost:5180
```

To change the Rust core you need Rust with the `wasm32-unknown-unknown` target and `wasm-pack`:

```bash
cargo test -p forma-core     # 116 tests
bash scripts/build-wasm.sh   # rebuilds apps/web/src/wasm/pkg and apps/web/public/wasm
```

On Windows the Rust steps run inside WSL; `scripts/wsl-cargo.sh` and `scripts/wsl-setup.sh` are the wrappers used during development.

## Tests

```bash
cargo test -p forma-core           # geometry, parser, solver, eigen, fields, truss, atlas
cd apps/web && npm run test:e2e    # 15 browser tests against the running app
```

The browser tests use Microsoft Edge by default (`PW_CHANNEL=chrome` to change). They include the two acceptance scenarios:

1. **Double-volume**: draw a rectangle, set 4 cm x 3 cm, extrude to 5 cm (V = 60), drag to 10 cm (V = 120, base area 12), lock `w` and `d`, enter V = 96, and the height solves to 8.00 cm.
2. **Truss load**: build a triangle truss with a pin, a roller and a downward load, drag the apex down, and compression and the heatmap rise to peak red.

## Classroom sync

With no configuration, share links carry the whole scene and work on any device; live answers and polls reach other tabs of the same browser.

To connect a class across devices, create a Supabase project, enable anonymous sign-ins, run `supabase/migrations/0001_scenes.sql`, and copy `apps/web/.env.example` to `.env.local` with the project URL and anon key. This path is implemented but has not been run against a live project yet.

## Keyboard

`S` sketch, `V` select, `P` pull, `O` orbit, `F` frame, `A` Atlas, `Ctrl+Z` / `Ctrl+Y` undo and redo, `Esc` cancel a binding. Truss: `J` joint, `M` member, `U` support, `L` load, `E` erase. Every drag handle also moves with the arrow keys.

## Rights

All rights reserved. No licence is granted to copy, modify or redistribute this code.
