"use client";

// The command list: every tool, bench, view, study, export and formula, one
// search away. It opens and closes without animation, because people who use it
// use it all day.

import { CornerDownLeft, Search } from "lucide-react";
import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { copyLink, exportImage, exportNet, exportStl } from "@/lib/export";
import { canvas, emit, type Viewpoint } from "@/store/bus";
import { actions, getCore, useStore } from "@/store/store";
import { shapeTitle } from "@/wasm/forma";
import { BENCHES, TOOLSET } from "./toolset";
import { Formula } from "./Typeset";

interface Command {
  id: string;
  group: string;
  name: string;
  about?: ReactNode;
  words?: string;
  key?: string;
  icon?: ReactNode;
  run: () => void;
}

function useCommands(): Command[] {
  const mode = useStore((s) => s.scene.mode);
  const solid = useStore((s) => s.metrics.solid);
  const hist = useStore((s) => s.hist);
  const ui = useStore((s) => s.ui);
  const printable = useStore((s) => s.scene.mode === "shapes" && !!s.shape?.ok && s.shape.solid);
  return useMemo(() => {
    const out: Command[] = [];
    const bench = BENCHES.find((b) => b.value === mode)!;
    for (const g of TOOLSET[mode])
      for (const i of g.items) {
        if ("tool" in i) out.push({ id: `tool-${i.tool}`, group: `${bench.label} tools`, name: i.name, about: i.about, key: i.key, icon: i.icon, run: () => actions.setTool(i.tool) });
        else if ("study" in i) solid && out.push({ id: `study-${i.study}`, group: `${bench.label} tools`, name: i.name, about: i.about, icon: i.icon, run: () => actions.setSolidView(i.study) });
        else if (i.layer !== "eigen") {
          const l = i.layer;
          out.push({ id: `layer-${l}`, group: `${bench.label} tools`, name: `${ui.layers[l] ? "Hide" : "Show"} ${i.name.toLowerCase()}`, about: i.about, key: i.key, icon: i.icon, run: () => actions.toggleLayer(l) });
        }
      }
    for (const b of BENCHES) if (b.value !== mode) out.push({ id: `bench-${b.value}`, group: "Benches", name: `Open ${b.label}`, about: b.about, icon: b.icon, run: () => actions.setMode(b.value) });
    const views: [Viewpoint, string, string][] = [
      ["iso", "3D view", "0"],
      ["top", "Top view", "1"],
      ["front", "Front view", "2"],
      ["right", "Right view", "3"],
      ["back", "Back view", ""],
      ["left", "Left view", ""],
      ["bottom", "Bottom view", "4"],
    ];
    out.push({ id: "frame", group: "View", name: "Frame the model", key: "F", words: "zoom fit centre center", run: () => emit("frame") });
    for (const [v, name, key] of views) out.push({ id: `view-${v}`, group: "View", name, key: key || undefined, words: "camera isometric elevation plan", run: () => canvas()?.lookFrom(v) });
    out.push({ id: "lens", group: "View", name: ui.parallel ? "Use perspective" : "Use parallel projection", words: "orthographic camera lens", key: "5", run: () => actions.setUI({ parallel: !ui.parallel }) });
    if (mode === "solid" || mode === "matrix" || mode === "shapes")
      for (const [v, name] of [
        ["glass", "Draw as glass"],
        ["clay", "Draw as clay"],
        ["xray", "Draw as x-ray"],
      ] as const)
        if (ui.style !== v) out.push({ id: `style-${v}`, group: "View", name, words: "style material opaque wireframe render", run: () => actions.setUI({ style: v }) });
    out.push({ id: "theme", group: "View", name: ui.theme === "dark" ? "Light canvas" : "Dark canvas", words: "theme mode night", run: () => actions.setTheme(ui.theme === "dark" ? "light" : "dark") });
    out.push({ id: "inspector", group: "View", name: ui.inspector ? "Hide the inspector" : "Show the inspector", words: "panel focus full screen", key: "\\", run: () => actions.setUI({ inspector: !ui.inspector }) });
    out.push({ id: "numbers", group: "View", name: "Units and precision", words: "decimal places significant figures scientific engineering notation radians degrees format", run: () => document.querySelector<HTMLElement>('[data-testid="numbers-open"]')?.click() });
    out.push({ id: "present", group: "View", name: ui.present ? "Leave presentation mode" : "Presentation mode", words: "projector large type", run: () => actions.setPresent(!ui.present) });
    if (hist.canUndo) out.push({ id: "undo", group: "Workspace", name: `Undo${hist.undoLabel ? `: ${hist.undoLabel}` : ""}`, key: "Ctrl Z", run: () => actions.undo() });
    if (hist.canRedo) out.push({ id: "redo", group: "Workspace", name: `Redo${hist.redoLabel ? `: ${hist.redoLabel}` : ""}`, key: "Ctrl Y", run: () => actions.redo() });
    out.push({ id: "new", group: "Workspace", name: "New workspace", words: "blank empty start", run: () => actions.newWorkspace() });
    out.push({ id: "link", group: "Workspace", name: "Copy a link to this workspace", words: "share url", run: () => void copyLink() });
    out.push({ id: "png", group: "Workspace", name: "Export an image", words: "png picture screenshot save", run: () => void exportImage(false) });
    if (solid) {
      out.push({ id: "stl", group: "Workspace", name: "Export for 3D printing", words: "stl mesh save", run: exportStl });
      out.push({ id: "net", group: "Workspace", name: "Export the net to print and fold", words: "svg paper template save", run: exportNet });
    } else if (printable) out.push({ id: "stl", group: "Workspace", name: "Export for 3D printing", words: "stl mesh save", run: exportStl });
    out.push({ id: "library", group: "Workspace", name: "Open the shape library", words: "shapes polyhedra curves fractals catalogue", key: "L", run: () => actions.setUI({ library: true, atlas: false, teach: false }) });
    out.push({ id: "teach", group: "Workspace", name: "Teach", words: "lesson steps stage present projector phone remote class", key: "T", run: () => actions.setUI({ teach: true, atlas: false, library: false }) });
    out.push({ id: "stage", group: "View", name: "Clean stage", words: "projector present big screen fullscreen", run: () => actions.setUI({ stage: true }) });
    return out;
  }, [mode, solid, hist, ui, printable]);
}

