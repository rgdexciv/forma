# Forma

Sketch a 2D shape, pull it into 3D, and bind live equations to it. Drag the model and the math follows. Type a target value into an equation and the model reshapes to meet it.

Free to use in the browser, with no accounts, tiers or paywalls. A first visit needs no network beyond loading the page: work is saved in the browser.

## What it does

**Solid bench**

- Draw by hand, or with exact rectangle, circle and polygon tools that show their size as you drag. Freehand strokes are recognised as rectangles, circles, triangles, regular polygons, irregular polygons or curves, then straightened and snapped to the grid.
- Pull a shape upward to extrude it. The camera tilts from the flat drafting view into 3D as the solid rises.
- Dimension callouts sit on the model and can be typed into. A callout also accepts an expression of time, such as `4 + 2*sin(t)`.
- Equations are parsed as you type. Variables bind to edges, faces and measures of the model, by name or by clicking the model. Units are checked.
- Forward: change a dimension and every equation updates. Backward: type a value for a result, and the solver finds the free dimension that produces it. If several are free, you choose which gives way. Locks hold a dimension still.
- A formula's assumptions are checked against the model. Skew a right triangle and the Pythagorean theorem explains why it no longer applies and offers the Law of Cosines.
- Equations are typeset as you would write them on paper. Any of them can be graphed against one of its variables, with the tangent and the exact symbolic derivative, and dragging along the curve reshapes the model. Dragging sideways across a variable's name changes its value.
- A measuring tool gives the distance between any two points, with its x, y and z parts. Corners, midpoints and edges are magnetic.
- Studies: fill with unit cubes and peel layers, unfold into a net, slice with a plane (live area and perimeter), and find the least surface area at fixed volume on a linked graph.

**Surface bench**: plot `z = f(x, y)` with axes, coloured by slope with level contours, over its own map on the floor. Show the tangent plane and gradient at a point, and roll that point downhill by gradient descent.

**Field bench**: a 3D vector field as a lattice of darts and as comets carried by RK4 steps, with flux through a sphere or square, divergence and curl.

**Matrix bench**: a 3x3 matrix deforms the lattice and a solid, blended in from the identity. Eigenvalues (real and complex), eigenvector axes, and the ellipsoid the unit sphere becomes.

**Truss bench**: build a plane or space truss with pinned and roller supports and loads. Members are solved by the direct stiffness method on every edit and coloured by axial force: blue for tension, red for compression. The loaded shape can be drawn with its movement magnified.

**Shapes bench and library**: 363 named shapes, from a circle to the 600-cell, built exactly and measured exactly. Press `L` (or the library button) to search them by name or another name ("soccer ball", "trapezium", "glome"). Every shape has its own controls and a table of exact measures: the closed form as written on paper, and its value to ten figures. Families: everyday flat shapes, triangles, quadrilaterals, polygons by side count, basic solids, curved flat shapes, star polygons, symbols, prisms and their kin, the Platonic, Archimedean, Catalan, Kepler–Poinsot and all 92 Johnson solids, other polyhedra, conic sections and classic curves, spirals, curved solids and surfaces, topological shapes, fractals, tilings, and shapes in four and more dimensions.

The shapes that cannot be drawn whole are still drawn exactly:

- A megagon or myriagon can be zoomed into one corner. Each corner turns by less than a thousandth of a degree, which no zoom can show, so a radial stretch magnifies only the direction toward the centre: the edges stay straight and the circle they fall short of stays curved. The numbers are always the true ones.
- The apeirogon is drawn in the Poincaré disk of the hyperbolic plane, where all of its infinitely many vertices fit; a slider walks along it, one vertex to the next.
- The Alexander horned sphere grows new horns as you zoom, so it is complete to the screen's resolution at every scale.
- The gömböc is a closed-form convex body with one stable and one unstable point of balance, proved by the tests; drop it in any position and it rolls to rest the same way up.
- The Möbius strip and Klein bottle are measured for what they have (area, edges, Euler characteristic, one side); the strip can be thickened into a solid with a volume, and the Klein bottle has a four-dimensional version that does not pass through itself.
- Kepler–Poinsot solids are cut by their own face planes, so the volume you see and the volume counted with density are both exact, and the visible surface is a closed solid that can be printed.
- The Calabi–Yau manifold is six-dimensional: Forma draws Hanson's exact slice of the quintic, including its infinite ends, and sweeps through the other slices.

