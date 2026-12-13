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
  await tid(page, "teach-open").click();
  await tid(page, "present").click();
  expect(await page.evaluate(() => getComputedStyle(document.body).fontSize)).toBe("18px");
  await expect(tid(page, "tool-sketch")).toHaveCount(0);
  await tid(page, "hide-answers").click();
  expect(await page.evaluate(() => getComputedStyle(document.querySelector('[data-testid="var-0-V"]')!).filter)).toContain("blur");
});

// ----------------------------------------------------------------- security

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
      lesson: { steps: Array.from({ length: 100 }, () => ({ prompt: "p".repeat(400), hide: "yes", scene: { mode: "warp-drive" } })), at: 1e9 },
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
    expect(await state(p, "s.ui.remote.status")).toBe("off");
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
  expect(await state(p, "s.scene.lesson.steps.length")).toBe(40);
  expect(await state(p, "s.scene.lesson.at")).toBe(39);
  expect(await state<string>(p, "s.scene.lesson.steps[0].prompt")).toHaveLength(0);
  expect(await state(p, "s.scene.lesson.steps[0].hide")).toBe(false);
  expect(await state(p, "s.scene.lesson.steps[0].scene.mode")).toBe("solid");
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

// ------------------------------------------------------------------- teach

test("the camera goes under the table to look at the bottom", async ({ page }) => {
  await open(page);
  await loadAtlas(page, "counting cubes", "volume-counting-cubes");
  await page.keyboard.press("4");
  await expect.poll(() => page.evaluate(() => window.__forma.pose().polar)).toBeGreaterThan(Math.PI - 0.01);
  // From below, the cube shows its bottom face; the key takes you back to the top.
  await page.keyboard.press("1");
  await expect.poll(() => page.evaluate(() => window.__forma.pose().polar)).toBeLessThan(0.01);
});

test("a lesson glides from step to step, and a clean stage runs it from the keys", async ({ page }) => {
  await open(page);
  await loadAtlas(page, "counting cubes", "volume-counting-cubes");
  await page.keyboard.press("t");
  await tid(page, "step-add").click();
  await page.evaluate(() => window.__forma.actions.setMeasure("height", 9, { label: "Set height" }));
  await tid(page, "step-add").click();
  await tid(page, "step-prompt-1").fill("What happens to the volume?");
  await tid(page, "step-prompt-1").press("Enter");
  await page.locator('[data-testid="step-1"]').getByLabel("Values shown at this step").click();
  expect(await state(page, "s.scene.lesson.steps.length")).toBe(2);
  // Back to the first step: the same box, so the height glides back.
  await tid(page, "step-go-0").click();
  await expect.poll(() => state<number>(page, "s.scene.solid.height")).toBeLessThan(9);
  const first = await state<number>(page, "s.scene.lesson.steps[0].scene.solid.height");
  await expect.poll(() => state<number>(page, "s.scene.solid.height")).toBe(first);
  // On the stage the chrome goes; the arrow key moves on and hides the values, as step 2 asks.
  await tid(page, "stage-open").click();
  await expect(tid(page, "stage-caption")).toBeVisible();
  await expect(tid(page, "tool-sketch")).toHaveCount(0);
  await page.keyboard.press("ArrowRight");
  await expect.poll(() => state<number>(page, "s.scene.lesson.at")).toBe(1);
  await expect(tid(page, "stage-caption")).toContainText("What happens to the volume?");
  expect(await state(page, "s.ui.hideAnswers")).toBe(true);
  await expect.poll(() => state<number>(page, "s.scene.solid.height")).toBe(9);
  await page.keyboard.press("Escape");
  expect(await state(page, "s.ui.stage")).toBe(false);
});

