// Presenting from a phone, over the real network: a big screen and a phone in two
// separate browsers that share nothing, talking through the public relays.
//
//   npm run test:net                      against the dev server on localhost:5180
//   npm run test:net -- https://...       against a deployed site
//
// The browser tests (forma.spec.ts) carry the same messages between two tabs and need
// no network. These need the internet and the relays, so they are run by hand.
//
// Each scenario opens a phone of its own against the same big screen:
//   direct     nothing in the way: the link may move to a direct channel
//   relay      no WebRTC on the phone, as on mobile data: everything through the relays
//   port 443   the relays on other ports cut off, as on a strict school network
//   reload     the phone reloads mid-lesson and carries on without being asked about again
//   sleep      the phone goes silent for 25 s (a locked screen, a tunnel) and reconnects by itself
//   forged     a code with someone else's public key: never let in

import { chromium } from "@playwright/test";

const url = process.argv[2] ?? "http://localhost:5180";
const browser = await chromium.launch({ channel: process.env.PW_CHANNEL ?? "msedge", args: ["--use-angle=swiftshader"] });
/** Read one value of the page's state by its path, such as "ui.presenting.status". */
const state = (page, path) => page.evaluate((p) => p.split(".").reduce((o, k) => o?.[k], window.__forma.store.getState()), path);
const ready = (page) => page.waitForSelector('[data-testid="workspace"][data-ready="true"]', { timeout: 120_000 });
const status = (phone, want, timeout = 120_000) => phone.waitForFunction((w) => window.__forma?.store.getState().ui.presenting.status === w, want, { timeout });
const cutRelays = (context) => context.routeWebSocket(/emqx\.io|hivemq\.com/, (ws) => ws.close());

/** Scenarios to run, from FORMA_NET (comma separated); all of them when it is not set. */
const only = process.env.FORMA_NET?.split(",");
let failed = 0;
async function scenario(name, run) {
  if (only && !only.includes(name)) return;
  const t0 = Date.now();
  try {
    const note = await run();
    console.log(`ok    ${name.padEnd(9)} ${note}  (${((Date.now() - t0) / 1000).toFixed(0)} s)`);
  } catch (e) {
    failed++;
    console.log(`FAIL  ${name.padEnd(9)} ${String(e.message ?? e).split("\n")[0]}`);
  }
}

// The big screen: a box on show, and a code up.
const screenContext = await browser.newContext({ viewport: { width: 1280, height: 720 } });
const screen = await screenContext.newPage();
await screen.goto(url);
await ready(screen);
await screen.getByTestId("start-box").click();
await screen.evaluate(() => window.__forma.screen.start());
await screen.waitForFunction(() => window.__forma.store.getState().ui.remote.status === "waiting", null, { timeout: 60_000 });
const link = await state(screen, "ui.remote.link");

/** Open a phone on the code, let it in on the big screen, and wait until it is live. */
async function join(setup = async () => {}) {
  const context = await browser.newContext({ viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true });
  await setup(context);
  const phone = await context.newPage();
  await phone.goto(link);
  await screen.getByTestId("allow-yes").click({ timeout: 120_000 });
  await status(phone, "live");
  return { context, phone };
}

/** A change made on the phone reaches the big screen; returns how long it took. */
async function follows(phone, height) {
  const t0 = Date.now();
  await phone.evaluate((h) => window.__forma.actions.setMeasure("height", h, { label: "Set height" }), height);
  await screen.waitForFunction((h) => window.__forma.store.getState().scene.solid.height === h, height, { timeout: 30_000 });
  return Date.now() - t0;
}

await scenario("direct", async () => {
  const { context, phone } = await join();
  const ms = await follows(phone, 6);
  await phone.waitForFunction(() => window.__forma.store.getState().ui.presenting.carrier === "direct", null, { timeout: 30_000 }).catch(() => {});
  const carrier = await state(phone, "ui.presenting.carrier");
  await context.close();
  return `a change arrived in ${ms} ms; link: ${carrier}`;
});

await scenario("relay", async () => {
  const { context, phone } = await join((c) => c.addInitScript(() => delete window.RTCPeerConnection));
  const ms = await follows(phone, 7);
  const carrier = await state(phone, "ui.presenting.carrier");
  await context.close();
  if (carrier !== "relay") throw new Error(`expected the relay, got ${carrier}`);
  return `a change arrived in ${ms} ms through the relays`;
});

