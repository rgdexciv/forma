"use client";

import { BookOpen, Box, ChevronDown, Shapes as ShapesIcon, Download, Image as ImageIcon, Link2, Minus, Moon, PanelRight, Pause, Play, Plus, Presentation, Redo2, Scissors, Search, Sun, Trash2, Undo2 } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { copyLink, exportImage, exportNet, exportStl } from "@/lib/export";
import { fixed, num, short } from "@/lib/format";
import { canvas, emit, type Viewpoint } from "@/store/bus";
import { onHud } from "@/store/hud";
import type { Mode } from "@/store/scene";
import { actions, DRAWING, useStore, usesTime } from "@/store/store";
import * as I from "./icons";
import { FieldPanel, MatrixPanel, SurfacePanel, TrussPanel } from "./panels/Benches";
import { ShapesPanel } from "./panels/ShapesPanel";
import { SolidPanel } from "./panels/SolidPanel";
import { LessonSheet, PhoneView, ScreenSheet, usePhone } from "./Phone";
import { PresentingChip } from "./Presenting";
import { GridMenu, NumbersMenu } from "./Settings";
import { BENCHES, hintFor, layerBlocked, TOOLSET, type Item } from "./toolset";
import { IconButton, Segmented, Slider, TextField, useDismiss } from "./ui";

const stagger = (i: number, fx = "0px", fy = "-14px") => ({ "--i": i, "--fx": fx, "--fy": fy }) as React.CSSProperties;

// ------------------------------------------------------------------ top bar

function WorkspaceMenu() {
  const title = useStore((s) => s.scene.title);
  const id = useStore((s) => s.scene.id);
  const list = useStore((s) => s.workspaces);
  const [open, setOpen] = useState(false);
  const ref = useDismiss(open, () => setOpen(false));
  return (
    <div className="relative flex min-w-0 flex-1 items-center" ref={ref}>
      <TextField value={title} label="Workspace name" testId="title" onCommit={(v) => actions.rename(v)} className="!min-h-8 truncate !bg-transparent font-medium md:!w-[10.5rem] min-[1400px]:!w-[13.5rem]" />
      <IconButton
        small
        tip="below"
        label="Workspaces"
        aria-expanded={open}
        onClick={() => {
          if (!open) void actions.refreshWorkspaces();
          setOpen(!open);
        }}
      >
        <ChevronDown size={15} strokeWidth={2} />
      </IconButton>
      {open && (
        <div className="panel panel-solid enter absolute left-0 top-[calc(100%+12px)] z-50 w-[20rem] origin-top-left p-1.5" role="menu" aria-label="Workspaces">
          <button
            type="button"
            role="menuitem"
            className="btn btn-quiet w-full !justify-start !rounded-[12px]"
            data-testid="new-workspace"
            onClick={() => {
              actions.newWorkspace();
              setOpen(false);
            }}
          >
            <Plus size={16} strokeWidth={2} />
            New workspace
          </button>
          <div className="scroll-y max-h-[50vh]">
            {list
              .filter((w) => w.id !== id)
              .map((w) => (
                <div key={w.id} className="flex items-center">
                  <button
                    type="button"
                    role="menuitem"
                    className="btn btn-quiet min-w-0 flex-1 !justify-start !rounded-[12px]"
                    onClick={() => {
                      void actions.openWorkspace(w.id);
                      setOpen(false);
                    }}
                  >
                    <span className="truncate">{w.title}</span>
                    <span className="ml-auto shrink-0 pl-2 font-normal text-ink-3">{new Date(w.updated).toLocaleDateString(undefined, { month: "short", day: "numeric" })}</span>
                  </button>
                  <IconButton small tip="above" label={`Delete ${w.title}`} onClick={() => void actions.removeWorkspace(w.id)}>
                    <Trash2 size={14} strokeWidth={1.75} />
                  </IconButton>
                </div>
              ))}
          </div>
          <p className="border-t border-rule px-3 pb-2 pt-2.5 text-ink-3">Saved in this browser. Nothing leaves your device unless you share a link.</p>
        </div>
      )}
    </div>
  );
}

