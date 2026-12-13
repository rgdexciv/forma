"use client";

// The workspace on a phone. A bar under the thumb switches what the sheet above
// it holds: the model's panel, the lesson, or the big screen. The view controls,
// which a wide screen keeps beside the view cube, ride at the top of the model's
// sheet.

import { Box, ListOrdered, MonitorUp, Shapes } from "lucide-react";
import { useEffect, useState } from "react";
import { canvas, emit, type Viewpoint } from "@/store/bus";
import { actions, useStore, type UI } from "@/store/store";
import * as I from "./icons";
import { about, leave } from "./Presenting";
import { LessonSteps } from "./Teach";
import { IconButton, Toggle } from "./ui";

/** True on a screen narrow enough for the phone layout. */
export function usePhone(): boolean {
  const [phone, setPhone] = useState(false);
  useEffect(() => {
    const q = window.matchMedia("(max-width: 767px)");
    const on = () => setPhone(q.matches);
    on();
    q.addEventListener("change", on);
    return () => q.removeEventListener("change", on);
  }, []);
  return phone;
}

type Tab = UI["phoneTab"];

/** The bar under the thumb. Pressing the section on show folds its sheet away, to see the whole model. */
export function PhoneTabs() {
  const tab = useStore((s) => s.ui.phoneTab);
  const sheet = useStore((s) => s.ui.sheet);
  const library = useStore((s) => s.ui.library);
  const live = useStore((s) => s.ui.presenting.status === "live");
  const steps = useStore((s) => s.scene.lesson.steps.length);
  const at = useStore((s) => s.scene.lesson.at);
  const open = (t: Tab) => actions.setUI(t === tab && sheet && !library ? { sheet: false } : { phoneTab: t, sheet: true, library: false, atlas: false });
  const items = [
    { id: "model", label: "Model", icon: <Box size={20} strokeWidth={1.6} />, on: !library && sheet && tab === "model", press: () => open("model"), mark: null },
    { id: "library", label: "Library", icon: <Shapes size={20} strokeWidth={1.6} />, on: library, press: () => actions.setUI({ library: !library, atlas: false }), mark: null },
    { id: "lesson", label: "Lesson", icon: <ListOrdered size={20} strokeWidth={1.6} />, on: !library && sheet && tab === "lesson", press: () => open("lesson"), mark: steps > 0 ? `${Math.max(at + 1, 0)}/${steps}` : null },
    { id: "screen", label: "Screen", icon: <MonitorUp size={20} strokeWidth={1.6} />, on: !library && sheet && tab === "screen", press: () => open("screen"), mark: live ? "" : null },
  ];
  return (
    <nav className="panel pointer-events-auto absolute inset-x-2 bottom-[max(0.5rem,env(safe-area-inset-bottom))] z-[45] grid grid-cols-4 gap-0.5 p-1 md:hidden" aria-label="Sections" data-tabbar>
      {items.map((i) => (
        <button
          key={i.id}
          type="button"
          aria-pressed={i.on}
          data-testid={`tab-${i.id}`}
          className="relative flex h-[3.25rem] cursor-pointer flex-col items-center justify-center gap-0.5 rounded-[12px] text-[0.8rem] font-medium text-ink-3 transition-colors duration-150 active:scale-[0.97] aria-pressed:bg-well aria-pressed:text-ink"
          onClick={i.press}
        >
          {i.icon}
          <span>{i.label}</span>
          {i.mark === "" && <span className="absolute left-[calc(50%+0.55rem)] top-1.5 h-2 w-2 rounded-full bg-[var(--tension)]" aria-label="Live" />}
          {i.mark && <span className="num absolute left-[calc(50%+0.85rem)] top-1 rounded-full bg-ink px-1.5 text-[0.68rem] leading-[1.35] text-paper">{i.mark}</span>}
        </button>
      ))}
    </nav>
  );
}

const VIEWS: { id: Viewpoint; label: string }[] = [
  { id: "iso", label: "3D" },
  { id: "top", label: "Top" },
  { id: "front", label: "Front" },
  { id: "right", label: "Side" },
  { id: "bottom", label: "Bottom" },
];