await scenario("port 443", async () => {
  await cutRelays(screenContext);
  // The big screen's own sockets to the cut relays stay up from before, so start it afresh behind the cut.
  await screen.reload();
  await ready(screen);
  await screen.evaluate(() => window.__forma.screen.start());
  await screen.waitForFunction(() => window.__forma.store.getState().ui.remote.status === "waiting", null, { timeout: 60_000 });
  const here = await state(screen, "ui.remote.link");
  const context = await browser.newContext({ viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true });
  await cutRelays(context);
  await context.addInitScript(() => delete window.RTCPeerConnection);
  const phone = await context.newPage();
  await phone.goto(here);
  await screen.getByTestId("allow-yes").click({ timeout: 120_000 });
  await status(phone, "live");
  const ms = await follows(phone, 8);
  await context.close();
  await screenContext.unrouteAll();
  return `with the other relays cut, a change arrived in ${ms} ms`;
});

// Back on every relay, with a fresh code.
await screen.reload();
await ready(screen);
await screen.evaluate(() => window.__forma.screen.start());
await screen.waitForFunction(() => window.__forma.store.getState().ui.remote.status === "waiting", null, { timeout: 60_000 });
const again = await state(screen, "ui.remote.link");

await scenario("reload", async () => {
  const context = await browser.newContext({ viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true });
  const phone = await context.newPage();
  await phone.goto(again);
  await screen.getByTestId("allow-yes").click({ timeout: 120_000 });
  await status(phone, "live");
  await follows(phone, 6);
  await phone.waitForTimeout(1200); // the phone saves its workspace
  let asked = false;
  const watch = setInterval(async () => (asked ||= (await screen.getByTestId("allow").count().catch(() => 0)) > 0), 300);
  await phone.reload();
  await status(phone, "live");
  const ms = await follows(phone, 9);
  clearInterval(watch);
  await context.close();
  if (asked) throw new Error("the big screen asked about a device it had already let in");
  return `live again without being asked; a change arrived in ${ms} ms`;
});

await scenario("sleep", async () => {
  // A phone whose traffic can be stopped both ways, as when its screen locks or it enters a tunnel.
  let silent = false;
  const context = await browser.newContext({ viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true });
  await context.addInitScript(() => delete window.RTCPeerConnection);
  await context.routeWebSocket(/./, (ws) => {
    const server = ws.connectToServer();
    ws.onMessage((m) => silent || server.send(m));
    server.onMessage((m) => silent || ws.send(m));
  });
  const phone = await context.newPage();
  await phone.goto(again);
  await screen.getByTestId("allow-yes").click({ timeout: 120_000 });
  await status(phone, "live");
  await follows(phone, 5);
  silent = true;
  // The big screen lets go of a phone it has not heard from for 15 s, and the phone notices the silence too.
  await screen.waitForFunction(() => window.__forma.store.getState().ui.remote.status === "waiting", null, { timeout: 40_000 });
  await status(phone, "lost", 40_000);
  await screen.waitForTimeout(5000);
  silent = false;
  await status(phone, "live", 60_000);
  await screen.waitForFunction(() => window.__forma.store.getState().ui.remote.status === "connected", null, { timeout: 60_000 });
  const ms = await follows(phone, 7);
  await context.close();
  return `the big screen let go, the phone came back by itself; a change arrived in ${ms} ms`;
});

await scenario("forged", async () => {
  const { webcrypto } = await import("node:crypto");
  const pair = await webcrypto.subtle.generateKey({ name: "ECDSA", namedCurve: "P-256" }, true, ["sign", "verify"]);
  const other = Buffer.from(await webcrypto.subtle.exportKey("raw", pair.publicKey)).toString("base64url");
  const context = await browser.newContext({ viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true });
  const phone = await context.newPage();
  await phone.goto(again.replace(/pub=[^&]+/, `pub=${other}`));
  await ready(phone);
  await phone.waitForTimeout(12_000);
  const s = await state(phone, "ui.presenting.status");
  await context.close();
  // The phone trusts only frames signed with the key in its code: the real screen's are dropped, so it never gets in.
  if (s === "live" || s === "choose" || s === "waiting") throw new Error(`a phone with a forged code got as far as "${s}"`);
  return `a phone with a forged code stayed at "${s}"`;
});

await browser.close();
console.log(failed ? `\n${failed} failed` : "\nall passed");
process.exit(failed ? 1 : 0);
