"use client";

// The shape library: every named shape, by family, one search away. Picking a
// shape opens it on the Shapes bench and closes the library.

import { Search } from "lucide-react";
import { useMemo, useState } from "react";
import { actions, getCore, useStore } from "@/store/store";
import { shapeTitle, type ShapeKind, type ShapeSpec } from "@/wasm/forma";
import { Drawer } from "./Drawers";

const KIND: Record<ShapeKind, string> = { flat: "2D", space: "3D", hyper: "4D+" };
const TIERS = ["Basic", "Intermediate", "Advanced"];

function Card({ s, current, family }: { s: ShapeSpec; current: boolean; family?: boolean }) {
  return (
    <li>
      <button
        type="button"
        aria-pressed={current}
        data-testid={`library-${s.id}`}
        onClick={() => actions.loadShape(s.id)}
        className="flex min-h-[3.1em] w-full cursor-pointer items-center justify-between gap-2 rounded-[12px] px-3 py-1.5 text-left transition-colors duration-150 hover:bg-well aria-pressed:bg-well aria-pressed:shadow-[inset_0_0_0_1px_var(--rule-strong)]"
      >
        <span className="min-w-0">
          <span className="block truncate font-medium">{shapeTitle(s.name)}</span>
          {family ? <span className="block truncate text-ink-3">{s.family}</span> : s.aka[0] && !/^J\d+$/.test(s.aka[0]) ? <span className="block truncate text-ink-3">{s.aka[0]}</span> : null}
        </span>
        <span className="num shrink-0 rounded-[6px] bg-well px-1.5 py-0.5 text-[0.82em] text-ink-3">{KIND[s.kind]}</span>
      </button>
    </li>
  );
}

export function ShapeLibrary() {
  const core = getCore();
  const catalog = useMemo(() => core.shapes(), [core]);
  const current = useStore((s) => (s.scene.mode === "shapes" ? s.scene.shapes.id : ""));
  const [query, setQuery] = useState("");
  const [family, setFamily] = useState(() => (current ? (core.shape(current)?.family ?? "") : ""));
  const byId = useMemo(() => new Map(catalog.shapes.map((s) => [s.id, s])), [catalog]);
  const counts = useMemo(() => {
    const m = new Map<string, number>();
    for (const s of catalog.shapes) for (const f of [s.family, ...s.also]) m.set(f, (m.get(f) ?? 0) + 1);
    return m;
  }, [catalog]);
  const searching = query.trim() !== "";
  const hits = useMemo(() => core.shapeSearch(query, searching ? "" : family).map((id) => byId.get(id)!).filter(Boolean), [core, query, family, searching, byId]);
  // Without a query, a family shows its own shapes first, then those it shares with others.
  const listed = useMemo(() => (searching || !family ? hits : [...hits.filter((s) => s.family === family), ...hits.filter((s) => s.family !== family)]), [hits, family, searching]);

  return (
    <Drawer wide title="Shape library" testId="library" onClose={() => actions.setUI({ library: false })}>
      <div className="border-b border-rule px-5 pb-4">
        <label className="relative block">
          <Search size={17} strokeWidth={1.75} className="pointer-events-none absolute left-3.5 top-1/2 -translate-y-1/2 text-ink-3" />
          <input
            type="search"
            aria-label="Search shapes"
            data-testid="library-search"
            placeholder={`Search ${catalog.shapes.length} shapes by name`}
            className="field !min-h-[2.9em] !rounded-[12px] !pl-10 !text-[1.05em]"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            onKeyDown={(e) => {
              if (e.key !== "Escape") e.stopPropagation();
              if (e.key === "Enter" && listed[0]) actions.loadShape(listed[0].id);
            }}
          />
        </label>
      </div>
      <div className="grid min-h-0 flex-1 md:grid-cols-[16.5rem_1fr]">
        <nav className={`scroll-y min-h-0 p-2 md:border-r md:border-rule ${searching ? "max-md:hidden" : ""}`} aria-label="Families">
          <button
            type="button"
            aria-pressed={family === "" && !searching}
            onClick={() => {
              setFamily("");
              setQuery("");
            }}
            className="flex w-full cursor-pointer items-baseline justify-between rounded-[10px] px-3 py-1.5 text-left font-medium hover:bg-well aria-pressed:bg-well"
          >
            Every shape
            <span className="num text-ink-3">{catalog.shapes.length}</span>
          </button>
          {TIERS.map((tier) => (
            <div key={tier} className="mt-2">
              <div className="px-3 pb-0.5 pt-1.5 text-[0.85em] font-medium uppercase tracking-[0.06em] text-ink-3">{tier}</div>
              {catalog.families
                .filter((f) => f.tier === tier && counts.has(f.name))
                .map((f) => (
                  <button
                    key={f.name}
                    type="button"
                    aria-pressed={family === f.name && !searching}
                    data-testid={`family-${f.name}`}
                    onClick={() => {
                      setFamily(f.name);
                      setQuery("");
                    }}
                    className="flex w-full cursor-pointer items-baseline justify-between gap-2 rounded-[10px] px-3 py-1.5 text-left hover:bg-well aria-pressed:bg-well aria-pressed:font-medium"
                  >
                    <span className="truncate">{f.name}</span>
                    <span className="num shrink-0 text-ink-3">{counts.get(f.name)}</span>
                  </button>
                ))}
            </div>
          ))}
        </nav>
        <div className="scroll-y min-h-0 p-2" data-testid="library-results">
          {listed.length === 0 ? (
            <p className="px-3 py-6 text-ink-2">
              Nothing is called {"“"}
              {query}
              {"”"}. Try part of a name, such as {"“"}gon{"”"}, {"“"}truncated{"”"} or {"“"}spiral{"”"}.
            </p>
          ) : (
            <ul className="grid gap-0.5 sm:grid-cols-2">
              {listed.map((s) => (
                <Card key={s.id} s={s} current={s.id === current} family={searching || !family} />
              ))}
            </ul>
          )}
        </div>
      </div>
    </Drawer>
  );
}
