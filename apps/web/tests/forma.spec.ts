import { expect, test, type Page } from "@playwright/test";

type Pt = { x: number; y: number };

declare global {
  interface Window {
    // eslint-disable-next-line @typescript-eslint/no-explicit-any
    __forma: any;
  }
}

const tid = (page: Page, id: string) => page.locator(`[data-testid="${id}"]`);

async function open(page: Page, url = "/") {
  await page.goto(url);
  await page.waitForSelector('[data-testid="workspace"][data-ready="true"]', { timeout: 90_000 });
  await page.waitForFunction(() => !!window.__forma);
}

const project = (page: Page, x: number, y: number, z: number): Promise<Pt> => page.evaluate(([a, b, c]) => window.__forma.project(a, b, c), [x, y, z]);
const wpp = (page: Page): Promise<number> => page.evaluate(() => window.__forma.wpp());
const state = <T>(page: Page, pick: string): Promise<T> => page.evaluate((p) => new Function("s", `return ${p}`)(window.__forma.store.getState()), pick);

async function settle(page: Page) {
  await page.waitForFunction(() => window.__forma.settled(), null, { timeout: 15_000 });
  await page.waitForTimeout(150);
}

/** Trace a hand-drawn path through world points on the drafting plane. */
async function stroke(page: Page, world: [number, number][], steps = 12) {
  const px: Pt[] = [];
  for (const [x, y] of world) px.push(await project(page, x, y, 0));
  await page.mouse.move(px[0].x, px[0].y);
  await page.mouse.down();
  for (let i = 1; i < px.length; i++) await page.mouse.move(px[i].x, px[i].y, { steps });
  await page.mouse.up();
}

/** Drag an overlay handle straight up by a number of world units. */
async function pull(page: Page, handle: string, units: number, onStep?: () => Promise<void>) {
  const box = (await tid(page, handle).boundingBox())!;
  const k = await wpp(page);
  const x = box.x + box.width / 2;
  const y = box.y + box.height / 2;
  await page.mouse.move(x, y);
  await page.mouse.down();
  const steps = 10;
  for (let i = 1; i <= steps; i++) {
    await page.mouse.move(x, y - ((units / k) * i) / steps);
    if (onStep) await onStep();
  }
  await page.mouse.up();
}

async function type(page: Page, id: string, value: string) {
  const el = tid(page, id);
  await el.fill(value);
  await el.press("Enter");
}

async function loadAtlas(page: Page, query: string, id: string) {
  await tid(page, "atlas-open").click();
  await tid(page, "atlas-search").fill(query);
  await tid(page, `atlas-${id}`).locator("button").first().click();
  await tid(page, `atlas-load-${id}`).click();
  await expect(tid(page, "atlas")).toHaveCount(0);
  await settle(page);
}

// --------------------------------------------------------------------------

test("Double-Volume Test: draw, size, extrude, drag, then solve height from volume", async ({ page }) => {
  await open(page);

  // Open blank canvas.
  await expect(page.getByText("Draw a shape to begin")).toBeVisible();
  expect(await state(page, "s.scene.solid.shape")).toBeNull();
  expect(await page.evaluate(() => window.__forma.pose().polar)).toBeLessThan(0.01);

  // Draw a rectangle, roughly, by hand.
  await stroke(page, [
    [-6.9, -1.1],
    [-2.1, -0.9],
    [-1.9, 1.05],
    [-7.1, 0.9],
    [-6.9, -1.1],
  ]);
  await expect(tid(page, "dim-width")).toBeVisible();
  expect(await state(page, "s.scene.solid.shape.kind")).toBe("rectangle");
  expect(await state(page, "s.scene.solid.shape.angle")).toBe(0);

  // Set 4 cm x 3 cm.
  await tid(page, "dim-width").locator("input").fill("4");
  await tid(page, "dim-width").locator("input").press("Enter");
  await tid(page, "dim-depth").locator("input").fill("3");
  await tid(page, "dim-depth").locator("input").press("Enter");
  await expect(tid(page, "dim-width").locator("input")).toHaveValue("4");
  await expect(tid(page, "dim-depth").locator("input")).toHaveValue("3");
  await expect(tid(page, "dim-width").locator(".unit")).toHaveText("cm");
  await expect(tid(page, "m-base-area")).toHaveText("12.00");

  // Extrude to 5 cm: V = 60 cm3. The camera leaves the flat drafting view.
  await pull(page, "handle-height", 5);
  await settle(page);
  expect(await state(page, "s.scene.solid.height")).toBe(5);
  await expect(tid(page, "var-1-V")).toHaveValue("60.00");
  await expect(tid(page, "var-1-h")).toHaveValue("5.00");
  expect(await page.evaluate(() => window.__forma.pose().polar)).toBeGreaterThan(0.8);
  const before = await page.evaluate(() => window.__forma.solidBuffer());

  // Drag height to 10 cm: V = 120 cm3 while the base area stays 12 cm2.
  const seen: number[] = [];
  await pull(page, "handle-height", 5, async () => {
    seen.push(await state<number>(page, "s.metrics.volume"));
  });
  await settle(page);
  expect(await state(page, "s.scene.solid.height")).toBe(10);
  await expect(tid(page, "var-1-V")).toHaveValue("120.00");
  await expect(tid(page, "var-0-A")).toHaveValue("12.00");
  await expect(tid(page, "m-base-area")).toHaveText("12.00");
  // The volume followed the hand continuously, never stepping backward.
  expect(seen.length).toBeGreaterThan(5);
  expect([...seen].sort((a, b) => a - b)).toEqual(seen);
  expect(seen[0]).toBeGreaterThanOrEqual(60);
  // The drag rewrote the engine's vertex buffer in place: same address, same length.
  const after = await page.evaluate(() => window.__forma.solidBuffer());
  expect(after.ptr).toBe(before.ptr);
  expect(after.len).toBe(before.len);

  // Lock w and d, enter V = 96: the height solves to 8.00 cm.
  await tid(page, "lock-1-w").click();
  await tid(page, "lock-1-d").click();
  await expect(tid(page, "lock-1-w")).toHaveAttribute("aria-pressed", "true");
  await type(page, "var-1-V", "96");
  await settle(page);
  await expect(tid(page, "var-1-h")).toHaveValue("8.00");
  await expect(tid(page, "var-1-V")).toHaveValue("96.00");
  await expect(tid(page, "dim-height").locator("input")).toHaveValue("8");
  expect(await state<number>(page, "s.scene.solid.height")).toBeCloseTo(8, 9);
  expect(await state<number>(page, "s.metrics.volume")).toBeCloseTo(96, 9);
  // w and d did not move.
  expect(await state(page, "[s.scene.solid.shape.w, s.scene.solid.shape.d]")).toEqual([4, 3]);
});