function ExportMenu() {
  const solid = useStore((s) => s.metrics.solid && s.scene.mode === "solid");
  const printable = useStore((s) => solid || (s.scene.mode === "shapes" && !!s.shape?.ok && s.shape.solid));
  const [open, setOpen] = useState(false);
  const ref = useDismiss(open, () => setOpen(false));
  const item = (name: string, about: string, icon: React.ReactNode, run: () => void, testId: string, off = false) => (
    <button
      type="button"
      role="menuitem"
      disabled={off}
      data-testid={testId}
      className="flex w-full cursor-pointer items-center gap-3 rounded-[12px] px-3 py-2 text-left transition-colors duration-150 enabled:hover:bg-well disabled:cursor-default disabled:opacity-45"
      onClick={() => {
        setOpen(false);
        run();
      }}
    >
      <span className="grid h-9 w-9 shrink-0 place-items-center rounded-[10px] bg-well">{icon}</span>
      <span className="min-w-0">
        <span className="block font-medium">{name}</span>
        <span className="block text-ink-3">{about}</span>
      </span>
    </button>
  );
  return (
    <div className="relative" ref={ref}>
      <IconButton tip="below end" label="Share and export" aria-expanded={open} data-testid="export-open" onClick={() => setOpen(!open)}>
        <Download size={18} strokeWidth={1.75} />
      </IconButton>
      {open && (
        <div className="panel panel-solid enter absolute right-0 top-[calc(100%+12px)] z-50 w-[19rem] origin-top-right p-1.5" role="menu" aria-label="Share and export">
          {item("Copy a link", "Opens as an independent copy", <Link2 size={17} strokeWidth={1.75} />, () => void copyLink(), "export-link")}
          {item("Image", "PNG at twice screen size", <ImageIcon size={17} strokeWidth={1.75} />, () => void exportImage(false), "export-png")}
          {item("Image, no background", "PNG to place on a slide", <ImageIcon size={17} strokeWidth={1.75} strokeDasharray="3 2.500" />, () => void exportImage(true), "export-png-clear")}
          {item("3D print", printable ? "STL in millimetres" : "Needs a solid", <Box size={17} strokeWidth={1.75} />, exportStl, "export-stl", !printable)}
          {item("Paper net", solid ? "SVG at true size: print, cut, fold" : "Needs a solid", <Scissors size={17} strokeWidth={1.75} />, exportNet, "export-net", !solid)}
        </div>
      )}
    </div>
  );
}

const Divider = ({ className = "" }: { className?: string }) => <span className={`mx-1 h-5 w-px shrink-0 bg-rule-strong ${className}`} aria-hidden="true" />;

