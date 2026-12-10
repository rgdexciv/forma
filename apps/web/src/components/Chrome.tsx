"use client";

import {
  ArrowDownToDot,
  ArrowUpFromLine,
  BookOpen,
  Boxes,
  ChevronDown,
  CircleDot,
  Eraser,
  Magnet,
  Moon,
  MousePointer2,
  PackageOpen,
  Pause,
  Pencil,
  Play,
  Plus,
  Presentation,
  Redo2,
  Rotate3d,
  Scan,
  Slice,
  Spline,
  Sun,
  Trash2,
  TrendingDown,
  Triangle,
  Undo2,
} from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { fixed } from "@/lib/format";
import { emit } from "@/store/bus";
import type { Mode } from "@/store/scene";
import { actions, useStore, usesTime, type Tool } from "@/store/store";
import { IconButton, Segmented, Slider, TextField, useDismiss } from "./ui";
import { FieldPanel, MatrixPanel, SurfacePanel, TrussPanel } from "./panels/Benches";
import { SolidPanel } from "./panels/SolidPanel";

const BENCHES: { value: Mode; label: string; blurb: string }[] = [
  { value: "solid", label: "Solid", blurb: "Sketch a shape, pull it into 3D, bind equations to it." },
  { value: "surface", label: "Surface", blurb: "Plot z = f(x, y) and roll a point downhill." },
  { value: "field", label: "Field", blurb: "Watch a vector field flow and measure its flux." },
  { value: "matrix", label: "Matrix", blurb: "See a 3 by 3 matrix bend space, with its eigenvectors." },
  { value: "truss", label: "Truss", blurb: "Build a truss and read the force in every member." },
];

// ------------------------------------------------------------------ top bar

function WorkspaceMenu() {
  const title = useStore((s) => s.scene.title);
  const id = useStore((s) => s.scene.id);
  const list = useStore((s) => s.workspaces);
  const [open, setOpen] = useState(false);
  const ref = useDismiss(open, () => setOpen(false));
  return (
    <div className="relative flex min-w-0 items-center max-md:flex-1" ref={ref}>
      <TextField value={title} label="Workspace name" testId="title" onCommit={(v) => actions.rename(v)} className="!bg-transparent font-medium md:!w-[11.5rem]" />
      <IconButton
        small
        below
        label="Workspaces"
        aria-expanded={open}
        onClick={() => {
          if (!open) void actions.refreshWorkspaces();
          setOpen(!open);
        }}
      >
        <ChevronDown size={16} />
      </IconButton>
      {open && (
        <div className="panel enter absolute left-0 top-[calc(100%+8px)] z-50 w-[19rem] p-1.5" role="menu" aria-label="Workspaces">
          <button
            type="button"
            role="menuitem"
            className="btn btn-quiet w-full !justify-start"
            data-testid="new-workspace"
            onClick={() => {
              actions.newWorkspace();
              setOpen(false);
            }}
          >
            <Plus size={16} />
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
                    className="btn btn-quiet min-w-0 flex-1 !justify-start"
                    onClick={() => {
                      void actions.openWorkspace(w.id);
                      setOpen(false);
                    }}
                  >
                    <span className="truncate">{w.title}</span>
                    <span className="ml-auto shrink-0 pl-2 text-[0.9em] font-normal text-ink-3">{new Date(w.updated).toLocaleDateString(undefined, { month: "short", day: "numeric" })}</span>
                  </button>
                  <IconButton small label={`Delete ${w.title}`} onClick={() => void actions.removeWorkspace(w.id)}>
                    <Trash2 size={15} />
                  </IconButton>
                </div>
              ))}
          </div>
          <p className="px-2.5 pb-1.5 pt-2 text-[0.9em] text-ink-3">Saved in this browser. Nothing leaves your device unless you share a link.</p>
        </div>
      )}
    </div>
  );
}

