"use client";

import { useEffect, useRef, useState } from "react";
import { Vector3 } from "three";
import { Stage } from "@/canvas/stage";
import { heatColor } from "@/canvas/theme";
import { FieldView } from "@/canvas/views/field";
import { MatrixView } from "@/canvas/views/matrix";
import { SolidView } from "@/canvas/views/solid";
import { SurfaceView } from "@/canvas/views/surface";
import { TrussView } from "@/canvas/views/truss";
import { bus } from "@/store/bus";
import { actions, useStore, type Tool } from "@/store/store";
import { Chan, Group, loadCore } from "@/wasm/forma";
import { Hint, Inspector, Timeline, ToolDock, TopBar } from "./Chrome";
import { AtlasDrawer, ClassroomDrawer } from "./Drawers";

const SOLID_KEYS: Record<string, Tool> = { s: "sketch", v: "select", p: "pull", o: "orbit" };
const OTHER_KEYS: Record<string, Tool> = { v: "select", o: "orbit" };
const TRUSS_KEYS: Record<string, Tool> = { v: "select", j: "node", m: "member", u: "support", l: "load", e: "erase", o: "orbit" };

export default function Workspace() {
  const host = useRef<HTMLDivElement>(null);
  const tether = useRef<SVGPathElement>(null);
  const [failed, setFailed] = useState<string | null>(null);
  const ready = useStore((s) => s.ready);
  const atlas = useStore((s) => s.ui.atlas);
  const classroom = useStore((s) => s.ui.classroom);
  const present = useStore((s) => s.ui.present);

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
        await actions.boot(core);
        if (dead) return;
        stage.start();
        const st = stage;
        // Keep the model centred in the area the inspector leaves open.
        const panel = document.querySelector<HTMLElement>("[data-inspector]");
        const measure = () => {
          if (!panel) return;
          const r = panel.getBoundingClientRect();
          const sheet = window.innerWidth < 768;
          // On a phone the header and the tool strip stack at the top.
          const dock = document.querySelector<HTMLElement>('aside[aria-label="Tools"]');
          const top = sheet ? (dock?.getBoundingClientRect().bottom ?? 120) : 56;
          st.setInsets(sheet ? 0 : window.innerWidth - r.left, sheet ? window.innerHeight - r.top : 0, top);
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
          project: (x: number, y: number, z: number) => {
            const p = st.project(new Vector3(x, y, z));
            const r = st.renderer.domElement.getBoundingClientRect();
            return { x: p.x + r.left, y: p.y + r.top };
          },
          wpp: () => st.wpp,
          pose: () => ({ polar: st.rig.polar, az: st.rig.az, dist: st.rig.dist }),
          settled: () => !st.rig.moving && !actions.animating(),
          trussHeat: () => {
            const scalars = core.f32(Group.Truss, Chan.Scalars);
            return Array.from({ length: scalars.length / 4 }, (_, i) => ({ scalar: scalars[i * 4], color: heatColor(st.theme, scalars[i * 4]) }));
          },
          solidBuffer: () => ({ ptr: core.engine.ptr(Group.Solid, Chan.Positions), len: core.engine.len(Group.Solid, Chan.Positions), heap: core.buffer.byteLength }),
        };
      })
      .catch((e: unknown) => setFailed(e instanceof Error ? e.message : String(e)));
    return () => {
      dead = true;
      bus.removeEventListener("frame", frame);
      insets?.disconnect();
      stopInsets();
      stage?.dispose();
    };
  }, []);

  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      const el = e.target as HTMLElement | null;
      const typing = !!el && (el.tagName === "INPUT" || el.tagName === "TEXTAREA" || el.tagName === "SELECT" || el.isContentEditable);
      const mod = e.ctrlKey || e.metaKey;
      const k = e.key.toLowerCase();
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
        return;
      }
      if (k === "a") return actions.setUI({ atlas: !s.ui.atlas, classroom: false });
      if (k === "f") return bus.dispatchEvent(new Event("frame"));
      const tool = (s.scene.mode === "truss" ? TRUSS_KEYS : s.scene.mode === "solid" ? SOLID_KEYS : OTHER_KEYS)[k];
      if (tool) actions.setTool(tool);
    };
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, []);

  return (
    <main className="fixed inset-0 overflow-hidden bg-paper" data-ready={ready} data-testid="workspace">
      <h1 className="sr-only">Forma: sketch, extrude and bind equations to geometry</h1>
      <div ref={host} className="absolute inset-0" data-testid="canvas-host" />
      {!present && <ToolDock />}
      <TopBar />
      <Inspector />
      <Timeline />
      <Hint />
      {ready && atlas && <AtlasDrawer />}
      {ready && classroom && <ClassroomDrawer />}
      {/* The binding tether is drawn above every panel so it can reach a chip inside one. */}
      <svg className="pointer-events-none fixed inset-0 z-50 h-full w-full" aria-hidden="true">
        <path ref={tether} className="tether" />
      </svg>
      {failed && (
        <div role="alert" className="panel absolute left-1/2 top-1/2 z-50 w-[min(26rem,90vw)] -translate-x-1/2 -translate-y-1/2 p-5">
          <h2 className="mb-1 text-[1.1em] font-semibold">The geometry engine did not load</h2>
          <p className="text-ink-2">Forma needs WebAssembly and WebGL 2. Reload the page; if it still fails, try a current version of Chrome, Edge, Firefox or Safari.</p>
          <p className="num mt-2 text-[0.9em] text-ink-3">{failed}</p>
        </div>
      )}
    </main>
  );
}