/** Where to look from, and how the model is drawn: one row that scrolls sideways. */
export function PhoneView() {
  const mode = useStore((s) => s.scene.mode);
  const style = useStore((s) => s.ui.style);
  const parallel = useStore((s) => s.ui.parallel);
  const styles = [
    { id: "glass", name: "Glass", icon: <I.StyleGlass /> },
    { id: "clay", name: "Clay", icon: <I.StyleClay /> },
    { id: "xray", name: "X-ray", icon: <I.StyleXray /> },
  ] as const;
  return (
    <div className="flex items-center gap-0.5 overflow-x-auto border-b border-rule px-2 py-1.5 [scrollbar-width:none]" role="group" aria-label="View" data-testid="phone-view">
      {VIEWS.map((v) => (
        <button key={v.id} type="button" className="btn btn-quiet !min-h-9 shrink-0 !px-2.5" data-testid={`phone-view-${v.id}`} onClick={() => canvas()?.lookFrom(v.id)}>
          {v.label}
        </button>
      ))}
      <IconButton small tip="above" className="shrink-0" label="Frame the model" onClick={() => emit("frame")}>
        <I.Frame />
      </IconButton>
      <span className="mx-1 h-5 w-px shrink-0 bg-rule" aria-hidden="true" />
      {(mode === "solid" || mode === "matrix" || mode === "shapes") &&
        styles.map((s) => (
          <IconButton key={s.id} small tip="above" className="shrink-0" label={s.name} pressed={style === s.id} onClick={() => actions.setUI({ style: s.id })}>
            {s.icon}
          </IconButton>
        ))}
      <IconButton small tip="above" className="shrink-0" label={parallel ? "Parallel projection" : "Perspective"} onClick={() => actions.setUI({ parallel: !parallel })}>
        {parallel ? <I.Parallel /> : <I.Perspective />}
      </IconButton>
    </div>
  );
}

export function LessonSheet() {
  const steps = useStore((s) => s.scene.lesson.steps.length);
  const at = useStore((s) => s.scene.lesson.at);
  const hide = useStore((s) => s.ui.hideAnswers);
  return (
    <div className="px-4 py-3" data-testid="lesson-sheet">
      <h2 className="mb-2 text-[1.15em] font-semibold tracking-[-0.01em]">{steps ? `Lesson: step ${Math.max(at + 1, 0)} of ${steps}` : "Lesson"}</h2>
      <LessonSteps />
      <div className="mt-2 border-t border-rule pt-1">
        <Toggle checked={hide} label="Hide values until revealed" testId="phone-hide" onChange={(v) => actions.setHideAnswers(v)} />
      </div>
    </div>
  );
}

/** The big screen, from the presenting device: where the link stands, and what the class sees. */
export function ScreenSheet() {
  const p = useStore((s) => s.ui.presenting);
  const hide = useStore((s) => s.ui.hideAnswers);
  if (p.status === "off")
    return (
      <div className="px-4 py-3" data-testid="screen-sheet">
        <h2 className="mb-1.5 text-[1.15em] font-semibold tracking-[-0.01em]">Present on a big screen</h2>
        <ol className="list-decimal space-y-1 pl-5 text-ink-2 [text-wrap:pretty]">
          <li>Open Forma on the big screen.</li>
          <li>Press Teach there, then &ldquo;Show a code for the phone&rdquo;.</li>
          <li>Scan the code with this device&apos;s camera.</li>
        </ol>
        <p className="mt-2 text-ink-2 [text-wrap:pretty]">The big screen then shows whatever this device shows. Nothing is stored anywhere.</p>
      </div>
    );
  const over = p.status === "closed" || p.status === "error";
  const tone = p.status === "live" ? "bg-[var(--tension)]" : over ? "bg-[var(--compression)]" : "bg-[var(--amber)]";
  const { head, body } = about(p);
  return (
    <div className="px-4 py-3" data-testid="screen-sheet">
      <h2 className="flex items-center gap-2 text-[1.15em] font-semibold tracking-[-0.01em]">
        <span className={`h-2.5 w-2.5 shrink-0 rounded-full ${tone}`} aria-hidden="true" />
        {head}
      </h2>
      <p className="mt-1 text-ink-2 [text-wrap:pretty]">{body}</p>
      {!over && (
        <div className="mt-2 border-t border-rule pt-1">
          <Toggle checked={hide} label="Hide values from the class" testId="screen-hide" onChange={(v) => actions.setHideAnswers(v)} />
        </div>
      )}
      <button type="button" className="btn mt-2 w-full" data-testid="screen-stop" onClick={leave}>
        {over ? "Dismiss" : "Stop presenting"}
      </button>
    </div>
  );
}