export function TopBar() {
  const mode = useStore((s) => s.scene.mode);
  const hist = useStore((s) => s.hist);
  const theme = useStore((s) => s.ui.theme);
  const atlas = useStore((s) => s.ui.atlas);
  const classroom = useStore((s) => s.ui.classroom);
  return (
    <header className="pointer-events-none absolute inset-x-0 top-0 z-30 flex flex-wrap items-start justify-between gap-2 p-3">
      <div className="panel pointer-events-auto flex items-center gap-1 py-1 pl-3.5 pr-1 max-md:w-full">
        <span className="mr-1 text-[1.12em] font-semibold tracking-[0.01em]">Forma</span>
        <WorkspaceMenu />
      </div>

      <nav className="panel pointer-events-auto hidden p-1 md:block" aria-label="Benches">
        <Segmented label="Bench" value={mode} options={BENCHES} onChange={(m) => actions.setMode(m)} />
      </nav>
      <select
        aria-label="Bench"
        className="panel pointer-events-auto min-h-[2.75rem] px-3 font-medium md:hidden"
        value={mode}
        onChange={(e) => actions.setMode(e.target.value as Mode)}
      >
        {BENCHES.map((b) => (
          <option key={b.value} value={b.value}>
            {b.label}
          </option>
        ))}
      </select>

      <div className="panel pointer-events-auto flex items-center p-1">
        <IconButton below label={hist.undoLabel ? `Undo: ${hist.undoLabel}` : "Undo"} shortcut="Ctrl Z" disabled={!hist.canUndo} data-testid="undo" onClick={() => actions.undo()}>
          <Undo2 size={18} />
        </IconButton>
        <IconButton below label={hist.redoLabel ? `Redo: ${hist.redoLabel}` : "Redo"} shortcut="Ctrl Y" disabled={!hist.canRedo} data-testid="redo" onClick={() => actions.redo()}>
          <Redo2 size={18} />
        </IconButton>
        <span className="mx-1 h-6 w-px bg-rule" />
        <IconButton below label={theme === "dark" ? "Light canvas" : "Dark canvas"} data-testid="theme" onClick={() => actions.setTheme(theme === "dark" ? "light" : "dark")}>
          {theme === "dark" ? <Sun size={18} /> : <Moon size={18} />}
        </IconButton>
        <IconButton below label="Math Atlas" shortcut="A" pressed={atlas} data-testid="atlas-open" onClick={() => actions.setUI({ atlas: !atlas, classroom: false })}>
          <BookOpen size={18} />
        </IconButton>
        <IconButton below label="Classroom" pressed={classroom} data-testid="classroom-open" onClick={() => actions.setUI({ classroom: !classroom, atlas: false })}>
          <Presentation size={18} />
        </IconButton>
      </div>
    </header>
  );
}

// --------------------------------------------------------------------- dock

function ToolButton({ tool, label, shortcut, children }: { tool: Tool; label: string; shortcut?: string; children: React.ReactNode }) {
  const current = useStore((s) => s.ui.tool);
  return (
    <IconButton label={label} shortcut={shortcut} pressed={current === tool} data-testid={`tool-${tool}`} onClick={() => actions.setTool(tool)}>
      {children}
    </IconButton>
  );
}

const Rule = () => <span className="mx-auto my-1 h-px w-6 shrink-0 bg-rule max-md:mx-1 max-md:my-auto max-md:h-6 max-md:w-px" />;