test("a phone presents its workspace and the big screen follows", async ({ context, page }) => {
  // Three workspaces load in this one: the big screen and two phones.
  test.setTimeout(300_000);
  await open(page);
  await loadAtlas(page, "counting cubes", "volume-counting-cubes");
  await page.evaluate(() => window.__forma.screen.start("tab"));
  await expect.poll(() => state<string>(page, "s.ui.remote.status")).toBe("waiting");
  const link = await state<string>(page, "s.ui.remote.link");

  // The phone: a workspace of its own, a box 4 by 3 by 5. Its animations land at once, since
  // only the page in front (the big screen, as in class) gets animation frames.
  const phone = await context.newPage();
  await phone.emulateMedia({ reducedMotion: "reduce" });
  await open(phone);
  await phone.evaluate(() => window.__forma.actions.newWorkspace());
  await tid(phone, "start-box").click();
  await expect.poll(() => state<number>(phone, "s.scene.solid.height")).toBe(5);
  await page.bringToFront();

  // Scanning the code is not enough: the big screen asks before it shows anything from the phone.
  await phone.evaluate((l) => window.__forma.presentTo(l), link);
  await expect.poll(() => state<string>(phone, "s.ui.presenting.status")).toBe("waiting");
  await expect(tid(page, "allow-name")).toHaveText("Another computer");
  expect(await state<number>(page, "s.ui.remote.devices")).toBe(0);
  await tid(page, "allow-yes").click();
  // Both hold a workspace, so the phone is asked which one to show.
  await expect.poll(() => state<string>(phone, "s.ui.presenting.status")).toBe("choose");
  expect(await state<string>(phone, "s.ui.presenting.offer.bench")).toBe("Solid");
  await expect(tid(phone, "present-choice")).toContainText("Solid bench");
  await tid(phone, "present-mine").click();
  await expect.poll(() => state<string>(phone, "s.ui.presenting.status")).toBe("live");
  await expect(tid(phone, "presenting-chip")).toHaveText("Live");
  const id = await state<string>(phone, "s.scene.id");
  await expect.poll(() => state<string>(page, "s.scene.id")).toBe(id);
  await expect.poll(() => state<number>(page, "s.scene.solid.height")).toBe(5);
  expect(await state<boolean>(page, "s.ui.stage")).toBe(true);
  expect(await state<string>(page, "s.ui.remote.status")).toBe("connected");

  // A change of size, the picture settings and the camera all follow.
  await phone.evaluate(() => window.__forma.actions.setMeasure("height", 7, { label: "Set height" }));
  await expect.poll(() => state<number>(page, "s.scene.solid.height")).toBe(7);
  await phone.evaluate(() => window.__forma.actions.setUI({ style: "clay", parallel: true }));
  await expect.poll(() => state<string>(page, "s.ui.style")).toBe("clay");
  expect(await state<boolean>(page, "s.ui.parallel")).toBe(true);
  const before = await page.evaluate(() => window.__forma.pose().az);
  await phone.evaluate(() => window.__forma.orbit(120, 0));
  const turned = await phone.evaluate(() => window.__forma.pose().az);
  await expect.poll(() => page.evaluate(() => window.__forma.pose().az)).toBeCloseTo(turned, 2);
  expect(Math.abs(turned - before)).toBeGreaterThan(0.3);

  // What the phone asks of the big screen itself. A hold: the screen keeps what it has, then catches up in one step.
  const ask = (set: object) => phone.evaluate((x) => window.__forma.actions.setUI({ screenSet: { ...window.__forma.store.getState().ui.screenSet, ...x } }), set);
  await phone.evaluate(() => window.__forma.actions.setUI({ hold: true }));
  await phone.evaluate(() => window.__forma.actions.setMeasure("height", 8, { label: "Set height" }));
  await page.waitForTimeout(1500);
  expect(await state<number>(page, "s.scene.solid.height")).toBe(7);
  await phone.evaluate(() => window.__forma.actions.setUI({ hold: false }));
  await expect.poll(() => state<number>(page, "s.scene.solid.height")).toBe(8);
  // Its camera can stay put while the phone looks elsewhere, and takes up the phone's view when asked to follow again.
  await ask({ camera: "free" });
  await phone.evaluate(() => window.__forma.orbit(150, 0));
  await page.waitForTimeout(1500);
  expect(await page.evaluate(() => window.__forma.pose().az)).toBeCloseTo(turned, 2);
  await ask({ camera: "follow" });
  const round = await phone.evaluate(() => window.__forma.pose().az);
  await expect.poll(() => page.evaluate(() => window.__forma.pose().az)).toBeCloseTo(round, 2);
  // Its look: a style and canvas of its own, a blank.
  await ask({ style: "xray", theme: "dark", large: true });
  await expect.poll(() => state<string>(page, "s.ui.style")).toBe("xray");
  expect(await state<string>(phone, "s.ui.style")).toBe("clay");
  expect(await state<string>(page, "s.ui.theme")).toBe("dark");
  expect(await state<boolean>(page, "s.ui.present")).toBe(true);
  await ask({ blank: true });
  await expect(tid(page, "blank")).toBeVisible();
  await ask({ blank: false, style: "same" });
  await expect(tid(page, "blank")).toHaveCount(0);
  await expect.poll(() => state<string>(page, "s.ui.style")).toBe("clay");
  // The pointer: a finger on the phone's model puts a dot on that spot of the model on the big screen.
  await phone.evaluate(() => window.__forma.actions.setUI({ pointing: true }));
  // A spot on the top face, clear of the handle at its centre.
  const top = await project(phone, 1, 0.6, 8);
  await phone.mouse.move(top.x, top.y);
  await phone.mouse.down();
  await expect.poll(() => state<number[] | null>(page, "s.ui.point")).not.toBeNull();
  const at = (await state<number[]>(page, "s.ui.point"))!;
  expect(at[2]).toBeCloseTo(8, 1);
  expect(Math.hypot(at[0] - 1, at[1] - 0.6)).toBeLessThan(0.3);
  await expect(tid(page, "pointer-dot")).toBeAttached();
  await phone.mouse.up();
  await expect.poll(() => state<number[] | null>(page, "s.ui.point")).toBeNull();
  await phone.evaluate(() => window.__forma.actions.setUI({ pointing: false }));

  // Another bench, and a lesson built on the phone.
  await phone.evaluate(() => window.__forma.shape(window.__forma.findShape("Klein bottle")));
  await expect.poll(() => state<string>(page, "s.scene.mode")).toBe("shapes");
  expect(await state<string>(page, "s.scene.shapes.id")).toBe(await state<string>(phone, "s.scene.shapes.id"));
  await phone.evaluate(() => {
    window.__forma.lesson.add();
    window.__forma.shape(window.__forma.findShape("Torus"));
    window.__forma.lesson.add();
    window.__forma.lesson.go(0);
  });
  await expect.poll(() => state<number>(page, "s.scene.lesson.steps.length")).toBe(2);
  await expect.poll(() => state<number>(page, "s.scene.lesson.at")).toBe(0);
  // A clicker on the big screen's own keyboard: the phone does the stepping, and the screen follows.
  await page.keyboard.press("ArrowRight");
  await expect.poll(() => state<number>(phone, "s.scene.lesson.at")).toBe(1);
  await expect.poll(() => state<number>(page, "s.scene.lesson.at")).toBe(1);
  expect(await state<string>(page, "s.scene.shapes.id")).toBe(await state<string>(phone, "s.scene.shapes.id"));

  // The big screen takes control back: the phone is told, and the screen keeps what was on show.
  await page.keyboard.press("Escape");
  expect(await state<boolean>(page, "s.ui.stage")).toBe(true);
  await tid(page, "take-back").click();
  await expect.poll(() => state<string>(phone, "s.ui.presenting.status")).toBe("closed");
  expect(await state<boolean>(page, "s.ui.stage")).toBe(false);
  expect(await state<string>(page, "s.scene.id")).toBe(id);
  expect(await state<string>(page, "s.ui.remote.status")).toBe("waiting");
  // The screen's own look comes back.
  expect(await state<string>(page, "s.ui.theme")).toBe("light");
  expect(await state<boolean>(page, "s.ui.present")).toBe(false);

  // A phone with nothing of its own takes the big screen's workspace without being asked which.
  // It was taken off the list, so the big screen asks about it again.
  await phone.evaluate(() => window.__forma.actions.newWorkspace());
  await phone.evaluate((l) => window.__forma.presentTo(l), link);
  await tid(page, "allow-yes").click();
  await expect.poll(() => state<string>(phone, "s.ui.presenting.status")).toBe("live");
  expect(await state<string>(phone, "s.scene.id")).toBe(id);
  expect(await state<number>(phone, "s.scene.lesson.steps.length")).toBe(2);

  // Scanning the code is all a phone does: its link opens the workspace, asking to present.
  const second = await context.newPage();
  await second.emulateMedia({ reducedMotion: "reduce" });
  await open(second, link);
  await page.bringToFront();
  // Refused: the phone presenting carries on.
  await expect(tid(page, "allow")).toContainText("takes over");
  await tid(page, "allow-no").click();
  await expect(tid(second, "presenting-chip")).toHaveText("Ended");
  expect(await state<string>(phone, "s.ui.presenting.status")).toBe("live");
  // Asked again and allowed: the newest phone takes over.
  await second.reload();
  await second.waitForSelector('[data-testid="workspace"][data-ready="true"]', { timeout: 90_000 });
  await second.waitForFunction(() => !!window.__forma);
  await page.bringToFront();
  await tid(page, "allow-yes").click();
  await expect.poll(() => state<string>(second, "s.ui.presenting.status")).toMatch(/choose|live/);
  if (await tid(second, "present-choice").count()) await tid(second, "present-mine").click();
  await expect.poll(() => state<string>(second, "s.ui.presenting.status")).toBe("live");
  await expect.poll(() => state<string>(phone, "s.ui.presenting.status")).toBe("closed");
  await expect.poll(async () => state<string>(page, "s.scene.id")).toBe(await state<string>(second, "s.scene.id"));
  // Stopping on the phone gives the big screen back, and takes the pairing out of the phone's address.
  await tid(second, "presenting-chip").click();
  await tid(second, "presenting-stop").click();
  await expect.poll(() => state<string>(second, "s.ui.presenting.status")).toBe("off");
  expect(await second.evaluate(() => location.hash)).toBe("");
  await expect.poll(() => state<string>(page, "s.ui.remote.status")).toBe("waiting");
  expect(await state<boolean>(page, "s.ui.stage")).toBe(false);
});

