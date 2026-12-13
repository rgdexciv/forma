"use client";

import { ArrowLeft, Check, Search, X } from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import { actions, getCore } from "@/store/store";
import type { AtlasEntry } from "@/wasm/forma";
import { BENCHES } from "./toolset";
import { Formula } from "./Typeset";
import { IconButton, Segmented } from "./ui";

export function Drawer({ title, onClose, children, testId, wide }: { title: string; onClose: () => void; children: React.ReactNode; testId: string; wide?: boolean }) {
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const key = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    window.addEventListener("keydown", key);
    ref.current?.querySelector<HTMLElement>("input, button")?.focus();
    return () => window.removeEventListener("keydown", key);
  }, [onClose]);
  return (
    <div
      ref={ref}
      role="dialog"
      aria-label={title}
      data-testid={testId}
      // On a phone a drawer fills the screen down to the tab bar.
      className={`panel panel-solid enter-right pointer-events-auto absolute bottom-3 right-3 top-[4.75rem] z-40 flex flex-col overflow-hidden max-md:bottom-[calc(max(0.5rem,env(safe-area-inset-bottom))+4.1rem)] max-md:left-2 max-md:right-2 max-md:top-2 max-md:!w-auto ${wide ? "w-[min(54rem,calc(100vw-1.5rem))]" : "w-[min(var(--inspector),calc(100vw-1.5rem))]"}`}
    >
      <div className="flex items-center justify-between py-2.5 pl-5 pr-2.5">
        <h2 className="text-[1.45em] font-semibold tracking-[-0.015em]">{title}</h2>
        <IconButton small tip="below end" label="Close" onClick={onClose}>
          <X size={17} strokeWidth={2} />
        </IconButton>
      </div>
      {children}
    </div>
  );
}

// -------------------------------------------------------------------- atlas

const LEVELS = [
  { value: "", label: "All" },
  { value: "school", label: "School" },
  { value: "college", label: "College" },
  { value: "pro", label: "Professional" },
];

const sentence = (s: string) => s.charAt(0).toUpperCase() + s.slice(1);

export function AtlasDrawer() {
  const core = getCore();
  const [query, setQuery] = useState("");
  const [level, setLevel] = useState("");
  const [subject, setSubject] = useState("");
  const [open, setOpen] = useState<string | null>(null);
  const all = useMemo(() => core.atlas(), [core]);
  const byId = useMemo(() => new Map(all.map((e) => [e.id, e])), [all]);
  const subjects = useMemo(() => [...new Set(all.map((e) => e.subject))], [all]);
  const hits = useMemo(() => core.atlasSearch(query, level, subject).map((id) => byId.get(id)!).filter(Boolean), [core, query, level, subject, byId]);
  const shown = open ? byId.get(open) : undefined;

  return (
    <Drawer wide title="Math Atlas" testId="atlas" onClose={() => actions.setUI({ atlas: false })}>
      <div className="flex flex-wrap items-center gap-2 border-b border-rule px-5 pb-4">
        <label className="relative block min-w-[15rem] flex-1">
          <Search size={17} strokeWidth={1.75} className="pointer-events-none absolute left-3.5 top-1/2 -translate-y-1/2 text-ink-3" />
          <input
            type="search"
            aria-label="Search formulas"
            data-testid="atlas-search"
            placeholder="Search by name, symbol, or a question"
            className="field !min-h-[2.9em] !rounded-[12px] !pl-10 !text-[1.05em]"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            onKeyDown={(e) => e.key !== "Escape" && e.stopPropagation()}
          />
        </label>
        <div className="flex flex-wrap items-center gap-2">
          <Segmented label="Level" value={level} options={LEVELS} onChange={setLevel} />
          <select aria-label="Subject" data-testid="atlas-subject" className="field !min-h-[2.9em] !w-auto min-w-0 flex-1 !rounded-[12px]" value={subject} onChange={(e) => setSubject(e.target.value)}>
            <option value="">All subjects</option>
            {subjects.map((s) => (
              <option key={s} value={s}>
                {sentence(s)}
              </option>
            ))}
          </select>
        </div>
      </div>
      <div className="grid min-h-0 flex-1 md:grid-cols-[19rem_1fr]">
      <div className={`scroll-y min-h-0 p-2 md:border-r md:border-rule ${shown ? "max-md:hidden" : ""}`} data-testid="atlas-results">
        {hits.length === 0 && (
          <p className="px-3 py-6 text-ink-2">
            Nothing matches {"“"}
            {query}
            {"”"}. Try a plainer word, such as {"“"}volume{"”"}, {"“"}slope{"”"} or {"“"}bridge{"”"}.
          </p>
        )}
        <ul>
          {hits.map((e) => (
            <li key={e.id} data-testid={`atlas-${e.id}`}>
              <button
                type="button"
                aria-pressed={open === e.id}
                onClick={() => setOpen(e.id)}
                className="block w-full cursor-pointer rounded-[12px] px-3 py-2.5 text-left transition-colors duration-150 hover:bg-well aria-pressed:bg-well aria-pressed:shadow-[inset_0_0_0_1px_var(--rule-strong)]"
              >
                <span className="block truncate text-[1.28em] leading-snug">
                  <Formula text={e.formula} />
                </span>
                <span className="mt-0.5 flex items-baseline justify-between gap-3">
                  <span className="truncate font-medium">{e.title}</span>
                  <span className="shrink-0 text-ink-3">{sentence(e.subject)}</span>
                </span>
              </button>
            </li>
          ))}
        </ul>
      </div>
      {shown ? (
        <AtlasDetail key={shown.id} entry={shown} onBack={() => setOpen(null)} />
      ) : (
        <div className="grid place-items-center p-8 text-center text-ink-2 max-md:hidden">
          <p className="max-w-[19rem] text-[1.08em] [text-wrap:balance]">Pick a formula to see what it means, when it holds, and the model that shows it.</p>
        </div>
      )}
      </div>
    </Drawer>
  );
}

