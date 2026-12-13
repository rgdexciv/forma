"use client";

import { useEffect, useRef, useState } from "react";
import { Vector3 } from "three";
import { Stage } from "@/canvas/stage";
import { heatColor } from "@/canvas/theme";
import { FieldView } from "@/canvas/views/field";
import { MatrixView } from "@/canvas/views/matrix";
import { ShapesView } from "@/canvas/views/shapes";
import { SolidView } from "@/canvas/views/solid";
import { SurfaceView } from "@/canvas/views/surface";
import { TrussView } from "@/canvas/views/truss";
import { bus, canvas, setCanvas, type Viewpoint } from "@/store/bus";
import { actions, DRAWING, useStore } from "@/store/store";
import { Chan, Group, loadCore } from "@/wasm/forma";
import { Demonstration, Inspector, Status, Timeline, ToolDock, TopBar, ViewControls } from "./Chrome";
import { AtlasDrawer } from "./Drawers";
import { ShapeLibrary } from "./Library";
import { AllowPhone, StageCaption, TeachDrawer } from "./Teach";
import { readPairing, type Pairing } from "@/lib/remote";
import { presenter, screen } from "@/store/present";
import { lesson } from "@/store/teach";
import { Mark } from "./icons";
import { Palette } from "./Palette";
import { PhoneTabs } from "./Phone";
import { PointerDot, PresentingChoice } from "./Presenting";
import { layerReady, layersFor, toolsFor } from "./toolset";

const VIEW_KEYS: Record<string, Viewpoint> = { "0": "iso", "1": "top", "2": "front", "3": "right", "4": "bottom" };

