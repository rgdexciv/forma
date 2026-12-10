// Dev helper: tour the app in headless Edge and save screenshots for review.
//   node tests/look.mjs <outDir> [width] [height] [light|dark] [only,these,shots]
import { chromium } from "@playwright/test";
const out = process.argv[2];
const width = Number(process.argv[3] ?? 1440);
const height = Number(process.argv[4] ?? 900);
const theme = process.argv[5] ?? "light";
const only = process.argv[6]?.split(",");
const browser = await chromium.launch({ channel: "msedge", args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader", "--ignore-gpu-blocklist"] });
const page = await browser.newPage({ viewport: { width, height }, deviceScaleFactor: 1, colorScheme: theme });
const logs = [];
page.on("console", (m) => (m.type() === "error" || m.type() === "warning") && logs.push(`[${m.type()}] ${m.text().slice(0, 600)}`));
page.on("pageerror", (e) => logs.push(`[pageerror] ${e.message}`));
await page.goto("http://localhost:5180/", { waitUntil: "domcontentloaded", timeout: 120000 });
await page.waitForSelector('[data-testid="workspace"][data-ready="true"]', { timeout: 90000 });
const tid = (id) => page.locator(`[data-testid="${id}"]`);
const settle = async (ms = 350) => {
  await page.waitForFunction(() => window.__forma?.settled(), null, { timeout: 10000 }).catch(() => {});
  await page.waitForTimeout(ms);
};
const want = (name) => !only || only.includes(name);
const shot = (name) => page.screenshot({ path: `${out}/${name}-${theme}-${width}.png` });
const at = (x, y, z) => page.evaluate(([a, b, c]) => window.__forma.project(a, b, c), [x, y, z]);
const ui = (patch) => page.evaluate((p) => window.__forma.actions.setUI(p), patch);
const load = async (id) => {
  await page.evaluate((i) => window.__forma.atlas(i), id);
  await settle(1500);
};
const bench = async (name) => {
  await page.evaluate((m) => window.__forma.actions.setMode(m), name);
  await settle(1300);
};

const tour = {
  async empty() {
    await page.waitForTimeout(2600);
  },
  async rect() {
    await tid("tool-rect").click();
    const a = await at(-3, -2, 0);
    const b = await at(2, 1, 0);
    await page.mouse.move(a.x, a.y);
    await page.mouse.down();
    await page.mouse.move(b.x, b.y, { steps: 6 });
    await page.waitForTimeout(200);
  },
  async flat() {
    await page.mouse.up();
    await tid("tool-select").click();
    await settle();
  },
  async solid() {
    await load("volume-counting-cubes");
    await tid("study-cubes").click();
    await page.mouse.move(width / 2 - 100, height - 30);
    await settle();
  },
  async tether() {
    await page.locator('[data-testid="chip-0-h"]').hover();
    await settle();
  },
  async graph() {
    await tid("graph-0").click();
    await tid("steps-0").click();
    await tid("steps-0").click();
    await settle();
  },
  async measure() {
    await tid("tool-measure").click();
    for (const p of [
      [-2, -1.5, 0],
      [2, 1.5, 5],
    ]) {
      const q = await at(...p);
      await page.mouse.move(q.x, q.y);
      await page.mouse.click(q.x, q.y);
    }
    await settle();
  },
  async clay() {
    await tid("tool-select").click();
    await ui({ style: "clay" });
    await settle(600);
  },
  async xray() {
    await ui({ style: "xray", parallel: true });
    await settle(1100);
  },
  async cubes() {
    await ui({ style: "glass", parallel: false });
    await tid("study-cubes").click();
    await settle(900);
  },
  async unfold() {
    await tid("study-unfold").click();
    await settle(1800);
  },
  async slice() {
    await tid("study-slice").click();
    await tid("slice-tilt").fill("35");
    await settle();
  },
  async cylinder() {
    await load("cylinder-volume");
  },
  async optimize() {
    await load("least-material-box");
  },
  async pythagoras() {
    await load("pythagorean-theorem");
    const c = tid("dim-angleC").locator("input");
    await c.fill("70");
    await c.press("Enter");
    await settle();
  },
  async surface() {
    await bench("surface");
    await tid("descend").click();
    await page.waitForTimeout(2600);
  },
  async tangent() {
    await tid("layer-tangent").click();
    await settle();
  },
  async field() {
    await bench("field");
    await page.waitForTimeout(1500);
  },
  async matrix() {
    await bench("matrix");
  },
  async sphere() {
    await tid("layer-sphere").click();
    await settle();
  },
  async truss() {
    await bench("truss");
  },
  async bridge() {
    await load("warren-bridge");
    await tid("layer-deflection").click();
    await settle();
  },
  async palette() {
    await page.keyboard.press("Control+k");
    await page.keyboard.type("vol");
    await page.waitForTimeout(300);
  },
  async atlas() {
    await page.keyboard.press("Escape");
    await tid("atlas-open").click();
    await tid("atlas-search").fill("volume");
    await tid("atlas-cylinder-volume").locator("button").first().click();
    await settle();
  },
  async classroom() {
    await tid("classroom-open").click();
    await tid("freeze").click();
    await settle();
  },
  async export() {
    await tid("classroom-open").click();
    await tid("export-open").click();
    await settle();
  },
};
for (const [name, step] of Object.entries(tour)) {
  try {
    await step();
    if (want(name)) await shot(name);
  } catch (e) {
    logs.push(`[${name}] ${String(e.message).split("\n")[0]}`);
  }
  if (only && only.every((n) => Object.keys(tour).indexOf(n) <= Object.keys(tour).indexOf(name))) break;
}
console.log([...new Set(logs)].slice(0, 20).join("\n") || "no console errors");
await browser.close();