function AtlasDetail({ entry: e, onBack }: { entry: AtlasEntry; onBack: () => void }) {
  const bench = BENCHES.find((b) => b.value === e.model.mode)!;
  return (
    <div className="flex min-h-0 flex-col" data-testid="atlas-detail">
      <div className="scroll-y min-h-0 flex-1 px-6 py-5">
        <button type="button" className="btn btn-quiet -ml-3 mb-2 md:!hidden" onClick={onBack}>
          <ArrowLeft size={16} strokeWidth={2} />
          All formulas
        </button>
        <div className="enter">
          <h3 className="text-[1.15em] font-semibold">{e.title}</h3>
          <p className={`my-5 overflow-x-auto leading-tight ${e.formula.length > 40 ? "text-[1.6em]" : e.formula.length > 24 ? "text-[2em]" : "text-[2.7em]"}`}>
            <Formula text={e.formula} />
          </p>
          <p className="max-w-[60ch] text-[1.08em] leading-relaxed [text-wrap:pretty]">{e.summary}</p>
          <table className="mt-5 w-full">
            <caption className="pb-1.5 text-left font-semibold">Variables</caption>
            <tbody>
              {e.variables.map((v) => (
                <tr key={v.symbol} className="border-t border-rule">
                  <td className="math w-[5.5em] py-1.5 pr-2 align-top">{v.symbol}</td>
                  <td className="py-1.5 pr-2 text-ink-2">{v.name}</td>
                  <td className="py-1.5 text-right text-ink-3">{v.unit}</td>
                </tr>
              ))}
            </tbody>
          </table>
          <h4 className="mb-1.5 mt-5 font-semibold">Holds when</h4>
          <ul className="space-y-1 text-ink-2">
            {e.assumptions.map((a) => (
              <li key={a} className="flex gap-2">
                <Check size={14} strokeWidth={2.25} className="mt-[3px] shrink-0 text-ink-3" />
                {a}
              </li>
            ))}
          </ul>
          <h4 className="mb-1.5 mt-5 font-semibold">Worked steps</h4>
          <ol className="list-decimal space-y-1.5 pl-5 text-ink-2 marker:text-ink-3">
            {e.steps.map((s) => (
              <li key={s} className="pl-1">
                {s}
              </li>
            ))}
          </ol>
        </div>
      </div>
      <div className="border-t border-rule p-4">
        <button type="button" className="btn btn-primary w-full !min-h-[3em] !rounded-[12px] !text-[1.05em] [--facet:var(--amber)]" data-testid={`atlas-load-${e.id}`} onClick={() => actions.loadAtlas(e)}>
          {bench.icon}
          Open on the {bench.label} bench
        </button>
      </div>
    </div>
  );
}