test("on a phone, a bar under the thumb reaches the model, the library, the lesson and the big screen", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await open(page);
  await tid(page, "start-box").click();
  await expect(tid(page, "m-volume")).toHaveText("60.00");
  // The view controls a wide screen keeps by the cube ride on the model's sheet.
  await tid(page, "phone-view-bottom").click();
  await expect.poll(() => page.evaluate(() => window.__forma.pose().polar)).toBeGreaterThan(Math.PI / 2);
  // Pressing the section on show folds its sheet away, and the model takes the room.
  await tid(page, "tab-model").click();
  await expect(tid(page, "m-volume")).toBeHidden();
  await tid(page, "tab-lesson").click();
  await tid(page, "step-add").click();
  expect(await state<number>(page, "s.scene.lesson.steps.length")).toBe(1);
  await tid(page, "tab-screen").click();
  await expect(tid(page, "screen-sheet")).toContainText("Scan the code");
  // The library stops above the bar, so the bar stays in reach.
  await tid(page, "tab-library").click();
  await expect(tid(page, "library")).toBeVisible();
  const lib = (await tid(page, "library").boundingBox())!;
  const bar = (await tid(page, "tab-model").boundingBox())!;
  expect(lib.y + lib.height).toBeLessThanOrEqual(bar.y);
  await tid(page, "tab-model").click();
  await expect(tid(page, "library")).toHaveCount(0);
  await expect(tid(page, "m-volume")).toBeVisible();
});