export function TopBar() {
  const mode = useStore((s) => s.scene.mode);
  const hist = useStore((s) => s.hist);
  const theme = useStore((s) => s.ui.theme);
  const atlas = useStore((s) => s.ui.atlas);
  const teach = useStore((s) => s.ui.teach);
  const library = useStore((s) => s.ui.library);
  const inspector = useStore((s) => s.ui.inspector);
  return (
    <header className="pointer-events-none absolute inset-x-0 top-0 z-30 flex flex-wrap items-start justify-between gap-2 p-3" data-tips>
      <div className="panel arrive pointer-events-auto flex h-[3.25rem] items-center gap-1 pl-3 pr-1.5 max-md:w-full" style={stagger(0)}>
        <I.Mark size={25} />
        <span className="ml-1 text-[1.2em] font-semibold tracking-[-0.015em]">Forma</span>
        <Divider />
        <WorkspaceMenu />
        <PresentingChip />
      </div>

      <nav className="panel arrive pointer-events-auto hidden p-1.5 lg:block" aria-label="Benches" style={stagger(1)}>
        <Segmented bare label="Bench" value={mode} options={BENCHES} onChange={(m) => actions.setMode(m)} className="max-[1260px]:[&_svg]:hidden" />
      </nav>
      <select aria-label="Bench" className="panel pointer-events-auto h-[3.25rem] px-4 font-semibold lg:hidden" value={mode} onChange={(e) => actions.setMode(e.target.value as Mode)}>
        {BENCHES.map((b) => (
          <option key={b.value} value={b.value}>
            {b.label}
          </option>
        ))}
      </select>

      <div className="panel arrive pointer-events-auto flex items-center p-1.5" style={stagger(2)}>
        <button
          type="button"
          aria-label="Search tools, views and formulas"
          data-testid="palette-open"
          className="mr-1 flex h-10 cursor-pointer items-center gap-2 rounded-[12px] bg-well px-3 text-ink-2 transition-colors duration-150 hover:text-ink max-md:hidden"
          onClick={() => actions.setUI({ palette: true })}
        >
          <Search size={16} strokeWidth={1.75} />
          <span className="max-[1400px]:hidden">Search</span>
          <kbd className="max-[1180px]:hidden">Ctrl K</kbd>
        </button>
        <IconButton tip="below" label={hist.undoLabel ? `Undo: ${hist.undoLabel}` : "Undo"} shortcut="Ctrl Z" disabled={!hist.canUndo} data-testid="undo" onClick={() => actions.undo()}>
          <Undo2 size={18} strokeWidth={1.75} />
        </IconButton>
        <IconButton tip="below" label={hist.redoLabel ? `Redo: ${hist.redoLabel}` : "Redo"} shortcut="Ctrl Y" disabled={!hist.canRedo} data-testid="redo" onClick={() => actions.redo()}>
          <Redo2 size={18} strokeWidth={1.75} />
        </IconButton>
        <Divider className="max-md:hidden" />
        <IconButton className="max-md:!hidden" tip="below" label="Shape library" hint="Every named shape, with exact measures." shortcut="L" pressed={library} data-testid="library-open" onClick={() => actions.setUI({ library: !library, atlas: false, teach: false })}>
          <ShapesIcon size={18} strokeWidth={1.75} />
        </IconButton>
        <IconButton tip="below" label="Math Atlas" hint="40 formulas, each with a model." shortcut="A" pressed={atlas} data-testid="atlas-open" onClick={() => actions.setUI({ atlas: !atlas, teach: false, library: false })}>
          <BookOpen size={18} strokeWidth={1.75} />
        </IconButton>
        <IconButton className="max-md:!hidden" tip="below" label="Teach" hint="Clean stage, lesson steps, and presenting from a phone." shortcut="T" pressed={teach} data-testid="teach-open" onClick={() => actions.setUI({ teach: !teach, atlas: false, library: false })}>
          <Presentation size={18} strokeWidth={1.75} />
        </IconButton>
        <ExportMenu />
        <Divider className="max-md:hidden" />
        <NumbersMenu />
        <IconButton tip="below end" label={theme === "dark" ? "Light canvas" : "Dark canvas"} data-testid="theme" onClick={() => actions.setTheme(theme === "dark" ? "light" : "dark")}>
          {theme === "dark" ? <Sun size={18} strokeWidth={1.75} /> : <Moon size={18} strokeWidth={1.75} />}
        </IconButton>
        <IconButton className="max-md:!hidden" tip="below end" label={inspector ? "Hide the inspector" : "Show the inspector"} shortcut="\" data-testid="inspector-toggle" onClick={() => actions.setUI({ inspector: !inspector })}>
          <PanelRight size={18} strokeWidth={1.75} />
        </IconButton>
      </div>
    </header>
  );
}

// ------------------------------------------------------------------ palette

function DockItem({ item }: { item: Item }) {
  const tool = useStore((s) => s.ui.tool);
  const view = useStore((s) => s.scene.solid.view);
  const solid = useStore((s) => s.metrics.solid);
  const layers = useStore((s) => s.ui.layers);
  const eigen = useStore((s) => s.scene.matrix.eigen);
  const blocked = useStore((s) => ("layer" in item ? layerBlocked(item.layer, s) : null));
  if ("tool" in item)
    return (
      <IconButton className="tool" label={item.name} hint={item.about} shortcut={item.key} pressed={tool === item.tool} data-testid={`tool-${item.tool}`} onClick={() => actions.setTool(item.tool)}>
        {item.icon}
      </IconButton>
    );
  if ("study" in item)
    return (
      <IconButton label={item.name} hint={solid ? item.about : "Pull the shape into a solid first."} pressed={view === item.study} disabled={!solid} data-testid={`study-${item.study}`} onClick={() => actions.setSolidView(item.study)}>
        {item.icon}
      </IconButton>
    );
  const id = item.layer;
  return (
    <IconButton
      className="layer"
      label={item.name}
      hint={blocked ?? item.about}
      shortcut={item.key}
      disabled={!!blocked}
      pressed={id === "eigen" ? eigen : layers[id] && !blocked}
      data-testid={`layer-${id}`}
      onClick={() => (id === "eigen" ? actions.mutate((s) => ({ ...s, matrix: { ...s.matrix, eigen: !s.matrix.eigen } }), { label: "Toggle eigenvectors" }) : actions.toggleLayer(id))}
    >
      {item.icon}
    </IconButton>
  );
}