/** Every word of the query must start some word of the command. Earlier matches in the name rank higher. */
function score(c: Command, words: string[]): number {
  const name = c.name.toLowerCase();
  const all = `${name} ${c.words ?? ""} ${c.group.toLowerCase()}`;
  let total = 0;
  for (const w of words) {
    const at = name.split(/\s+/).findIndex((x) => x.startsWith(w));
    if (at >= 0) total += 10 - Math.min(at, 6);
    else if (all.split(/\s+/).some((x) => x.startsWith(w))) total += 2;
    else return 0;
  }
  return total;
}

export function Palette() {
  const [query, setQuery] = useState("");
  const [at, setAt] = useState(0);
  const commands = useCommands();
  const list = useRef<HTMLDivElement>(null);
  const input = useRef<HTMLInputElement>(null);
  const close = () => actions.setUI({ palette: false });

  const hits = useMemo(() => {
    const words = query.toLowerCase().split(/\s+/).filter(Boolean);
    if (!words.length) return commands;
    const found = commands
      .map((c) => ({ c, s: score(c, words) }))
      .filter((x) => x.s > 0)
      .sort((a, b) => b.s - a.s)
      .map((x) => x.c);
    const core = getCore();
    const byId = new Map(core.atlas().map((e) => [e.id, e]));
    const formulas = core
      .atlasSearch(query, "", "")
      .slice(0, 6)
      .map((id) => byId.get(id)!)
      .filter(Boolean)
      .map((e): Command => ({ id: `atlas:${e.id}`, group: "Math Atlas", name: e.title, icon: BENCHES.find((b) => b.value === e.model.mode)?.icon, about: <Formula text={e.formula} className="text-[1.15em]" />, run: () => actions.loadAtlas(e) }));
    const shapes = core
      .shapeSearch(query)
      .slice(0, 8)
      .map((id) => core.shape(id)!)
      .filter(Boolean)
      .map((sh): Command => ({ id: `shape:${sh.id}`, group: "Shapes", name: shapeTitle(sh.name), icon: BENCHES.find((b) => b.value === "shapes")?.icon, about: sh.family, run: () => actions.loadShape(sh.id) }));
    return [...found, ...shapes, ...formulas];
  }, [query, commands]);

  useEffect(() => {
    const back = document.activeElement as HTMLElement | null;
    input.current?.focus();
    return () => back?.focus?.();
  }, []);
  useEffect(() => setAt(0), [query]);
  useEffect(() => {
    list.current?.querySelector('[aria-selected="true"]')?.scrollIntoView({ block: "nearest" });
  }, [at]);

  const run = (c: Command | undefined) => {
    if (!c) return;
    close();
    c.run();
  };

  return (
    <div className="fixed inset-0 z-[70] bg-[color-mix(in_oklab,var(--vignette)_55%,transparent)]" onPointerDown={(e) => e.target === e.currentTarget && close()}>
      <div role="dialog" aria-modal="true" aria-label="Commands" data-testid="palette" className="panel panel-solid absolute left-1/2 top-[14vh] flex max-h-[64vh] w-[min(38rem,calc(100vw-2rem))] -translate-x-1/2 flex-col overflow-hidden">
        <label className="flex items-center gap-3 border-b border-rule px-4">
          <Search size={17} strokeWidth={1.75} className="shrink-0 text-ink-3" />
          <input
            ref={input}
            type="text"
            role="combobox"
            aria-expanded="true"
            aria-controls="palette-list"
            aria-activedescendant={hits[at] ? `cmd-${hits[at].id}` : undefined}
            aria-label="Search tools, views and formulas"
            data-testid="palette-input"
            placeholder="Search tools, views and formulas"
            autoComplete="off"
            spellCheck={false}
            className="h-14 min-w-0 flex-1 bg-transparent text-[1.15rem] !outline-none placeholder:text-ink-3"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            onKeyDown={(e) => {
              e.stopPropagation();
              if (e.key === "Escape") close();
              else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
                e.preventDefault();
                if (hits.length) setAt((i) => (i + (e.key === "ArrowDown" ? 1 : -1) + hits.length) % hits.length);
              } else if (e.key === "Enter") {
                e.preventDefault();
                run(hits[at]);
              } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
                e.preventDefault();
                close();
              } else if (e.key === "Tab") e.preventDefault();
            }}
          />
          <kbd>Esc</kbd>
        </label>
        <div ref={list} id="palette-list" role="listbox" aria-label="Commands" className="scroll-y min-h-0 flex-1 p-1.5">
          {hits.length === 0 && <p className="px-3 py-6 text-ink-2">Nothing matches. Try a plainer word, such as {"“"}slice{"”"}, {"“"}volume{"”"} or {"“"}export{"”"}.</p>}
          {hits.map((c, i) => (
            <div key={c.id}>
              {(i === 0 || hits[i - 1].group !== c.group) && <div className="px-3 pb-1 pt-3 text-[0.93em] text-ink-3 first:pt-1.5">{c.group}</div>}
              <div
                id={`cmd-${c.id}`}
                role="option"
                aria-selected={i === at}
                data-testid={`cmd-${c.id}`}
                className={`flex min-h-11 cursor-pointer items-center gap-3 rounded-[12px] px-3 ${i === at ? "bg-well [--facet:var(--amber)]" : "text-ink-2"}`}
                onPointerMove={() => at !== i && setAt(i)}
                onClick={() => run(c)}
              >
                <span className="grid w-6 shrink-0 place-items-center">{c.icon}</span>
                <span className="shrink-0 font-medium text-ink">{c.name}</span>
                <span className="min-w-0 flex-1 truncate text-ink-3">{c.about}</span>
                {i === at ? <CornerDownLeft size={15} className="shrink-0 text-ink-3" /> : c.key ? <kbd className="shrink-0">{c.key}</kbd> : null}
              </div>
            </div>
          ))}
        </div>
      </div>
    </div>
  );
}