test("Truss Load Test: build a triangle truss, drag the apex down, compression and heat rise", async ({ page }) => {
  await open(page);
  await page.getByRole("radio", { name: "Truss" }).click();
  await settle(page);

  // Clear the example and build the truss by hand.
  await tid(page, "tool-erase").click();
  for (let i = 0; i < 3; i++) await tid(page, "truss-node-0").click();
  expect(await state(page, "s.scene.truss.nodes.length")).toBe(0);

  await tid(page, "tool-node").click();
  for (const [x, z] of [
    [-4, 0],
    [4, 0],
    [0, 5],
  ]) {
    const p = await project(page, x, 0, z);
    await page.mouse.click(p.x, p.y);
  }
  expect(await state(page, "s.scene.truss.nodes")).toEqual([
    [-4, 0, 0],
    [4, 0, 0],
    [0, 0, 5],
  ]);

  await tid(page, "tool-member").click();
  for (const [a, b] of [
    [0, 1],
    [0, 2],
    [1, 2],
  ]) {
    await tid(page, `truss-node-${a}`).click();
    await tid(page, `truss-node-${b}`).click();
  }
  expect(await state(page, "s.scene.truss.members")).toEqual([
    [0, 1],
    [0, 2],
    [1, 2],
  ]);
  // No supports yet: the solver says why it cannot answer.
  await expect(tid(page, "truss-error")).toContainText("support");

  await tid(page, "tool-support").click();
  await tid(page, "truss-node-0").click(); // pin
  await tid(page, "truss-node-1").click(); // pin
  await tid(page, "truss-node-1").click(); // roller
  expect(await state(page, "s.scene.truss.supports")).toEqual([
    { node: 0, kind: "pin" },
    { node: 1, kind: "roller" },
  ]);

  await tid(page, "tool-load").click();
  await tid(page, "truss-node-2").click();
  await tid(page, "tool-select").click();
  await tid(page, "truss-node-2").click();
  await type(page, "load-z", "-500");
  expect(await state(page, "s.scene.truss.loads")).toEqual([{ node: 2, force: [0, 0, -500] }]);

  // Hand statics: each rafter carries 250 / sin(theta), sin = 5 / sqrt(41).
  const rafter = (h: number) => 250 / (h / Math.hypot(4, h));
  await expect(tid(page, "max-compression")).toHaveText(rafter(5).toFixed(1));
  await expect(tid(page, "max-tension")).toHaveText((250 / (5 / 4)).toFixed(1));
  await expect(tid(page, "reaction-0")).toContainText("250.0 up");
  await expect(tid(page, "reaction-1")).toContainText("250.0 up");

  const heat0 = await page.evaluate(() => window.__forma.trussHeat());
  const red = await page.evaluate(() => getComputedStyle(document.documentElement).getPropertyValue("--compression").trim());
  expect(heat0[1].scalar).toBeCloseTo(-rafter(5) / 500, 4);
  expect(heat0[0].scalar).toBeGreaterThan(0); // the tie is in tension

  // Drag the apex down from z = 5 to z = 2.
  const from = (await tid(page, "truss-node-2").boundingBox())!;
  const to = await project(page, 0, 0, 2);
  const cx = from.x + from.width / 2;
  const cy = from.y + from.height / 2;
  await page.mouse.move(cx, cy);
  await page.mouse.down();
  const compression: number[] = [];
  const heat: number[] = [];
  for (let i = 1; i <= 6; i++) {
    await page.mouse.move(cx + ((to.x - cx) * i) / 6, cy + ((to.y - cy) * i) / 6);
    compression.push(Number(await tid(page, "max-compression").textContent()));
    heat.push((await page.evaluate(() => window.__forma.trussHeat()))[1].scalar);
  }
  await page.mouse.up();
  expect(await state(page, "s.scene.truss.nodes[2]")).toEqual([0, 0, 2]);

  // Compression magnitude increases at every step of the drag.
  expect(compression[0]).toBeGreaterThan(rafter(5));
  for (let i = 1; i < compression.length; i++) expect(compression[i]).toBeGreaterThan(compression[i - 1]);
  await expect(tid(page, "max-compression")).toHaveText(rafter(2).toFixed(1));

  // The heatmap attribute shifts toward peak red and reaches it.
  for (let i = 1; i < heat.length; i++) expect(heat[i]).toBeLessThanOrEqual(heat[i - 1]);
  const heat1 = await page.evaluate(() => window.__forma.trussHeat());
  expect(heat1[1].scalar).toBe(-1);
  expect(heat1[2].scalar).toBe(-1);
  const hex = (c: number[]) => "#" + c.map((v) => Math.round(v * 255).toString(16).padStart(2, "0")).join("");
  expect(hex(heat1[1].color)).toBe(red.toLowerCase());
  // Redder than before: more red, less of the neutral grey.
  expect(heat1[1].color[0] - heat1[1].color[2]).toBeGreaterThan(heat0[1].color[0] - heat0[1].color[2]);
  await expect(tid(page, "truss-member-1")).toHaveAttribute("aria-label", /compression/);
  await expect(tid(page, "truss-member-0")).toHaveAttribute("aria-label", /tension/);
});

// --------------------------------------------------------------------------