// ------------------------------------------------------------ engineer's tools

test("units and precision: notation, places and angles reach the readouts, and persist", async ({ page }) => {
  await open(page);
  await tid(page, "start-box").click();
  await settle(page);
  await expect(tid(page, "m-volume")).toHaveText("60.00");
  await tid(page, "numbers-open").click();
  const menu = tid(page, "numbers-menu");
  await menu.getByRole("radio", { name: "Radians" }).click();
  await expect(tid(page, "numbers-sample")).toContainText("0.524 rad");
  await menu.getByRole("radio", { name: "Scientific" }).click();
  await expect(tid(page, "m-volume")).toHaveText("6.00 × 10¹");
  await menu.getByRole("radio", { name: "4", exact: true }).click();
  await expect(tid(page, "m-volume")).toHaveText("6.0000 × 10¹");
  await menu.getByRole("radio", { name: "Engineering" }).click();
  await expect(tid(page, "m-surface-area")).toHaveText("94.0000");
  await menu.getByRole("radio", { name: "Significant figures" }).click();
  await menu.getByRole("radio", { name: "3", exact: true }).click();
  await expect(tid(page, "m-volume")).toHaveText("60.0");
  // Engineering notation keeps powers of ten in steps of three.
  await expect(tid(page, "numbers-sample")).toContainText("524 × 10⁻³ rad");
  await page.keyboard.press("Escape");
  await expect(menu).toHaveCount(0);

  // Kept in this browser.
  await page.waitForTimeout(800);
  await page.reload();
  await page.waitForSelector('[data-testid="workspace"][data-ready="true"]', { timeout: 90_000 });
  await expect(tid(page, "m-volume")).toHaveText("60.0");
  expect(await state(page, "s.ui.prefs.numbers")).toEqual({ places: 3, count: "sf", notation: "eng", angle: "rad" });
  await tid(page, "numbers-open").click();
  await tid(page, "numbers-reset").click();
  await expect(tid(page, "m-volume")).toHaveText("60.00");
});