export function ToolDock() {
  const mode = useStore((s) => s.scene.mode);
  const hasShape = useStore((s) => !!s.scene.solid.shape);
  const snap = useStore((s) => s.ui.snap);
  const tool = useStore((s) => s.ui.tool);
  const sides = useStore((s) => s.ui.sides);
  const gridMenu = useStore((s) => s.ui.gridMenu && s.scene.mode === "solid");
  const step = useStore((s) => s.ui.prefs.grid);
  const grids = mode === "solid" || mode === "truss";
  return (
    <div className="pointer-events-none absolute left-3 top-1/2 z-20 flex -translate-y-1/2 items-start gap-2 max-md:right-3 max-md:top-[8.4rem] max-md:translate-y-0 max-md:flex-col" data-tips>
      <aside
        className="panel arrive pointer-events-auto flex flex-col gap-1.5 p-1.5 max-md:max-w-full max-md:flex-row max-md:items-center max-md:overflow-x-auto"
        aria-label="Tools"
        style={stagger(3, "-14px", "0px")}
      >
        {TOOLSET[mode].map((g) => (
          <div key={g.title} role="group" aria-label={g.title} className="border-b border-rule pb-1.5 [&:last-child]:border-0 [&:last-child]:pb-0 max-md:flex max-md:shrink-0 max-md:border-b-0 max-md:border-r max-md:pb-0 max-md:pr-1.5">
            <div className="px-1.5 pb-1 pt-0.5 text-[0.75rem] font-medium text-ink-3 max-md:hidden" aria-hidden="true">
              {g.title}
            </div>
            <div className="grid grid-cols-2 gap-0.5 max-md:flex">
              {g.items.map((i) => (
                <DockItem key={"tool" in i ? i.tool : "study" in i ? i.study : i.layer} item={i} />
              ))}
            </div>
          </div>
        ))}
        {grids && (
          <div className="grid grid-cols-2 gap-0.5 max-md:flex max-md:shrink-0">
            <IconButton className="layer" label="Snap to grid" hint={snap ? "On. Hold Alt to move freely." : "Off. Everything moves freely."} pressed={snap} data-testid="snap" onClick={() => actions.setUI({ snap: !snap })}>
              <I.Snap />
            </IconButton>
            {mode === "solid" && (
              <IconButton label="Grid and snap" hint={`Grid step ${step}, and the angle step for turning.`} pressed={gridMenu} aria-expanded={gridMenu} data-testid="grid-open" onClick={() => actions.setUI({ gridMenu: !gridMenu })}>
                <I.GridStep />
              </IconButton>
            )}
            {mode === "solid" && (
              <IconButton label="Clear the drawing" hint="You can undo this." disabled={!hasShape} data-testid="clear" onClick={() => actions.clearSolid()}>
                <Trash2 size={19} strokeWidth={1.5} />
              </IconButton>
            )}
          </div>
        )}
      </aside>
      {gridMenu && <GridMenu />}
      {mode === "solid" && tool === "ngon" && !gridMenu && (
        <div className="panel enter pointer-events-auto flex origin-left items-center gap-1 p-1.5 pl-3.5" role="group" aria-label="Polygon sides">
          <span className="text-ink-2">Sides</span>
          <IconButton small tip="below" label="Fewer sides" disabled={sides <= 3} onClick={() => actions.setUI({ sides: Math.max(3, sides - 1) })}>
            <Minus size={15} strokeWidth={2} />
          </IconButton>
          <output className="num w-6 text-center text-[1.1em] font-semibold" data-testid="sides">
            {sides}
          </output>
          <IconButton small tip="below" label="More sides" disabled={sides >= 24} onClick={() => actions.setUI({ sides: Math.min(24, sides + 1) })}>
            <Plus size={15} strokeWidth={2} />
          </IconButton>
        </div>
      )}
    </div>
  );
}