test("inverse solve asks which dimension gives way when several are free", async ({ page }) => {
  await open(page);
  await loadAtlas(page, "counting cubes", "volume-counting-cubes");
  await expect(tid(page, "var-0-V")).toHaveValue("60.00");
  await type(page, "var-0-V", "120");
  await expect(tid(page, "solve-for-w")).toBeVisible();
  await expect(tid(page, "solve-for-h")).toBeVisible();
  await tid(page, "solve-for-w").click();
  await settle(page);
  await expect(tid(page, "var-0-w")).toHaveValue("8.00");
  await expect(tid(page, "var-0-h")).toHaveValue("5.00");

  // Every dimension locked: nothing can change, and the app says so.
  for (const v of ["w", "d", "h"]) await tid(page, `lock-0-${v}`).click();
  await type(page, "var-0-V", "30");
  await expect(tid(page, "notice")).toContainText("locked");
  await expect(tid(page, "var-0-V")).toHaveValue("120.00");
});

test("skewing a right triangle explains why Pythagoras fails and offers the Law of Cosines", async ({ page }) => {
  await open(page);
  await loadAtlas(page, "pythagoras", "pythagorean-theorem");
  await expect(tid(page, "eq-src-0")).toHaveValue("a^2 + b^2 = c^2");
  await expect(tid(page, "var-0-c")).toHaveValue("5.00");
  await expect(tid(page, "assumption-callout")).toHaveCount(0);

  // Open the right angle to 70 degrees.
  const angle = tid(page, "dim-angleC").locator("input");
  await expect(angle).toHaveValue("90");
  await angle.fill("70");
  await angle.press("Enter");
  const callout = tid(page, "assumption-callout");
  await expect(callout).toContainText("70.0");
  await expect(callout).toContainText("no longer holds");
  await expect(callout).toContainText("Law of Cosines");

  await tid(page, "use-cosines").click();
  await expect(tid(page, "eq-src-0")).toHaveValue("c^2 = a^2 + b^2 - 2*a*b*cos(C)");
  await expect(tid(page, "assumption-callout")).toHaveCount(0);
  await expect(tid(page, "eq-0")).toContainText("The equation holds");
  // c from the law of cosines: sqrt(16 + 9 - 24 cos 70).
  await expect(tid(page, "var-0-c")).toHaveValue(Math.sqrt(25 - 24 * Math.cos((70 * Math.PI) / 180)).toFixed(2));
});

test("live parsing: errors with positions, unit mismatches, unbound variables and binding by click", async ({ page }) => {
  await open(page);
  await loadAtlas(page, "counting cubes", "volume-counting-cubes");

  // A broken equation is refused with the place it broke.
  await tid(page, "eq-new").fill("V = w * (d + ");
  await expect(page.getByText(/Character 13: expected a value/)).toBeVisible();
  await expect(tid(page, "eq-add")).toBeDisabled();

  // Adding a length to an area is caught by the unit checker.
  await tid(page, "eq-new").fill("V = w * d + h");
  await tid(page, "eq-add").click();
  await expect(tid(page, "eq-1")).toContainText("Units do not match");

  // An unknown name is shown as unbound, then bound by clicking an edge of the model.
  await tid(page, "eq-new").fill("k = 2 * q");
  await tid(page, "eq-add").click();
  await expect(tid(page, "chip-2-q")).toHaveAttribute("data-state", "unbound");
  await expect(tid(page, "var-2-k")).toHaveValue("2.00");
  await tid(page, "chip-2-q").click();
  await expect(tid(page, "chip-2-q")).toHaveAttribute("data-state", "armed");
  // The front vertical edge of the 4 x 3 x 5 box stands for its height.
  const edge = await project(page, 2, -1.5, 2.5);
  await page.mouse.click(edge.x, edge.y);
  await expect(tid(page, "chip-2-q")).toHaveAttribute("data-state", "bound");
  await expect(tid(page, "var-2-q")).toHaveValue("5.00");
  await expect(tid(page, "var-2-k")).toHaveValue("10.00");
  expect(await state(page, "s.scene.solid.equations[2].bind.q")).toBe("height");
});

test("studies: unit cubes, net and cross-section report exact measures", async ({ page }) => {
  await open(page);
  await loadAtlas(page, "counting cubes", "volume-counting-cubes");
  await expect(tid(page, "cube-count")).toContainText("5 layers");
  await expect(tid(page, "cube-count")).toContainText("12 cubes = 60 cubes");
  await tid(page, "peel").fill("2");
  await expect(tid(page, "cube-count")).toContainText("= 24 cubes");

  await tid(page, "study-unfold").click();
  await settle(page);
  await expect(tid(page, "net-area")).toHaveText("94.00");
  expect(await state<number>(page, "s.scene.solid.unfold")).toBe(1);

  await tid(page, "study-slice").click();
  await expect(tid(page, "slice-area")).toHaveText("12.00");
  await expect(tid(page, "slice-perimeter")).toHaveText("14.00");
  await tid(page, "slice-tilt").fill("45");
  // A 45 degree cut across the 4 cm width: 4 * sqrt(2) by 3.
  await expect(tid(page, "slice-area")).toHaveText((12 * Math.SQRT2).toFixed(2));
});

test("least surface area: the graph finds the cube and moves the model there", async ({ page }) => {
  await open(page);
  await loadAtlas(page, "least material", "least-material-box");
  const side = Math.cbrt(60);
  await expect(tid(page, "x-min")).toHaveText(side.toFixed(2));
  await expect(tid(page, "sa-min")).toHaveText((6 * side * side).toFixed(2));
  await expect(tid(page, "sa-now")).toHaveText("128.00");
  await tid(page, "go-min").click();
  await expect(tid(page, "sa-now")).toHaveText((6 * side * side).toFixed(2), { timeout: 8000 });
  await expect(tid(page, "m-volume")).toHaveText("60.00");
  expect(await state<number>(page, "s.scene.solid.height")).toBeCloseTo(side, 4);
});