Shapes in four and more dimensions turn in their own space and are projected live; colour is the hidden coordinate. The Mandelbrot and Julia sets and the Mandelbulb are computed per pixel on the GPU.

**Engineering tools**: a units and precision setting in the top bar (decimal places or significant figures; fixed, scientific or engineering notation; degrees or radians) that every reading follows. A Properties section for any closed solid, on the Solid bench or from the library: pick a material (or type a density) for its mass, centroid, inertia tensor, principal moments and axes, radii of gyration and bounding box, integrated exactly over flat faces and over the drawn mesh for curved ones (the panel says which). On the Shapes bench, a section plane cuts any closed shape and gives the cut's area, perimeter, centroid and second moments of area; bounding box, axes and vertex layers. On the Solid bench, an angle tool, axes and dimension layers, and a grid and snap setting (grid step and angle step).

**View**: solids are drawn as refracting glass, opaque clay or x-ray, in perspective or parallel projection. A view cube turns with the model: click a face to look from that side, drag it to orbit. `Ctrl K` opens a command list with every tool, view, export and formula. The canvas is drawn as sharply as the device can keep moving smoothly: frames that come slowly lower the sharpness a step, and it rises again when there is time to spare.

**Export**: an image (with or without background), an STL in millimetres for 3D printing, the unfolded net as an SVG at true size to print, cut and fold, or a link that opens as an independent copy.

**Math Atlas**: 40 formulas across arithmetic, geometry, trigonometry, calculus, linear algebra, differential equations, probability and statistics, and engineering mechanics. Each lists its variables, units, assumptions and worked steps, and loads an interactive model.

**Teach** (`T`): build a lesson as a ladder of steps on one workspace, each with an optional question and the option to hide values so the class predicts first. Next glides the model from one step to the next. A clean stage shows only the model, the question and its values, for the big screen; the arrow keys and a presentation clicker's page keys step through. To present from a phone or tablet, scan the code on the big screen: Forma opens on the phone with the model on it, and the big screen shows whatever the phone shows (the model, the camera, the bench, each lesson step). The big screen asks before it lets a device in, and if both devices hold a workspace the phone asks which one goes up. On a phone the workspace has a bar under the thumb: Model, Library, Lesson, Screen.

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
  shapes/                the shape library: kit (meshes, tubes, revolution, implicit surfaces,
                         quadrature), one module per family, catalogue and search
  history.rs             undo and redo
apps/web                 TypeScript. Next.js, Three.js, GSAP, Tailwind.
  src/wasm               the compiled package and a typed wrapper
  src/shaders            GLSL: studio lighting, drafting grid, refracting glass, ground shadow,
                         constant-width lines (plain, ink reveal, stress), surface map, flow
  src/canvas             stage, camera rig, shadow, HTML overlay, one view per bench
  src/lib                the link between two devices (relay, encryption, signing), exports, number formats
  src/store              scene graph, actions, IndexedDB, share links, lessons, presenting
  src/components         tool palette and glyphs, inspector panels, typesetting, plots,
                         command list, Atlas, shape library, Teach, presenting