// ---------------------------------------------------------------- inspector

export function Inspector() {
  const mode = useStore((s) => s.scene.mode);
  const ready = useStore((s) => s.ready);
  const open = useStore((s) => s.ui.inspector);
  // On a clean stage the inspector hides but stays mounted, so the canvas still learns that the whole width is free.
  const stage = useStore((s) => s.ui.stage);
  // Every reading in the panels follows the number style: a change redraws them.
  useStore((s) => s.ui.prefs.numbers);
  // On a phone this is the sheet above the tab bar: it holds whichever section the bar picked, and folds away.
  const phone = usePhone();
  const tab = useStore((s) => s.ui.phoneTab);
  const sheet = useStore((s) => s.ui.sheet);
  const bench = BENCHES.find((b) => b.value === mode)!;
  const section = phone && ready ? tab : "model";
  return (
    <aside
      className={`panel arrive pointer-events-auto absolute right-3 top-[4.75rem] z-20 flex max-h-[calc(100dvh-5.5rem)] w-[var(--inspector)] flex-col overflow-hidden max-md:bottom-[calc(max(0.5rem,env(safe-area-inset-bottom))+4.1rem)] max-md:left-2 max-md:right-2 max-md:top-auto max-md:max-h-[42dvh] max-md:w-auto ${stage ? "hidden" : `${open ? "" : "md:hidden"} ${sheet ? "" : "max-md:hidden"}`}`}
      aria-label={section === "lesson" ? "Lesson" : section === "screen" ? "Big screen" : `${bench.label} inspector`}
      data-inspector
      style={stagger(4, "14px", "0px")}
    >
      {phone && section === "model" && <PhoneView />}
      <div className="scroll-y min-h-0 flex-1">
        {section === "lesson" && <LessonSheet />}
        {section === "screen" && <ScreenSheet />}
        {section === "model" && ready && mode === "solid" && <SolidPanel />}
        {section === "model" && ready && mode === "surface" && <SurfacePanel />}
        {section === "model" && ready && mode === "field" && <FieldPanel />}
        {section === "model" && ready && mode === "matrix" && <MatrixPanel />}
        {section === "model" && ready && mode === "truss" && <TrussPanel />}
        {section === "model" && ready && mode === "shapes" && <ShapesPanel />}
        {!ready && <p className="px-4 py-5 text-ink-2">Starting the geometry engine…</p>}
      </div>
    </aside>
  );
}

// --------------------------------------------------------------------- view

const FACES: { view: Viewpoint; name: string; label: string; transform: string }[] = [
  { view: "top", name: "Top view", label: "Top", transform: "" },
  { view: "front", name: "Front view", label: "Front", transform: "rotateX(-90deg)" },
  { view: "right", name: "Right view", label: "Right", transform: "rotateZ(-90deg) rotateX(-90deg)" },
  { view: "back", name: "Back view", label: "Back", transform: "rotateZ(180deg) rotateX(-90deg)" },
  { view: "left", name: "Left view", label: "Left", transform: "rotateZ(90deg) rotateX(-90deg)" },
  { view: "bottom", name: "Bottom view", label: "Bottom", transform: "rotateX(180deg)" },
];