test("a dimension can be driven by time", async ({ page }) => {
  await open(page);
  await loadAtlas(page, "counting cubes", "volume-counting-cubes");
  await expect(tid(page, "time")).toHaveCount(0);
  const h = tid(page, "dim-height").locator("input");
  await h.fill("4 + 2*sin(t)");
  await h.press("Enter");
  await expect(tid(page, "time")).toBeVisible();
  await tid(page, "time").fill("1.57");
  expect(await state<number>(page, "s.scene.solid.height")).toBeCloseTo(4 + 2 * Math.sin(1.57), 6);
  await expect(tid(page, "var-0-V")).toHaveValue((12 * (4 + 2 * Math.sin(1.57))).toFixed(2));
});

test("undo and redo walk the Rust command history", async ({ page }) => {
  await open(page);
  await loadAtlas(page, "counting cubes", "volume-counting-cubes");
  await type(page, "var-0-h", "7");
  await expect(tid(page, "var-0-V")).toHaveValue("84.00");
  await page.locator("body").press("Control+z");
  await expect(tid(page, "var-0-V")).toHaveValue("60.00");
  await tid(page, "redo").click();
  await expect(tid(page, "var-0-V")).toHaveValue("84.00");
  await tid(page, "undo").click();
  await tid(page, "undo").click();
  await expect(page.getByText("Draw a shape to begin")).toBeVisible();
});

test("the sketch rationalizer recognises a circle and a triangle", async ({ page }) => {
  await open(page);
  const circle: [number, number][] = [];
  for (let i = 0; i <= 40; i++) {
    const a = (i / 38) * 2 * Math.PI;
    circle.push([-4 + 2.95 * Math.cos(a) * (1 + 0.03 * Math.sin(5 * a)), 0.1 + 3.05 * Math.sin(a)]);
  }
  await stroke(page, circle, 2);
  expect(await state(page, "s.scene.solid.shape")).toEqual({ kind: "circle", cx: -4, cy: 0, r: 3 });
  await expect(tid(page, "eq-src-0")).toHaveValue("A = pi * r^2");

  await tid(page, "tool-sketch").click();
  await stroke(page, [
    [-6.05, -2.1],
    [-1.9, -1.95],
    [-6.1, 1.05],
    [-6.05, -2.1],
  ]);
  expect(await state(page, "s.scene.solid.shape.kind")).toBe("triangle");
  expect(await state(page, "s.scene.solid.shape.right_at")).toBe(0);
  await expect(tid(page, "var-0-c")).toHaveValue("5.00");
});

/** Press at one world point on the table and let go at another. */
async function drag(page: Page, from: [number, number], to: [number, number], key?: string) {
  const a = await project(page, from[0], from[1], 0);
  const b = await project(page, to[0], to[1], 0);
  await page.mouse.move(a.x, a.y);
  if (key) await page.keyboard.down(key);
  await page.mouse.down();
  await page.mouse.move(b.x, b.y, { steps: 6 });
  await page.mouse.up();
  if (key) await page.keyboard.up(key);
}

test("shape tools draw exact rectangles, squares, circles and polygons", async ({ page }) => {
  await open(page);
  await page.keyboard.press("r");
  await expect(tid(page, "tool-rect")).toHaveAttribute("aria-pressed", "true");
  await drag(page, [-6.1, -2.05], [-0.9, 0.95]);
  expect(await state(page, "s.scene.solid.shape")).toEqual({ kind: "rectangle", cx: -3.5, cy: -0.5, w: 5, d: 3, angle: 0 });
  await expect(tid(page, "m-base-area")).toHaveText("15.00");

  await page.keyboard.press("r");
  await drag(page, [-6, -2], [-2, 0], "Shift");
  expect(await state(page, "[s.scene.solid.shape.w, s.scene.solid.shape.d]")).toEqual([4, 4]);

  await page.keyboard.press("c");
  await drag(page, [-4, 0], [-1.4, 0]);
  expect(await state(page, "s.scene.solid.shape")).toEqual({ kind: "circle", cx: -4, cy: 0, r: 2.5 });

  await page.keyboard.press("g");
  await page.getByRole("button", { name: "More sides" }).click();
  await page.getByRole("button", { name: "More sides" }).click();
  await expect(tid(page, "sides")).toHaveText("8");
  await drag(page, [-4, 0], [-2, 0]);
  expect(await state(page, "[s.scene.solid.shape.kind, s.scene.solid.shape.sides, s.scene.solid.shape.r]")).toEqual(["regular", 8, 2]);
});

test("a cylinder is measured as a true circle, not as the polygon it is drawn with", async ({ page }) => {
  await open(page);
  await tid(page, "start-cylinder").click();
  await settle(page);
  const V = Math.PI * 4 * 5;
  await expect(tid(page, "m-volume")).toHaveText(V.toFixed(2));
  await expect(tid(page, "m-surface-area")).toHaveText((2 * Math.PI * 4 + 2 * Math.PI * 2 * 5).toFixed(2));
  await expect(tid(page, "eq-1")).not.toContainText("Check the formula");
  await tid(page, "study-slice").click();
  await expect(tid(page, "slice-area")).toHaveText((Math.PI * 4).toFixed(2));
});

test("the measuring tool takes corners and gives the space diagonal", async ({ page }) => {
  await open(page);
  await tid(page, "start-box").click();
  await settle(page);
  await page.keyboard.press("m");
  for (const p of [
    [-2, -1.5, 0],
    [2, 1.5, 5],
  ]) {
    // A few pixels off: the corner pulls the point in.
    const q = await project(page, p[0], p[1], p[2]);
    await page.mouse.move(q.x + 5, q.y - 4);
    await page.mouse.click(q.x + 5, q.y - 4);
  }
  await expect(tid(page, "rule")).toContainText(`${Math.hypot(4, 3, 5).toFixed(2)} cm`);
  await expect(tid(page, "rule")).toContainText("Δx 4  Δy 3  Δz 5");
  await page.keyboard.press("Escape");
  await expect(tid(page, "rule")).toHaveCount(0);
});