/** `pairing`: from a big screen's code. This workspace then presents to that screen. */
export default function Workspace({ pairing = null }: { pairing?: Pairing | null }) {
  const host = useRef<HTMLDivElement>(null);
  const tether = useRef<SVGPathElement>(null);
  const [failed, setFailed] = useState<string | null>(null);
  const ready = useStore((s) => s.ready);
  const atlas = useStore((s) => s.ui.atlas);
  const teach = useStore((s) => s.ui.teach);
  const stage = useStore((s) => s.ui.stage);
  const present = useStore((s) => s.ui.present);
  const palette = useStore((s) => s.ui.palette);
  const library = useStore((s) => s.ui.library);

  useEffect(() => {
    let stage: Stage | null = null;
    let dead = false;
    let insets: ResizeObserver | null = null;
    let stopInsets = () => {};
    const frame = () => {
      const s = useStore.getState();
      actions.setUI({ frameRev: s.ui.frameRev + 1, frameIso: s.scene.mode !== "solid" || s.scene.solid.height > 0 });
    };
    bus.addEventListener("frame", frame);
    loadCore()
      .then(async (core) => {
        if (dead || !host.current) return;
        stage = new Stage(host.current, core, tether.current);
        stage.register("solid", new SolidView(stage));
        stage.register("surface", new SurfaceView(stage));
        stage.register("field", new FieldView(stage));
        stage.register("matrix", new MatrixView(stage));
        stage.register("truss", new TrussView(stage));
        stage.register("shapes", new ShapesView(stage));
        await actions.boot(core);
        if (dead) return;
        stage.start();
        const st = stage;
        setCanvas({
          lookFrom: (v) => st.lookFrom(v),
          zoom: (f) => st.rig.glideZoom(f),
          orbit: (dx, dy) => st.rig.orbit(dx, dy),
          release: () => st.rig.release(),
          snapshot: (clear) => st.snapshot(clear),
          pose: () => st.pose(),
          follow: (p) => st.follow(p),
          turn: (rate) => {
            st.rig.turn(rate);
            st.invalidate();
          },
          project: (x, y, z) => st.project(new Vector3(x, y, z)),
        });
        // Keep the model centred in the area the inspector leaves open.
        const panel = document.querySelector<HTMLElement>("[data-inspector]");
        const measure = () => {
          if (!panel) return;
          const r = panel.getBoundingClientRect();
          const sheet = window.innerWidth < 768;
          // On a phone the header and the tool strip stack at the top.
          const dock = document.querySelector<HTMLElement>('aside[aria-label="Tools"]');
          const top = sheet ? (dock?.getBoundingClientRect().bottom ?? 120) : 64;
          // On a phone the sheet covers the bottom; folded away, only the tab bar does.
          const bar = document.querySelector<HTMLElement>("[data-tabbar]")?.getBoundingClientRect();
          const bottom = !sheet ? 0 : r.height > 0 ? window.innerHeight - r.top : bar && bar.height > 0 ? window.innerHeight - bar.top : 0;
          document.documentElement.style.setProperty("--sheet", `${Math.round(bottom)}px`);
          // A hidden panel measures zero: the whole width is open.
          st.setInsets(sheet || r.width === 0 ? 0 : window.innerWidth - r.left, bottom, top);
        };
        if (panel) {
          insets = new ResizeObserver(measure);
          insets.observe(panel);
          window.addEventListener("resize", measure);
          stopInsets = () => window.removeEventListener("resize", measure);
          measure();
        }
        // Hooks for the end-to-end tests: read state and convert world points to pixels.
        (window as unknown as { __forma: unknown }).__forma = {
          store: useStore,
          actions,
          shape: (id: string) => actions.loadShape(id),
          lesson,
          screen,
          presenter,
          // Present this page's workspace on the screen whose code holds this link.
          presentTo: (link: string) => {
            const to = readPairing(link);
            return to ? presenter.start(to) : Promise.resolve();
          },
          // Build one shape straight from the engine: for checking the whole library in a browser.
          buildShape: (id: string, params: Record<string, number> = {}) => {
            const t = performance.now();
            const r = core.shapeBuild(id, params);
            return { ok: r.ok, error: r.error ?? null, ms: performance.now() - t, facts: r.facts?.length ?? 0 };
          },
          shapeIds: () => core.shapes().shapes.map((s) => s.id),
          findShape: (name: string) => core.shapes().shapes.find((s) => [s.name, ...s.aka].some((n) => n.toLowerCase() === name.toLowerCase()))?.id ?? null,
          atlas: (id: string) => {
            const e = core.atlas().find((x) => x.id === id);
            if (e) actions.loadAtlas(e);
          },
          project: (x: number, y: number, z: number) => {
            const p = st.project(new Vector3(x, y, z));
            const r = st.renderer.domElement.getBoundingClientRect();
            return { x: p.x + r.left, y: p.y + r.top };
          },
          wpp: () => st.wpp,
          sharpness: () => st.sharpness,
          orbit: (dx: number, dy: number) => st.rig.orbit(dx, dy),
          pose: () => ({ polar: st.rig.polar, az: st.rig.az, dist: st.rig.dist, moving: { ...(st.rig as unknown as { spin: object }).spin, busy: (st.rig as unknown as { busy: boolean }).busy, pending: (st.rig as unknown as { pending: number }).pending } }),
          settled: () => !st.rig.moving && !actions.animating(),
          trussHeat: () => {
            const scalars = core.f32(Group.Truss, Chan.Scalars);
            return Array.from({ length: scalars.length / 4 }, (_, i) => ({ scalar: scalars[i * 4], color: heatColor(st.theme, scalars[i * 4]) }));
          },
          solidBuffer: () => ({ ptr: core.engine.ptr(Group.Solid, Chan.Positions), len: core.engine.len(Group.Solid, Chan.Positions), heap: core.buffer.byteLength }),
        };
        if (pairing) void presenter.start(pairing);
      })
      .catch((e: unknown) => setFailed(e instanceof Error ? e.message : String(e)));
    return () => {
      dead = true;
      screen.stop();
      presenter.stop();
      bus.removeEventListener("frame", frame);
      insets?.disconnect();
      stopInsets();
      setCanvas(null);
      stage?.dispose();
    };
  }, [pairing]);

  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      const el = e.target as HTMLElement | null;
      const typing = !!el && (el.tagName === "INPUT" || el.tagName === "TEXTAREA" || el.tagName === "SELECT" || el.isContentEditable);
      const mod = e.ctrlKey || e.metaKey;
      const k = e.key.toLowerCase();
      if (mod && k === "k") {
        e.preventDefault();
        actions.setUI({ palette: !useStore.getState().ui.palette });
        return;
      }
      if (useStore.getState().ui.palette) return;
      // On a clean stage the keys run the lesson: arrows, and the page keys a presentation clicker sends.
      if (useStore.getState().ui.stage && !typing) {
        // While a phone presents, the stage is not left by accident: Take back control ends it.
        if (e.key === "Escape") return screen.busy ? undefined : actions.setUI({ stage: false });
        // While a phone presents, its workspace is the one that steps; this screen follows.
        if (["ArrowRight", "PageDown", " "].includes(e.key)) {
          e.preventDefault();
          return screen.ask("next") || lesson.next();
        }
        if (["ArrowLeft", "PageUp"].includes(e.key)) {
          e.preventDefault();
          return screen.ask("prev") || lesson.prev();
        }
      }
      if (mod && k === "z") {
        if (typing) return;
        e.preventDefault();
        if (e.shiftKey) actions.redo();
        else actions.undo();
        return;
      }
      if (mod && k === "y") {
        if (typing) return;
        e.preventDefault();
        actions.redo();
        return;
      }
      if (typing || mod || e.altKey) return;
      const s = useStore.getState();
      if (e.key === "Escape") {
        if (s.ui.armed || s.ui.pending) actions.setUI({ armed: null, pending: null });
        else if (s.ui.tool === "measure" || s.ui.tool === "angle" || (DRAWING.has(s.ui.tool) && s.scene.solid.shape)) actions.setTool("select");
        return;
      }
      if (k === "a") return actions.setUI({ atlas: !s.ui.atlas, teach: false, library: false });
      // L is the load tool on the truss bench; everywhere else it opens the shape library.
      if (k === "l" && s.scene.mode !== "truss") return actions.setUI({ library: !s.ui.library, atlas: false, teach: false });
      if (k === "t") return actions.setUI({ teach: !s.ui.teach, atlas: false, library: false });
      if (k === "f") return bus.dispatchEvent(new Event("frame"));
      if (k === "/") {
        e.preventDefault();
        return actions.setUI({ palette: true });
      }
      if (k === "\\") return actions.setUI({ inspector: !s.ui.inspector });
      if (k === "5") return actions.setUI({ parallel: !s.ui.parallel });
      if (VIEW_KEYS[k]) return canvas()?.lookFrom(VIEW_KEYS[k]);
      const def = toolsFor(s.scene.mode).find((t) => t.key.toLowerCase() === k);
      if (def) return actions.setTool(def.tool);
      const layer = layersFor(s.scene.mode).find((l) => l.key?.toLowerCase() === k);
      if (layer && layer.layer !== "eigen" && layerReady(layer.layer, s)) actions.toggleLayer(layer.layer);
    };
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, []);

  return (
    <main className="fixed inset-0 overflow-hidden bg-paper" data-ready={ready} data-testid="workspace">
      <h1 className="sr-only">Forma: sketch, extrude and bind equations to geometry</h1>
      <div ref={host} className="absolute inset-0" data-testid="canvas-host" />
      {!ready && !failed && (
        <div className="absolute inset-0 grid place-items-center text-ink-3" aria-hidden="true">
          <span className="animate-pulse">
            <Mark size={56} />
          </span>
        </div>
      )}
      {ready && <PointerDot />}
      {!stage && <Demonstration />}
      {!present && !stage && <ToolDock />}
      {!stage && <TopBar />}
      <Inspector />
      {!stage && <ViewControls />}
      {!stage && <Timeline />}
      {!stage && <Status />}
      {!stage && <PhoneTabs />}
      {ready && stage && <StageCaption />}
      {ready && atlas && <AtlasDrawer />}
      {ready && teach && <TeachDrawer />}
      {ready && library && <ShapeLibrary />}
      {ready && palette && <Palette />}
      {ready && <PresentingChoice />}
      {ready && <AllowPhone />}
      {/* The binding tether is drawn above every panel so it can reach a chip inside one. */}
      <svg className="pointer-events-none fixed inset-0 z-50 h-full w-full" aria-hidden="true">
        <path ref={tether} className="tether" />
      </svg>
      {failed && (
        <div role="alert" className="panel panel-solid absolute left-1/2 top-1/2 z-50 w-[min(28rem,90vw)] -translate-x-1/2 -translate-y-1/2 p-6">
          <h2 className="mb-1.5 text-[1.4em] font-semibold tracking-[-0.015em]">The geometry engine did not load</h2>
          <p className="text-ink-2">Forma needs WebAssembly and WebGL 2. Reload the page; if it still fails, try a current version of Chrome, Edge, Firefox or Safari.</p>
          <p className="num mt-2 text-[0.9em] text-ink-3">{failed}</p>
        </div>
      )}
    </main>
  );
}