/** A cube that turns with the model. Click a face to look from that side; drag it to orbit. */
function ViewCube() {
  const cube = useRef<HTMLDivElement>(null);
  const axes = useRef<(HTMLSpanElement | null)[]>([]);
  const drag = useRef<{ x: number; y: number; moved: boolean } | null>(null);
  useEffect(
    () =>
      onHud(({ view: r }) => {
        // World to view is rows right, up, back. The page's y axis points down, so
        // y changes sign on the way in and on the way out.
        if (cube.current) cube.current.style.transform = `matrix3d(${r[0]},${-r[3]},${r[6]},0,${-r[1]},${r[4]},${-r[7]},0,${r[2]},${-r[5]},${r[8]},0,0,0,0,1)`;
        axes.current.forEach((el, i) => {
          if (!el) return;
          const x = r[i];
          const y = r[3 + i];
          const away = 1 - Math.min(1, Math.hypot(x, y) / 0.35);
          el.style.transform = `translate(-50%, -50%) translate(${(x * 50).toFixed(1)}px, ${(-y * 50).toFixed(1)}px)`;
          el.style.opacity = String(Math.max(0, 1 - away) * (r[6 + i] < -0.55 ? 0.4 : 1));
        });
      }),
    [],
  );
  return (
    <div
      className="cube-scene relative"
      role="group"
      aria-label="View direction"
      onPointerDown={(e) => {
        drag.current = { x: e.clientX, y: e.clientY, moved: false };
      }}
      onPointerMove={(e) => {
        const d = drag.current;
        if (!d) return;
        if (!d.moved && Math.hypot(e.clientX - d.x, e.clientY - d.y) < 4) return;
        if (!d.moved) e.currentTarget.setPointerCapture(e.pointerId);
        canvas()?.orbit((e.clientX - d.x) * 1.6, (e.clientY - d.y) * 1.6);
        drag.current = { x: e.clientX, y: e.clientY, moved: true };
      }}
      onPointerUp={() => {
        if (drag.current?.moved) canvas()?.release();
        // Let the click that follows a drag see that it was one.
        setTimeout(() => (drag.current = null));
      }}
      onPointerCancel={() => (drag.current = null)}
    >
      <div ref={cube} className="cube">
        {FACES.map((f) => (
          <button key={f.view} type="button" aria-label={f.name} data-testid={`view-${f.view}`} style={{ transform: `${f.transform} translateZ(26px)` }} onClick={() => !drag.current?.moved && canvas()?.lookFrom(f.view)}>
            {f.label}
          </button>
        ))}
      </div>
      {["x", "y", "z"].map((a, i) => (
        <span key={a} ref={(el) => void (axes.current[i] = el)} className="axis" aria-hidden="true">
          {a}
        </span>
      ))}
    </div>
  );
}

export function ViewControls() {
  const mode = useStore((s) => s.scene.mode);
  const style = useStore((s) => s.ui.style);
  const parallel = useStore((s) => s.ui.parallel);
  const inspector = useStore((s) => s.ui.inspector || s.ui.teach);
  const atlas = useStore((s) => s.ui.atlas);
  const styles = [
    { id: "glass", name: "Glass", about: "Refracting glass.", icon: <I.StyleGlass /> },
    { id: "clay", name: "Clay", about: "Opaque, for judging form.", icon: <I.StyleClay /> },
    { id: "xray", name: "X-ray", about: "Every edge, near and far.", icon: <I.StyleXray /> },
  ] as const;
  return (
    // The Atlas covers this corner.
    <div className={`pointer-events-none absolute bottom-3 z-10 flex flex-col items-end gap-1 max-md:hidden ${atlas ? "invisible" : ""}`} style={{ right: inspector ? "calc(var(--inspector) + 1.5rem)" : "0.75rem" }} data-tips>
      <div className="arrive pointer-events-auto" style={stagger(5, "0px", "14px")}>
        <ViewCube />
      </div>
      <div className="panel arrive pointer-events-auto flex items-center !rounded-[15px] p-1" role="group" aria-label="View" style={stagger(5, "0px", "14px")}>
        {(mode === "solid" || mode === "matrix" || mode === "shapes") && (
          <>
            {styles.map((s) => (
              <IconButton key={s.id} small tip="above" className="!h-[2.1rem] !w-[2.1rem] !rounded-[11px]" label={s.name} hint={s.about} pressed={style === s.id} data-testid={`style-${s.id}`} onClick={() => actions.setUI({ style: s.id })}>
                {s.icon}
              </IconButton>
            ))}
            <Divider />
          </>
        )}
        <IconButton
          small
          tip="above"
          className="!h-[2.1rem] !w-[2.1rem] !rounded-[11px]"
          label={parallel ? "Parallel projection" : "Perspective"}
          hint={parallel ? "Equal lengths look equal. Click for perspective." : "Click for parallel projection, where equal lengths look equal."}
          shortcut="5"
          data-testid="lens"
          onClick={() => actions.setUI({ parallel: !parallel })}
        >
          {parallel ? <I.Parallel /> : <I.Perspective />}
        </IconButton>
        <IconButton small tip="above" className="!h-[2.1rem] !w-[2.1rem] !rounded-[11px]" label="Zoom out" data-testid="zoom-out" onClick={() => canvas()?.zoom(1.3)}>
          <Minus size={16} strokeWidth={1.75} />
        </IconButton>
        <IconButton small tip="above" className="!h-[2.1rem] !w-[2.1rem] !rounded-[11px]" label="Zoom in" data-testid="zoom-in" onClick={() => canvas()?.zoom(1 / 1.3)}>
          <Plus size={16} strokeWidth={1.75} />
        </IconButton>
        <IconButton small tip="above" className="!h-[2.1rem] !w-[2.1rem] !rounded-[11px]" label="Frame the model" shortcut="F" data-testid="frame" onClick={() => emit("frame")}>
          <I.Frame />
        </IconButton>
      </div>
    </div>
  );
}