test("the command list runs tools, views and formulas from the keyboard", async ({ page }) => {
  await open(page);
  await page.keyboard.press("Control+k");
  await tid(page, "palette-input").fill("cylinder vol");
  await expect(tid(page, "cmd-atlas:cylinder-volume")).toBeVisible();
  await tid(page, "palette-input").fill("matrix");
  await expect(tid(page, "cmd-bench-matrix")).toHaveAttribute("aria-selected", "true");
  await page.keyboard.press("Enter");
  await expect(tid(page, "palette")).toHaveCount(0);
  expect(await state(page, "s.scene.mode")).toBe("matrix");
  await settle(page);

  await page.keyboard.press("Control+k");
  await tid(page, "palette-input").fill("top view");
  await page.keyboard.press("Enter");
  await settle(page);
  expect(await page.evaluate(() => window.__forma.pose().polar)).toBeLessThan(0.01);
  // Clicking a face of the view cube turns the camera too.
  await page.keyboard.press("0");
  await settle(page);
  await tid(page, "view-front").click();
  await settle(page);
  expect(await page.evaluate(() => window.__forma.pose().polar)).toBeGreaterThan(1.5);
});

test("exports: an STL in millimetres and a net at true size", async ({ page }) => {
  await open(page);
  await tid(page, "start-box").click();
  await settle(page);
  const grab = async (id: string) => {
    await tid(page, "export-open").click();
    const wait = page.waitForEvent("download");
    await tid(page, id).click();
    const file = await wait;
    const chunks: Buffer[] = [];
    for await (const c of await file.createReadStream()) chunks.push(c as Buffer);
    return { name: file.suggestedFilename(), body: Buffer.concat(chunks) };
  };

  const stl = await grab("export-stl");
  expect(stl.name).toMatch(/\.stl$/);
  const count = stl.body.readUInt32LE(80);
  expect(count).toBe(12);
  expect(stl.body.length).toBe(84 + 50 * count);
  // Signed volume of the closed mesh: 40 x 30 x 50 mm, with every face turned outward.
  let volume = 0;
  for (let t = 0; t < count; t++) {
    const v = Array.from({ length: 9 }, (_, i) => stl.body.readFloatLE(84 + t * 50 + 12 + i * 4));
    volume += (v[0] * (v[4] * v[8] - v[5] * v[7]) - v[1] * (v[3] * v[8] - v[5] * v[6]) + v[2] * (v[3] * v[7] - v[4] * v[6])) / 6;
  }
  expect(volume).toBeCloseTo(60_000, 0);

  const net = (await grab("export-net")).body.toString("utf8");
  const [, w, h] = /width="([\d.]+)mm" height="([\d.]+)mm"/.exec(net)!;
  // Four walls in a strip (2 x 40 + 2 x 30), a lid and a base beside one of them, and a 5 mm margin.
  expect([Number(w), Number(h)].sort((a, b) => a - b)).toEqual([expect.closeTo(120, 1), expect.closeTo(150, 1)]);

  const png = await grab("export-png");
  expect(png.body.subarray(1, 4).toString()).toBe("PNG");
  expect(png.body.readUInt32BE(16)).toBe(2880);
});

test("an equation can be graphed, with its exact derivative", async ({ page }) => {
  await open(page);
  await loadAtlas(page, "volume of a can", "cylinder-volume");
  await tid(page, "graph-0").click();
  await page.getByRole("button", { name: "r", exact: true }).click();
  // dV/dr = 2 pi r h at r = 2, h = 5.
  const card = tid(page, "eq-0");
  await expect(card).toContainText((2 * Math.PI * 2 * 5).toFixed(2));
  const box = (await tid(page, "eq-graph").boundingBox())!;
  await page.mouse.click(box.x + box.width * 0.8, box.y + box.height / 2);
  expect(await state<number>(page, "s.scene.solid.shape.r")).toBeGreaterThan(2.5);
});

test("Math Atlas: plain-language search, filters and loading a model", async ({ page }) => {
  await open(page);
  await tid(page, "atlas-open").click();
  const rows = tid(page, "atlas-results").locator("li[data-testid]");
  expect(await rows.count()).toBeGreaterThanOrEqual(35);
  await tid(page, "atlas-search").fill("how much wrapping paper for a box");
  await expect(rows.first()).toHaveAttribute("data-testid", "atlas-box-surface-area");
  await tid(page, "atlas-search").fill("");
  await tid(page, "atlas-subject").selectOption("linear algebra");
  await expect(rows).toHaveCount(6);
  await page.getByRole("radio", { name: "School" }).click();
  await expect(rows).toHaveCount(0);
  await page.getByRole("radio", { name: "All" }).click();
  await tid(page, "atlas-eigenvectors").locator("button").first().click();
  await expect(tid(page, "atlas-detail")).toContainText("Holds when");
  await tid(page, "atlas-load-eigenvectors").click();
  await settle(page);
  expect(await state(page, "s.scene.mode")).toBe("matrix");
  await expect(tid(page, "det")).toHaveText("3.000");
  await expect(tid(page, "eigen-list")).toContainText("3.000");
  await expect(tid(page, "eigen-list")).toContainText("along (0.71, 0.71, 0.00)");
});