```

The engine owns its vertex, index and scalar buffers. The browser reads them as typed-array views directly on WebAssembly memory, so a drag rewrites a buffer in place and the GPU upload is the only copy. Small structured answers (measures, solver results) cross as JSON.

The glass is drawn in two passes. The table (backdrop, grid, shadow and far edges) goes to a texture first; each point on the front of the solid then follows its refracted ray through the block and reads that texture where the ray comes out, with red, green and blue bent by slightly different amounts.

## Run it

The compiled WebAssembly is checked in, so the web app runs without a Rust toolchain.

```bash
cd apps/web
npm install
npm run dev          # http://localhost:5180
```

To change the Rust core you need Rust with the `wasm32-unknown-unknown` target and `wasm-pack`:

```bash
cargo test -p forma-core     # all Rust tests, including every shape
bash scripts/build-wasm.sh   # rebuilds apps/web/src/wasm/pkg and apps/web/public/wasm
```

On Windows the Rust steps run inside WSL; `scripts/wsl-cargo.sh` and `scripts/wsl-setup.sh` are the wrappers used during development.

## Tests

```bash
cargo test -p forma-core           # geometry, parser, solver, eigen, fields, truss, atlas
cd apps/web && npm run test:e2e    # 33 browser tests against the running app
cd apps/web && npm run test:net    # presenting from a phone over the real relays (needs the internet)
```

The browser tests use Microsoft Edge by default (`PW_CHANNEL=chrome` to change). They include the two acceptance scenarios:

1. **Double-volume**: draw a rectangle, set 4 cm x 3 cm, extrude to 5 cm (V = 60), drag to 10 cm (V = 120, base area 12), lock `w` and `d`, enter V = 96, and the height solves to 8.00 cm.
2. **Truss load**: build a triangle truss with a pin, a roller and a downward load, drag the apex down, and compression and the heatmap rise to peak red.

`npm run test:net` opens a big screen and a phone in two browsers that share nothing and checks presenting over the public relays: a direct link, the relays alone, only the port-443 relay, a phone that reloads, a phone that goes silent for 25 seconds, and a code with a forged key.

## Presenting from a phone

There is no server of Forma's own and nothing is stored. The phone runs the whole workspace and sends what changes; the big screen draws it. The two can be on different networks (school Wi-Fi and mobile data, say): every message goes through three public MQTT relays at once, so any of them can fail without dropping the link, and when the two networks allow it the link moves to a direct WebRTC channel. One relay listens on port 443, for networks that let only ordinary web traffic through. Both ends need the internet.

- **Smooth between updates.** A dragged size arrives a few times a second, so the big screen eases the camera toward each pose and blends a shape across the gap instead of stepping.
- **Any screen shape.** The camera travels as a direction and the width of world that fits across, so a portrait phone and a landscape screen each frame the model for themselves.
- **Private.** Every message is end-to-end encrypted (AES-GCM) with a key derived from the code's one-time secret, which sits in the link's `#fragment` and so never reaches any server; the relays see only ciphertext, on a topic name that reveals nothing about the key.
- **Signed.** The big screen and each phone sign what they send with a key of their own. The screen's public key is in the code; a phone's id is a hash of its key. Nobody can speak as another device.
- **No replays.** Each time a phone joins it is given a fresh token that every later message must carry, and messages are numbered, so recordings and the second relay's copies are dropped.
- **Recovers by itself.** A phone that sleeps or loses signal reconnects and sends the whole workspace again. A phone that reloads comes back as the same device (it keeps its key in its own browser), so it is not asked about twice. Both screens are kept awake.
- **The presenter directs the big screen** from the Screen tab: a hold (the screen keeps what it has while the next thing is set up), a blank, a camera that follows the phone, stays put or turns by itself, a drawing style and canvas of its own, and a pointer: touch the model on the phone and a dot shows on that spot of the model on the big screen. Values hidden from the class stay readable on the phone.

## What is trusted

Nothing that arrives from outside.

- **Scenes** from links, storage and other people are rebuilt field by field with type and range checks. A link is refused if it is larger than 512 KB after inflation, and inflation stops at that size.
- **A presenting phone.** The code on the big screen holds a random address, a one-time 128-bit key and the screen's public signing key. The screen shows nothing from a device whose first message is not that key. What it then accepts is a scene (rebuilt by the same validator as a link), lesson steps, picture settings and a camera pose, each checked for type and clamped to a range. Scanning the code is not enough: the big screen asks whoever runs it to allow each device, once. One phone presents at a time, and Take back control ends it from the big screen. A new code is made each time.

## Keyboard

`Ctrl+K` or `/` opens the command list. `L` opens the shape library (on the truss bench `L` is the load tool). `T` opens Teach. On a clean stage, the arrow keys and Page Up/Down step the lesson and `Esc` leaves. `Ctrl+Z` / `Ctrl+Y` undo and redo. `Esc` cancels.

- Solid: `S` sketch, `R` rectangle, `C` circle, `G` polygon, `V` select, `P` pull, `M` measure, `N` angle, `D` dimensions, `O` orbit.
- Shapes: `X` section, `B` bounding box.
- Truss: `V` select, `J` joint, `M` member, `U` support, `L` load, `E` erase, `O` orbit.
- View: `0` 3D, `1` top, `2` front, `3` right, `4` bottom, `5` perspective or parallel, `F` frame, `\` inspector, `A` Atlas.

Every drag handle also moves with the arrow keys.

## Rights

All rights reserved. No licence is granted to copy, modify or redistribute this code.