test("mass properties: a steel box to the formula, then water, then a library cube and sphere", async ({ page }) => {
  await open(page);
  await tid(page, "start-box").click();
  await settle(page);
  // 4 × 3 × 5 cm of steel: 7850 kg/m³ × 60 cm³.
  const m = 7850 * 60e-6;
  await expect(tid(page, "mp-mass")).toHaveText(m.toFixed(2));
  await expect(tid(page, "mp-c-z")).toHaveText("2.50");
  await expect(tid(page, "mp-i-xx")).toHaveText(((m * (9 + 25)) / 12).toFixed(2));
  await expect(tid(page, "mp-i-zz")).toHaveText(((m * (16 + 9)) / 12).toFixed(2));
  await expect(tid(page, "mp-i-xy")).toHaveText("0.00");
  // Smallest principal moment is about z, the long side.
  await expect(tid(page, "mp-i1")).toHaveText(((m * 25) / 12).toFixed(2));
  await expect(tid(page, "mp-k1")).toHaveText(Math.sqrt(25 / 12).toFixed(2));
  await expect(tid(page, "mp-note")).toContainText("Exact");
  await tid(page, "mp-material").selectOption("water");
  await expect(tid(page, "mp-mass")).toHaveText("0.06");
  await tid(page, "mp-material").selectOption("custom");
  await type(page, "mp-density", "2000");
  await expect(tid(page, "mp-mass")).toHaveText("0.12");

  await page.evaluate(() => window.__forma.shape(window.__forma.findShape("cube")));
  await settle(page);
  const cube = await page.evaluate(() => window.__forma.store.getState().shape.facts.find((f: { label: string }) => f.label === "Volume").value);
  await expect(tid(page, "mp-volume")).toHaveText(cube.toFixed(2));
  await expect(tid(page, "mp-note")).toContainText("every face is flat");

  await page.evaluate(() => window.__forma.shape(window.__forma.findShape("sphere")));
  await settle(page);
  await expect(tid(page, "mp-note")).toContainText("drawn mesh");
  const [exact, mesh] = await page.evaluate(() => {
    const s = window.__forma.store.getState();
    const v = s.shape.facts.find((f: { label: string }) => f.label === "Volume").value;
    return [v, Number(document.querySelector('[data-testid="mp-volume"]')!.textContent)];
  });
  expect(Math.abs(mesh - exact) / exact).toBeLessThan(0.01);
});

test("section through a closed shape: an annulus with its hole, a handle that moves it, and the layers", async ({ page }) => {
  await open(page);
  await page.evaluate(() => window.__forma.shape(window.__forma.findShape("torus")));
  await settle(page);
  await page.keyboard.press("x");
  await expect(tid(page, "layer-section")).toHaveAttribute("aria-pressed", "true");
  await expect(tid(page, "cut-summary")).toContainText("one hole");
  // A level cut through the middle of a torus is an annulus: 4πRr.
  const area = await state<number>(page, "s.ui.cutInfo.area");
  expect(Math.abs(area - 4 * Math.PI * 1.2 * 0.45) / area).toBeLessThan(2e-3);
  await expect(tid(page, "cut-area")).toHaveText(area.toFixed(2));
  // Up the handle: higher on the tube the ring is narrower, 4πR√(r² − h²).
  // The overlay places the handle on the next frame.
  await expect.poll(async () => (await tid(page, "handle-cut").boundingBox())?.x ?? 0).toBeGreaterThan(40);
  await pull(page, "handle-cut", 0.3);
  await expect.poll(() => state<number>(page, "s.ui.cut.z")).toBeGreaterThan(0.75);
  const z = (await state<number>(page, "s.ui.cut.z")) * 0.9 - 0.45;
  await expect.poll(() => state<number>(page, "s.ui.cutInfo.area")).toBeLessThan(area * 0.9);
  const ring = await state<number>(page, "s.ui.cutInfo.area");
  expect(Math.abs(ring - 4 * Math.PI * 1.2 * Math.sqrt(0.45 ** 2 - z * z)) / ring).toBeLessThan(5e-3);
  await tid(page, "handle-cut").focus();
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("ArrowDown");
  await expect.poll(() => state<number>(page, "s.ui.cut.z")).toBeCloseTo(z / 0.9 + 0.5 - 0.1, 6);
  // Tilted on edge through the axis: two discs, the tube's own circles.
  await page.evaluate(() => window.__forma.actions.setUI({ cut: { z: 0.5, tilt: 90, yaw: 0 } }));
  await expect(tid(page, "cut-summary")).toContainText("2 pieces");
  expect(Math.abs((await state<number>(page, "s.ui.cutInfo.area")) - 2 * Math.PI * 0.45 ** 2)).toBeLessThan(0.02);

  // Bounding box with its sizes, the axes, and corners only where faces are flat.
  await page.keyboard.press("b");
  await expect(tid(page, "box-x")).toContainText(`${(2 * (1.2 + 0.45)).toFixed(2)}`);
  await expect(tid(page, "box-z")).toContainText("0.90");
  await tid(page, "layer-axes").click();
  await expect(tid(page, "axis-z")).toBeVisible();
  await expect(tid(page, "layer-corners")).toBeDisabled();
  await page.evaluate(() => window.__forma.shape(window.__forma.findShape("cube")));
  await settle(page);
  await tid(page, "layer-corners").click();
  expect(await state(page, "s.shape.corners")).toBe(8);
  await expect(tid(page, "layer-corners")).toHaveAttribute("aria-pressed", "true");
  // An open surface has no inside to cut.
  await page.evaluate(() => window.__forma.shape(window.__forma.findShape("mobius-strip") ?? "mobius-strip"));
  await settle(page);
  await expect(tid(page, "layer-section")).toBeDisabled();
  await expect(tid(page, "cut-area")).toHaveCount(0);
});