test("surface, field and matrix benches compute what calculus says they should", async ({ page }) => {
  await open(page);

  // Gradient descent on a bowl ends at its lowest point.
  await page.getByRole("radio", { name: "Surface" }).click();
  await settle(page);
  await expect(tid(page, "surface-grad")).toHaveText("(-1.80, 3.00)");
  await tid(page, "surface-rate").fill("-0.5");
  await expect(tid(page, "surface-end")).toHaveText("(0, 0)");
  await tid(page, "descend").click();

  // A rotation has curl 2 and no flux; a source field obeys the divergence theorem.
  await page.getByRole("radio", { name: "Field" }).click();
  await settle(page);
  await expect(tid(page, "flux")).toHaveText("0.000");
  await expect(tid(page, "curl")).toHaveText("(0.00, 0.00, 2.00)");
  await type(page, "field-fx", "x");
  await type(page, "field-fy", "y");
  await type(page, "field-fz", "z");
  await expect(tid(page, "div")).toHaveText("3.000");
  const flux = Number(await tid(page, "flux").textContent());
  expect(Math.abs(flux - 4 * Math.PI * 1.5 ** 3)).toBeLessThan(0.05);
  await expect(tid(page, "flux-label")).toContainText("flux = 42.");

  // A shear keeps volume and has too few eigenvectors.
  await page.getByRole("radio", { name: "Matrix" }).click();
  await settle(page);
  for (const [i, v] of [1, 1, 0, 0, 1, 0, 0, 0, 1].entries()) await type(page, `m-${i}`, String(v));
  await expect(tid(page, "det")).toHaveText("1.000");
  await expect(tid(page, "eigen-list")).toContainText("the matrix shears");
});

test("workspaces persist in IndexedDB across a reload", async ({ page }) => {
  await open(page);
  await loadAtlas(page, "volume of a can", "cylinder-volume");
  await type(page, "title", "My can");
  await type(page, "var-0-h", "9");
  await page.waitForTimeout(900);
  await open(page);
  await expect(tid(page, "title")).toHaveValue("My can");
  await expect(tid(page, "var-0-h")).toHaveValue("9.00");
  expect(await state(page, "s.scene.solid.shape.kind")).toBe("circle");
});

test("classroom: freeze, fork from the link, submit back, compare, poll and reveal", async ({ context, page }) => {
  await open(page);
  await loadAtlas(page, "counting cubes", "volume-counting-cubes");
  await tid(page, "classroom-open").click();
  await tid(page, "freeze").click();
  const link = await tid(page, "room-link").inputValue();
  expect(link).toContain("#room=");

  // A student opens the link in another tab and gets an independent copy.
  const student = await context.newPage();
  await open(student, link);
  await expect(tid(student, "title")).toHaveValue("Volume by counting cubes (my copy)");
  expect(await state(student, "s.room.role")).toBe("student");
  await expect(tid(student, "classroom")).toContainText("which uses less material");
  await tid(student, "classroom").getByLabel("Close").click();

  // The student reshapes their copy to 5 x 4 x 3 (same volume, less material) and submits.
  await type(student, "var-0-w", "5");
  await type(student, "var-0-d", "4");
  await type(student, "var-0-h", "3");
  await expect(tid(student, "var-0-V")).toHaveValue("60.00");
  await tid(student, "classroom-open").click();
  await tid(student, "student-name").fill("Aiko");
  await tid(student, "submit").click();

  // The instructor's scene is untouched and the answer arrives.
  await expect(tid(page, "submissions")).toContainText("Aiko");
  await expect(tid(page, "submissions")).toContainText("94.00"); // 2(20 + 15 + 12)
  expect(await state(page, "s.scene.solid.shape.w")).toBe(4);
  await tid(page, "compare").click();
  await expect(page.locator('[data-overlay="solid:ghost:0"]')).toContainText("Aiko: SA 94");

  // Prediction poll: students vote blind, then the instructor reveals.
  await tid(page, "poll-start").click();
  await expect(tid(student, "poll")).toBeVisible();
  expect(await student.evaluate(() => document.documentElement.dataset.hideAnswers)).toBe("true");
  await tid(student, "poll-option-0").click();
  await expect(tid(page, "poll-option-0")).toContainText("1");
  await tid(page, "poll-reveal").click();
  await expect.poll(() => student.evaluate(() => document.documentElement.dataset.hideAnswers)).toBe("false");
});

test("presentation mode, dark canvas and reduced motion", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await open(page);
  await loadAtlas(page, "counting cubes", "volume-counting-cubes");
  // With reduced motion the solve lands at once instead of gliding.
  await tid(page, "lock-0-w").click();
  await tid(page, "lock-0-d").click();
  await type(page, "var-0-V", "96");
  await expect(tid(page, "var-0-h")).toHaveValue("8.00", { timeout: 1000 });

  await tid(page, "theme").click();
  expect(await page.evaluate(() => getComputedStyle(document.body).backgroundColor)).toBe("rgb(11, 15, 25)");
  await tid(page, "classroom-open").click();
  await tid(page, "present").click();
  expect(await page.evaluate(() => getComputedStyle(document.body).fontSize)).toBe("18px");
  await expect(tid(page, "tool-sketch")).toHaveCount(0);
  await tid(page, "hide-answers").click();
  expect(await page.evaluate(() => getComputedStyle(document.querySelector('[data-testid="var-0-V"]')!).filter)).toContain("blur");
});

// ----------------------------------------------------------------- security