export function ToolDock() {
  const mode = useStore((s) => s.scene.mode);
  const view = useStore((s) => s.scene.solid.view);
  const hasSolid = useStore((s) => s.metrics.solid);
  const hasShape = useStore((s) => !!s.scene.solid.shape);
  const snap = useStore((s) => s.ui.snap);
  const study = (v: "slice" | "unfold" | "cubes" | "optimize", label: string, icon: React.ReactNode) => (
    <IconButton label={hasSolid ? label : `${label} (pull the shape into a solid first)`} pressed={view === v} disabled={!hasSolid} data-testid={`study-${v}`} onClick={() => actions.setSolidView(v)}>
      {icon}
    </IconButton>
  );
  return (
    <aside
      className="panel pointer-events-auto absolute left-3 top-1/2 z-20 flex -translate-y-1/2 flex-col p-1 max-md:right-3 max-md:top-[7.6rem] max-md:translate-y-0 max-md:flex-row max-md:overflow-x-auto"
      aria-label="Tools"
    >
      {mode === "solid" && (
        <>
          <ToolButton tool="sketch" label="Sketch a shape" shortcut="S">
            <Pencil size={19} />
          </ToolButton>
          <ToolButton tool="select" label="Select and reshape" shortcut="V">
            <MousePointer2 size={19} />
          </ToolButton>
          <ToolButton tool="pull" label="Pull into 3D" shortcut="P">
            <ArrowUpFromLine size={19} />
          </ToolButton>
          <Rule />
          {study("cubes", "Fill with unit cubes", <Boxes size={19} />)}
          {study("unfold", "Unfold into a net", <PackageOpen size={19} />)}
          {study("slice", "Slice with a plane", <Slice size={19} />)}
          {study("optimize", "Least surface area", <TrendingDown size={19} />)}
          <Rule />
        </>
      )}
      {mode === "truss" && (
        <>
          <ToolButton tool="select" label="Move joints" shortcut="V">
            <MousePointer2 size={19} />
          </ToolButton>
          <ToolButton tool="node" label="Add a joint" shortcut="J">
            <CircleDot size={19} />
          </ToolButton>
          <ToolButton tool="member" label="Join two joints with a member" shortcut="M">
            <Spline size={19} />
          </ToolButton>
          <ToolButton tool="support" label="Support: pin, roller, none" shortcut="U">
            <Triangle size={19} />
          </ToolButton>
          <ToolButton tool="load" label="Add or remove a load" shortcut="L">
            <ArrowDownToDot size={19} />
          </ToolButton>
          <ToolButton tool="erase" label="Erase a joint or member" shortcut="E">
            <Eraser size={19} />
          </ToolButton>
          <Rule />
        </>
      )}
      {(mode === "surface" || mode === "field" || mode === "matrix") && (
        <ToolButton tool="select" label={mode === "surface" ? "Place the start point" : "Select"} shortcut="V">
          <MousePointer2 size={19} />
        </ToolButton>
      )}
      <ToolButton tool="orbit" label="Orbit the view" shortcut="O">
        <Rotate3d size={19} />
      </ToolButton>
      <IconButton label="Frame the model" shortcut="F" data-testid="frame" onClick={() => emit("frame")}>
        <Scan size={19} />
      </IconButton>
      {(mode === "solid" || mode === "truss") && (
        <IconButton label={snap ? "Snap to grid: on" : "Snap to grid: off"} pressed={snap} data-testid="snap" onClick={() => actions.setUI({ snap: !snap })}>
          <Magnet size={19} />
        </IconButton>
      )}
      {mode === "solid" && hasShape && (
        <IconButton label="Clear the drawing" data-testid="clear" onClick={() => actions.clearSolid()}>
          <Trash2 size={19} />
        </IconButton>
      )}
    </aside>
  );
}

// ---------------------------------------------------------------- inspector

export function Inspector() {
  const mode = useStore((s) => s.scene.mode);
  const ready = useStore((s) => s.ready);
  const present = useStore((s) => s.ui.present);
  const bench = BENCHES.find((b) => b.value === mode)!;
  return (
    <aside
      className={`panel pointer-events-auto absolute right-3 top-[4.6rem] z-20 flex max-h-[calc(100dvh-5.4rem)] flex-col overflow-hidden max-md:bottom-3 max-md:left-3 max-md:top-auto max-md:max-h-[46dvh] ${present ? "w-[27rem]" : "w-[22.5rem]"} max-md:w-auto`}
      aria-label={`${bench.label} inspector`}
      data-inspector
    >
      <div className="border-b border-rule px-4 py-3">
        <h2 className="font-semibold">{bench.label}</h2>
        <p className="text-[0.93em] text-ink-2">{bench.blurb}</p>
      </div>
      <div className="scroll-y min-h-0 flex-1">
        {ready && mode === "solid" && <SolidPanel />}
        {ready && mode === "surface" && <SurfacePanel />}
        {ready && mode === "field" && <FieldPanel />}
        {ready && mode === "matrix" && <MatrixPanel />}
        {ready && mode === "truss" && <TrussPanel />}
        {!ready && <p className="px-4 py-5 text-ink-2">Loading the geometry engine.</p>}
      </div>
    </aside>
  );
}