// ----------------------------------------------------------------- timeline

const PERIOD = 4 * Math.PI;

export function Timeline() {
  const scene = useStore((s) => s.scene);
  const playing = useStore((s) => s.ui.playing);
  const rate = useStore((s) => s.ui.rate);
  const ready = useStore((s) => s.ready);
  const inspector = useStore((s) => s.ui.inspector);
  const show = ready && usesTime(scene);
  const raf = useRef(0);

  useEffect(() => {
    if (!playing || !show) return;
    let last = performance.now();
    const step = (now: number) => {
      const dt = Math.min(0.05, (now - last) / 1000);
      last = now;
      const s = useStore.getState();
      actions.setTime((s.scene.t + dt * s.ui.rate) % PERIOD);
      raf.current = requestAnimationFrame(step);
    };
    raf.current = requestAnimationFrame(step);
    return () => cancelAnimationFrame(raf.current);
  }, [playing, show]);

  useEffect(() => {
    if (!show && playing) actions.setUI({ playing: false });
  }, [show, playing]);

  if (!show) return null;
  return (
    <div
      className="panel enter pointer-events-auto absolute bottom-3 z-20 flex w-[min(27rem,calc(100vw-1.5rem))] -translate-x-1/2 items-center gap-2 p-1.5 pr-3 max-[1500px]:bottom-[4.4rem] max-md:!left-1/2 max-md:bottom-[calc(var(--sheet,45dvh)+0.5rem)]"
      style={{ left: inspector ? "calc((100% - var(--inspector) - 0.75rem) / 2)" : "50%" }}
      role="group"
      aria-label="Time"
    >
      <button type="button" className="btn btn-primary !h-10 !w-10 shrink-0 !rounded-[12px] !p-0" aria-label={playing ? "Pause time" : "Play time"} data-testid="time-play" onClick={() => actions.setUI({ playing: !playing })}>
        {playing ? <Pause size={15} fill="currentColor" strokeWidth={1} /> : <Play size={15} fill="currentColor" strokeWidth={1.5} className="ml-0.5" />}
      </button>
      <span className="num w-[5.6em] shrink-0 whitespace-nowrap pl-1">
        <span className="math text-ink-2">t</span>{" "}
        <span className="font-semibold" data-testid="time-value">
          {fixed(scene.t)} s
        </span>
      </span>
      <Slider label="Time" testId="time" value={scene.t} min={0} max={PERIOD} step={0.01} onChange={(t) => actions.setTime(t)} />
      <button
        type="button"
        className="btn btn-quiet num !min-h-[2.2em] w-12 shrink-0 !px-0"
        aria-label={`Speed ${rate} times. Press to change.`}
        onClick={() => actions.setUI({ rate: rate === 1 ? 2 : rate === 2 ? 0.25 : rate === 0.25 ? 0.5 : 1 })}
      >
        {rate}
        {"×"}
      </button>
    </div>
  );
}

// ------------------------------------------------------------------- status