test("a student's copy obeys only messages signed by the instructor", async ({ context, page }) => {
  await open(page);
  await loadAtlas(page, "counting cubes", "volume-counting-cubes");
  await tid(page, "classroom-open").click();
  await tid(page, "freeze").click();
  const link = await tid(page, "room-link").inputValue();
  const params = new URLSearchParams(link.split("#")[1]);
  const roomId = params.get("room")!;
  expect(params.get("hk")).toMatch(/^[A-Za-z0-9_-]{80,100}$/);
  expect(roomId.length).toBeGreaterThanOrEqual(32);

  const student = await context.newPage();
  await open(student, link);
  await tid(student, "classroom").getByLabel("Close").click();

  // A third tab sits on the same channel, records the traffic and forges messages.
  const mallory = await context.newPage();
  await mallory.goto("/");
  await mallory.evaluate((id) => {
    const w = window as unknown as { bc: BroadcastChannel; seen: Record<string, unknown>[] };
    w.bc = new BroadcastChannel(`forma-room-${id}`);
    w.seen = [];
    w.bc.onmessage = (e) => w.seen.push(e.data);
  }, roomId);

  // Real instructor updates reach the student.
  const refreeze = async (h: string) => {
    await tid(page, "classroom").getByLabel("Close").click();
    await type(page, "var-0-h", h);
    await tid(page, "classroom-open").click();
    await tid(page, "freeze").click();
    await expect.poll(() => state<number>(student, "s.scene.solid.height")).toBe(Number(h));
  };
  await refreeze("7");
  await refreeze("9");

  const hostile = { v: 1, id: "x", title: "pwned", mode: "solid", solid: { shape: { kind: "rectangle", cx: 0, cy: 0, w: 1, d: 1, angle: 0 }, height: 1 } };
  await mallory.evaluate((scene) => {
    const w = window as unknown as { bc: BroadcastChannel; seen: Record<string, unknown>[] };
    const frozen = w.seen.filter((m) => m.type === "freeze");
    const far = Date.now() + 1e9;
    w.bc.postMessage({ type: "freeze", from: "mallory", scene, prompt: "pwned" }); // unsigned
    w.bc.postMessage({ type: "freeze", from: "mallory", seq: far, sig: "AAAA", scene, prompt: "pwned" }); // bad signature
    w.bc.postMessage({ ...frozen[0], from: "mallory" }); // replay of the older, genuinely signed scene
    w.bc.postMessage({ ...frozen[frozen.length - 1], seq: far, scene }); // real signature on altered content
    w.bc.postMessage({ type: "poll", from: "mallory", seq: far + 1, sig: "AAAA", question: "pwned?", options: ["a", "b"] });
    w.bc.postMessage("not even an object");
    w.bc.postMessage({ type: "freeze" });
  }, hostile);
  await student.waitForTimeout(1500);
  expect(await state(student, "s.scene.solid.height")).toBe(9);
  expect(await state(student, "s.scene.title")).not.toContain("pwned");
  expect(await state(student, "s.room.prompt")).not.toContain("pwned");
  expect(await state(student, "s.room.poll")).toBeNull();

  // Poll: one vote per sender, and only the instructor can reveal.
  await tid(page, "poll-start").click();
  await expect(tid(student, "poll")).toBeVisible();
  await mallory.evaluate(() => {
    const w = window as unknown as { bc: BroadcastChannel };
    for (let i = 0; i < 25; i++) w.bc.postMessage({ type: "vote", from: "mallory", option: 1 });
    w.bc.postMessage({ type: "vote", from: "mallory", option: 99 });
    w.bc.postMessage({ type: "vote", from: "eve", option: "1" });
    w.bc.postMessage({ type: "reveal", from: "mallory", seq: Date.now() + 2e9, sig: "AAAA" });
  });
  await tid(student, "poll-option-0").click();
  await expect(tid(page, "poll-option-0")).toContainText("1");
  expect(await state(page, "s.room.poll.votes")).toEqual([1, 1, 0]);
  expect(await student.evaluate(() => document.documentElement.dataset.hideAnswers)).toBe("true");
  await tid(page, "poll-reveal").click();
  await expect.poll(() => student.evaluate(() => document.documentElement.dataset.hideAnswers)).toBe("false");
});

test("hostile links cannot stall the page or smuggle out-of-range values in", async ({ context, page }) => {
  // Eight page loads in one test. Each still has its own limit below.
  test.setTimeout(300_000);
  await open(page);
  const links = await page.evaluate(async () => {
    const b64 = (bytes: Uint8Array) => {
      let s = "";
      for (const b of bytes) s += String.fromCharCode(b);
      return btoa(s).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
    };
    const deflate = async (bytes: Uint8Array) => {
      const cs = new CompressionStream("deflate-raw");
      const w = cs.writable.getWriter();
      void w.write(bytes as BufferSource);
      void w.close();
      return new Uint8Array(await new Response(cs.readable).arrayBuffer());
    };
    // 32 MB of zeros squeezes into a few kilobytes.
    const bomb = "z" + b64(await deflate(new Uint8Array(32 * 1024 * 1024)));
    const scene = {
      v: 1,
      id: "<img src=x onerror=alert(1)>",
      title: "x".repeat(5000),
      mode: "warp-drive",
      t: 1e308,
      solid: {
        shape: { kind: "regular", cx: 0, cy: 0, r: 2, sides: 1e9, rotation: 0 },
        height: 1e300,
        unit: "parsecs",
        cubeUnit: 1e-12,
        view: "cubes",
        equations: Array.from({ length: 2000 }, () => ({ src: "V = B * h", bind: { V: "volume", B: "nonsense", "not a name": "height" } })),
        drivers: { height: "x".repeat(10000), bogus: "t" },
      },
      truss: { nodes: Array.from({ length: 20000 }, () => [0, 0, 0]) },
      matrix: { m: [1, "a"] },
      field: { fx: 42, half: -5 },
    };
    const evil = "z" + b64(await deflate(new TextEncoder().encode(JSON.stringify(scene))));
    // The same scene padded past the size limit must be refused outright.
    const fat = "z" + b64(await deflate(new TextEncoder().encode(JSON.stringify({ ...scene, pad: "y".repeat(600 * 1024) }))));
    return { bomb, bombSize: bomb.length, evil, fat };
  });
  expect(links.bombSize).toBeLessThan(100_000);

  // The bomb is refused before it can inflate; the app opens a blank workspace.
  for (const fork of [links.bomb, links.fat, "z!!!!", "zAAAA", "j" + "A".repeat(50), "q123"]) {
    const p = await context.newPage();
    const t0 = Date.now();
    await open(p, `/#fork=${fork}`);
    expect(await state(p, "s.scene.solid.shape")).toBeNull();
    expect(await state(p, "s.room.role")).toBeNull();
    expect(Date.now() - t0).toBeLessThan(60_000);
    await p.close();
  }

  // A scene full of absurd values is rebuilt within bounds.
  const p = await context.newPage();
  await open(p, `/#fork=${links.evil}`);
  expect(await state(p, "s.scene.mode")).toBe("solid");
  expect(await state(p, "s.scene.solid.shape.sides")).toBe(24);
  expect(await state(p, "s.scene.solid.height")).toBe(10000);
  expect(await state(p, "s.scene.solid.unit")).toBe("cm");
  expect(await state(p, "s.scene.solid.cubeUnit")).toBe(0.25);
  expect(await state(p, "s.scene.solid.equations.length")).toBe(24);
  expect(await state(p, "s.scene.solid.equations[0].bind")).toEqual({ V: "volume" });
  expect(await state(p, "s.scene.solid.drivers")).toEqual({});
  expect(await state(p, "s.scene.title")).toBe("Untitled sketch (my copy)");
  expect(await state<string>(p, "s.scene.id")).toMatch(/^[a-z0-9]{1,40}$/);
  expect(await state(p, "s.scene.truss.nodes.length")).toBe(3);
  expect(await state(p, "s.scene.matrix.m.length")).toBe(9);
  expect(await state(p, "s.scene.field.fx")).toBe("-y");
  expect(await state(p, "s.scene.field.half")).toBe(0.5);
  expect(await state(p, "s.scene.t")).toBe(1000000);
  // And the page is still alive and usable.
  await expect(tid(p, "m-volume")).toBeVisible();
});