test("the angle tool reads the angle at a corner; dimensions and axes can be hidden and shown", async ({ page }) => {
  await open(page);
  await tid(page, "start-box").click();
  await settle(page);
  await page.keyboard.press("n");
  await expect(tid(page, "tool-angle")).toHaveAttribute("aria-pressed", "true");
  // The diagonal of the base against its long side: atan(3/4).
  for (const p of [
    [2, 1.5, 0],
    [-2, -1.5, 0],
    [2, -1.5, 0],
  ]) {
    const q = await project(page, p[0], p[1], p[2]);
    await page.mouse.move(q.x + 4, q.y - 3);
    await page.mouse.click(q.x + 4, q.y - 3);
  }
  await expect(tid(page, "protractor")).toContainText(`${((Math.atan(3 / 4) * 180) / Math.PI).toFixed(1)}°`);
  await expect(tid(page, "protractor")).toContainText("arms 5.00 and 4.00 cm");
  await page.evaluate(() => window.__forma.actions.setPrefs({ numbers: { places: null, count: "dp", notation: "fixed", angle: "rad" } }));
  await expect(tid(page, "protractor")).toContainText(`${Math.atan(3 / 4).toFixed(3)} rad`);
  await page.keyboard.press("Escape");
  await expect(tid(page, "protractor")).toHaveCount(0);
  expect(await state(page, "s.ui.tool")).toBe("select");

  await expect(tid(page, "dim-width")).toBeVisible();
  await page.keyboard.press("d");
  await expect(tid(page, "dim-width")).toHaveCount(0);
  await page.keyboard.press("d");
  await expect(tid(page, "dim-width")).toBeVisible();
  await tid(page, "layer-axes").click();
  await expect(tid(page, "axis-x")).toBeVisible();
});

test("grid and snap: a finer step and a coarser angle step change what drawing lands on", async ({ page }) => {
  await open(page);
  await tid(page, "grid-open").click();
  const menu = tid(page, "grid-menu");
  await menu.getByRole("radio", { name: "0.5", exact: true }).click();
  await menu.getByRole("radio", { name: "45°" }).click();
  await page.keyboard.press("Escape");
  await expect(menu).toHaveCount(0);
  await page.keyboard.press("r");
  await drag(page, [0.1, -0.1], [2.3, 1.2]);
  expect(await state(page, "[s.scene.solid.shape.w, s.scene.solid.shape.d]")).toEqual([2.5, 1]);
  await page.keyboard.press("g");
  await drag(page, [-4, 0], [-2.6, 0.9]);
  // The corner points 33° round: in steps of 45° it lands on 45°.
  expect(await state<number>(page, "s.scene.solid.shape.rotation")).toBeCloseTo(Math.PI / 4, 9);
  expect(await state(page, "[s.ui.prefs.grid, s.ui.prefs.angleSnap]")).toEqual([0.5, 45]);
});