// ----------------------------------------------------------------- timeline

const PERIOD = 4 * Math.PI;

export function Timeline() {
  const scene = useStore((s) => s.scene);
  const playing = useStore((s) => s.ui.playing);
  const ready = useStore((s) => s.ready);
  const show = ready && usesTime(scene);
  const raf = useRef(0);

  useEffect(() => {
    if (!playing || !show) return;
    let last = performance.now();
    const step = (now: number) => {
      const dt = Math.min(0.05, (now - last) / 1000);
      last = now;
      const t = (useStore.getState().scene.t + dt) % PERIOD;
      actions.setTime(t);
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
    <div className="panel enter pointer-events-auto absolute bottom-3 left-1/2 z-20 flex w-[min(30rem,calc(100vw-27rem))] min-w-[17rem] -translate-x-1/2 items-center gap-2.5 py-1 pl-1 pr-4" role="group" aria-label="Time">
      <IconButton label={playing ? "Pause time" : "Play time"} pressed={playing} data-testid="time-play" onClick={() => actions.setUI({ playing: !playing })}>
        {playing ? <Pause size={18} /> : <Play size={18} />}
      </IconButton>
      <span className="math">t</span>
      <Slider label="Time" testId="time" value={scene.t} min={0} max={PERIOD} step={0.01} onChange={(t) => actions.setTime(t)} />
      <span className="num w-[3.6em] text-right" data-testid="time-value">
        {fixed(scene.t)} s
      </span>
    </div>
  );
}

// ---------------------------------------------------------- hints and toast

export function Hint() {
  const mode = useStore((s) => s.scene.mode);
  const tool = useStore((s) => s.ui.tool);
  const armed = useStore((s) => s.ui.armed);
  const hasShape = useStore((s) => !!s.scene.solid.shape);
  const hasSolid = useStore((s) => s.metrics.solid);
  const notice = useStore((s) => s.ui.notice);
  let text = "";
  if (armed) text = `Click an edge or a face of the model to bind ${armed.name}. Esc cancels.`;
  else if (mode === "solid") {
    if (tool === "sketch") text = "Draw a closed shape on the grid. Rough is fine: it will be straightened and snapped.";
    else if (tool === "pull") text = hasSolid ? "Drag the square handle to change the height." : hasShape ? "Drag the shape upward to give it height." : "Draw a shape first.";
    else if (tool === "select") text = "Drag a handle, or type into a dimension. Hold Alt to move without snapping.";
    else text = "Drag to orbit. Scroll to zoom. Shift-drag to pan.";
  } else if (mode === "truss") {
    const map: Partial<Record<Tool, string>> = {
      select: "Drag a joint and watch the forces change.",
      node: "Click the grid to add a joint.",
      member: "Click one joint, then another, to join them.",
      support: "Click a joint to cycle its support: pin, roller, none.",
      load: "Click a joint to add or remove a load.",
      erase: "Click a joint or a member label to remove it.",
    };
    text = map[tool] ?? "Drag to orbit. Scroll to zoom.";
  } else if (mode === "surface") text = "Click the surface to place the start point. Drag to orbit.";
  else text = "Drag to orbit. Scroll to zoom. Shift-drag to pan.";

  return (
    <div className="pointer-events-none absolute bottom-3 left-3 z-10 max-w-[min(26rem,calc(100vw-26rem))] max-md:hidden">
      {notice && (
        <div key={notice.id} role="status" data-testid="notice" className={`panel enter pointer-events-auto mb-2 px-3.5 py-2.5 ${notice.tone === "warn" ? "!bg-amber-wash" : ""}`}>
          {notice.text}
        </div>
      )}
      <p className="px-1 text-[0.93em] text-ink-2" data-testid="hint">
        {text}
      </p>
    </div>
  );
}