// ------------------------------------------------------------------ shapes

const shapeId = (page: Page, name: string): Promise<string> => page.evaluate((n) => window.__forma.findShape(n), name);
const fact = (page: Page, label: string) => tid(page, "shape-facts").locator(`[data-fact="${label}"]`);

test("shape library: search by another name, open, and read exact measures", async ({ page }) => {
  await open(page);
  await page.keyboard.press("l");
  await expect(tid(page, "library")).toBeVisible();
  await tid(page, "library-search").fill("soccer ball");
  await tid(page, "library-search").press("Enter");
  await expect(tid(page, "library")).toHaveCount(0);
  await expect(tid(page, "shape-name")).toHaveText(/truncated icosahedron/i);
  expect(await state<string>(page, "s.scene.mode")).toBe("shapes");
  await expect(fact(page, "Vertices")).toContainText("60");
  await expect(fact(page, "Edges")).toContainText("90");
  await expect(fact(page, "Faces")).toContainText("32");
  // Next and previous walk the family without the library.
  await tid(page, "shape-next").click();
  await expect(tid(page, "shape-name")).not.toHaveText(/truncated icosahedron/i);
  await page.keyboard.press("Control+z");
  await expect(tid(page, "shape-name")).toHaveText(/truncated icosahedron/i);
});

test("every shape in the library builds in the browser", async ({ page }) => {
  test.setTimeout(600_000);
  await open(page);
  const ids: string[] = await page.evaluate(() => window.__forma.shapeIds());
  expect(ids.length).toBeGreaterThanOrEqual(363);
  const failed: string[] = [];
  const slow: string[] = [];
  for (let i = 0; i < ids.length; i += 25) {
    const batch = await page.evaluate((list: string[]) => list.map((id) => ({ id, ...window.__forma.buildShape(id) })), ids.slice(i, i + 25));
    for (const r of batch) {
      if (!r.ok || r.facts === 0) failed.push(`${r.id}: ${r.error ?? "no facts"}`);
      if (r.ms > 1500) slow.push(`${r.id} ${Math.round(r.ms)} ms`);
    }
  }
  expect(failed).toEqual([]);
  expect(slow).toEqual([]);
});

test("the user's hard cases are exact: megagon corner, apeirogon, gömböc, 4D and the Kepler–Poinsot volumes", async ({ page }) => {
  await open(page);
  // A megagon has a million straight sides: zoomed in, a corner is a corner.
  await page.evaluate((id) => window.__forma.shape(id), await shapeId(page, "megagon"));
  await settle(page);
  await expect(tid(page, "shape-facts")).toContainText("1,000,000");
  const zoom = tid(page, "param-zoom");
  await expect(zoom).toBeVisible();
  // React watches the value through the native setter, so set it the way a hand on the slider would.
  await zoom.evaluate((el: HTMLInputElement) => {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")!.set!.call(el, el.max);
    el.dispatchEvent(new Event("input", { bubbles: true }));
  });
  expect(await state<number>(page, "s.scene.shapes.params.zoom")).toBeGreaterThan(1e5);
  expect(await state<boolean>(page, "s.shape.ok")).toBe(true);
  expect(await state<number>(page, "s.shape.counts.segments")).toBeGreaterThan(0);

  // The apeirogon fits all of its vertices in a finite disk.
  await page.evaluate((id) => window.__forma.shape(id), await shapeId(page, "apeirogon"));
  await settle(page);
  expect(await state<boolean>(page, "s.shape.ok")).toBe(true);
  expect(await state<number>(page, "s.shape.counts.segments")).toBeGreaterThan(50);

  // The gömböc rights itself: it carries an animation.
  // It starts rolling at once, and 100,000 triangles of glass are slow in a software renderer: do not wait for the camera.
  await page.evaluate((id) => window.__forma.shape(id), await shapeId(page, "gömböc"));
  await expect.poll(() => state<string>(page, "s.scene.shapes.id")).toBe("gomboc");
  expect(await state<number>(page, "s.shape.frames.length")).toBeGreaterThan(10);
  expect(await state<string>(page, "s.shape.frames_mode")).toBe("body");
  await expect(tid(page, "shape-play")).toBeVisible();
  expect(await state<boolean>(page, "s.shape.solid")).toBe(true);

  // A tesseract turns in four dimensions.
  await page.evaluate((id) => window.__forma.shape(id), await shapeId(page, "tesseract"));
  await settle(page);
  expect(await state<number>(page, "s.shape.hyper.dim")).toBe(4);
  expect(await state<number>(page, "s.shape.hyper.verts")).toBe(16);
  await expect(tid(page, "hyper-spin")).toBeVisible();

  // Kepler–Poinsot solids are measured as the solid you see, and drawn as one.
  await page.evaluate((id) => window.__forma.shape(id), await shapeId(page, "small stellated dodecahedron"));
  await settle(page);
  expect(await state<boolean>(page, "s.shape.solid")).toBe(true);
  await expect(tid(page, "shape-facts")).toContainText(/volume/i);
});