/** Pointer position and a scale bar, written straight to the page on every move. */
function Gauge() {
  const unit = useStore((s) => (s.scene.mode === "solid" ? s.scene.solid.unit : s.scene.mode === "truss" ? "m" : ""));
  const at = useRef<(HTMLSpanElement | null)[]>([]);
  const bar = useRef<HTMLSpanElement>(null);
  const size = useRef<HTMLSpanElement>(null);
  useEffect(
    () =>
      onHud((h) => {
        const [a, x, b, y] = at.current;
        if (a && b && x && y) {
          a.textContent = h.axes[0];
          b.textContent = h.axes[1];
          x.textContent = h.cursor ? num(h.cursor[0]) : "–";
          y.textContent = h.cursor ? num(h.cursor[1]) : "–";
        }
        // The longest round length that fits in 110 pixels.
        const raw = 110 * h.wpp;
        const pow = 10 ** Math.floor(Math.log10(raw));
        const len = ([5, 2, 1].find((m) => m * pow <= raw) ?? 1) * pow;
        if (bar.current) bar.current.style.width = `${(len / h.wpp).toFixed(1)}px`;
        if (size.current) size.current.textContent = `${short(len, 4)} ${unit}`.trim();
      }),
    [unit],
  );
  const cell = (i: number, className: string) => <span ref={(el) => void (at.current[i] = el)} className={className} />;
  return (
    <div className="num flex items-end gap-5 text-ink-2" aria-hidden="true">
      <span className="flex items-baseline gap-1.5">
        {cell(0, "math text-ink-3")}
        {cell(1, "w-[3.6em]")}
        {cell(2, "math text-ink-3")}
        {cell(3, "w-[3.6em]")}
      </span>
      <span className="flex flex-col items-center gap-0.5 pb-[3px]">
        <span ref={size} className="leading-none" />
        <span ref={bar} className="h-[5px] border border-t-0 border-ink-2" />
      </span>
    </div>
  );
}

export function Status() {
  const hint = useStore(hintFor);
  const notice = useStore((s) => s.ui.notice);
  return (
    <div className="pointer-events-none absolute bottom-4 left-4 z-10 w-[17.5rem] max-md:bottom-auto max-md:left-3 max-md:right-3 max-md:top-[12.2rem] max-md:w-auto">
      {notice && (
        <div key={notice.id} role="status" data-testid="notice" className={`panel panel-solid enter pointer-events-auto mb-3 !rounded-[14px] px-4 py-3 font-medium ${notice.tone === "warn" ? "!shadow-[inset_3px_0_0_var(--amber),var(--elev)]" : ""}`}>
          {notice.text}
        </div>
      )}
      <div className="arrive max-md:hidden" style={stagger(5, "0px", "14px")}>
        <p className="mb-2 text-ink-2 [text-wrap:pretty]" data-testid="hint">
          {hint}
        </p>
        <Gauge />
      </div>
    </div>
  );
}

/** On an empty table, a stroke draws itself and is straightened: the first thing to try. */
export function Demonstration() {
  const show = useStore((s) => s.ready && s.scene.mode === "solid" && !s.scene.solid.shape && DRAWING.has(s.ui.tool));
  const inspector = useStore((s) => s.ui.inspector);
  const [seen, setSeen] = useState(false);
  useEffect(() => {
    const host = document.querySelector('[data-testid="canvas-host"]');
    const stop = () => setSeen(true);
    host?.addEventListener("pointerdown", stop);
    return () => host?.removeEventListener("pointerdown", stop);
  }, []);
  if (!show || seen) return null;
  return (
    <svg className="demo pointer-events-none absolute top-1/2 z-[5] w-[15rem] -translate-x-1/2 -translate-y-1/2 max-md:!left-1/2 max-md:top-[38%]" style={{ left: inspector ? "calc((100% - var(--inspector) - 0.75rem) / 2)" : "50%" }} viewBox="0 0 240 180" aria-hidden="true">
      <path className="rough" pathLength={1} d="M42 36c40-7 96 4 158-3 3 34-5 72 1 112-46 6-108-5-160 2-4-40 6-70 0-113" />
      <path className="true" d="M40 35h160v110H40z" />
    </svg>
  );
}
