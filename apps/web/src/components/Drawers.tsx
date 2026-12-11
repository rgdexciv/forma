"use client";

import { ArrowLeft, Check, Copy, Search, X } from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import { fixed } from "@/lib/format";
import { supabaseConfigured } from "@/store/room";
import { actions, getCore, useStore } from "@/store/store";
import type { AtlasEntry } from "@/wasm/forma";
import { BENCHES } from "./toolset";
import { Formula } from "./Typeset";
import { IconButton, Section, Segmented, Toggle } from "./ui";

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
      className={`panel panel-solid enter-right pointer-events-auto absolute bottom-3 right-3 top-[4.75rem] z-40 flex flex-col overflow-hidden ${wide ? "w-[min(54rem,calc(100vw-1.5rem))]" : "w-[min(var(--inspector),calc(100vw-1.5rem))]"}`}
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

// ---------------------------------------------------------------- classroom

function CopyLink({ link }: { link: string }) {
  const [done, setDone] = useState(false);
  return (
    <div className="flex gap-1.5">
      <input readOnly aria-label="Link for students" data-testid="room-link" className="field num min-w-0" value={link} onFocus={(e) => e.target.select()} />
      <button
        type="button"
        className="btn"
        data-testid="copy-link"
        onClick={() => {
          void navigator.clipboard?.writeText(link).then(() => {
            setDone(true);
            setTimeout(() => setDone(false), 1800);
          });
        }}
      >
        {done ? <Check size={15} /> : <Copy size={15} />}
        {done ? "Copied" : "Copy"}
      </button>
    </div>
  );
}

function PollView() {
  const poll = useStore((s) => s.room.poll)!;
  const role = useStore((s) => s.room.role);
  const hide = useStore((s) => s.ui.hideAnswers);
  const total = poll.votes.reduce((a, b) => a + b, 0);
  return (
    <div data-testid="poll">
      <p className="mb-2.5 text-[1.12em] font-semibold [text-wrap:pretty]">{poll.question}</p>
      <div className="space-y-1.5">
        {poll.options.map((o, i) => {
          const share = total ? poll.votes[i] / total : 0;
          return (
            <button
              key={i}
              type="button"
              disabled={poll.voted !== null}
              aria-pressed={poll.voted === i}
              data-testid={`poll-option-${i}`}
              onClick={() => actions.vote(i)}
              className="card relative block min-h-[3.1em] w-full cursor-pointer overflow-hidden px-3.5 text-left font-medium disabled:cursor-default"
            >
              {role === "host" && <span className="absolute inset-y-0 left-0 bg-amber-wash transition-[width] duration-300 ease-out" style={{ width: `${share * 100}%` }} />}
              <span className="relative flex items-center justify-between gap-2">
                <span>
                  {o}
                  {poll.voted === i && <Check size={15} className="ml-1.5 inline" />}
                </span>
                {role === "host" && <span className="num text-ink-2">{poll.votes[i]}</span>}
              </span>
            </button>
          );
        })}
      </div>
      {role === "host" ? (
        <div className="mt-2.5 flex gap-1.5">
          <button type="button" className="btn btn-primary flex-1" data-testid="poll-reveal" onClick={() => actions.reveal()} disabled={!hide}>
            {hide ? "Reveal the answer" : "Answer revealed"}
          </button>
          <button type="button" className="btn" onClick={() => actions.endPoll()}>
            End poll
          </button>
        </div>
      ) : (
        <p className="mt-2 text-ink-2">{poll.voted === null ? "Pick one. Results stay hidden until your instructor reveals them." : "Vote sent."}</p>
      )}
    </div>
  );
}

export function ClassroomDrawer() {
  const room = useStore((s) => s.room);
  const present = useStore((s) => s.ui.present);
  const hide = useStore((s) => s.ui.hideAnswers);
  const comparing = useStore((s) => s.ui.compare.length > 0);
  const unit = useStore((s) => s.scene.solid.unit);
  const own = useStore((s) => s.metrics);
  const [prompt, setPrompt] = useState("Two boxes with volume 60 cm³: which uses less material?");
  const [question, setQuestion] = useState("If the height doubles, what happens to the volume?");
  const [options, setOptions] = useState("It doubles\nIt quadruples\nIt stays the same");
  const [name, setName] = useState("");
  const [busy, setBusy] = useState(false);
  const student = room.role === "student";
  const least = room.submissions.length ? Math.min(...room.submissions.map((s) => s.metrics.surface_area)) : 0;

  return (
    <Drawer title="Classroom" testId="classroom" onClose={() => actions.setUI({ classroom: false })}>
      <div className="scroll-y min-h-0 flex-1">
        <Section title="On the projector">
          <Toggle checked={present} label="Presentation mode: larger type, stronger contrast" testId="present" onChange={(v) => actions.setPresent(v)} />
          <Toggle checked={hide} label="Hide answers until revealed" testId="hide-answers" onChange={(v) => actions.setHideAnswers(v)} />
          <p className="mt-1 text-ink-2">Each equation card has {"“"}Working{"”"}, which reveals the calculation one step at a time.</p>
        </Section>

        {student ? (
          <>
            <Section title="Your copy">
              <p className="mb-2">{room.prompt || "Your instructor shared this scene. Change anything: it is your own copy."}</p>
              <div className="flex gap-1.5">
                <input
                  type="text"
                  aria-label="Your name"
                  data-testid="student-name"
                  placeholder="Your name"
                  className="field"
                  value={name}
                  onChange={(e) => setName(e.target.value)}
                  onKeyDown={(e) => e.stopPropagation()}
                />
                <button type="button" className="btn btn-primary" data-testid="submit" onClick={() => actions.submit(name)}>
                  {room.submitted ? "Send again" : "Send to instructor"}
                </button>
              </div>
            </Section>
            {room.poll && (
              <Section title="Prediction">
                <PollView />
              </Section>
            )}
          </>
        ) : (
          <>
            <Section title="Freeze and share">
              <label className="block">
                <span className="mb-1 block text-ink-2">Task for the class</span>
                <textarea
                  aria-label="Task for the class"
                  data-testid="prompt"
                  rows={2}
                  className="field !h-auto resize-none !py-2 leading-snug"
                  value={prompt}
                  onChange={(e) => setPrompt(e.target.value)}
                  onKeyDown={(e) => e.stopPropagation()}
                />
              </label>
              <button
                type="button"
                className="btn btn-primary mt-2 w-full"
                data-testid="freeze"
                disabled={busy}
                onClick={() => {
                  setBusy(true);
                  void actions.freeze(prompt).finally(() => setBusy(false));
                }}
              >
                {room.link ? "Freeze again and resend" : "Freeze this scene and make a link"}
              </button>
              {room.link && (
                <div className="mt-2.5 space-y-1.5">
                  <CopyLink link={room.link} />
                  <p className="text-ink-2">Everyone who opens the link gets an independent copy and can send their answer back.</p>
                </div>
              )}
            </Section>

            {room.role === "host" && (
              <Section
                title={`Answers received: ${room.submissions.length}`}
                aside={
                  room.submissions.length > 0 ? (
                    <button type="button" className="btn !min-h-[2.2em]" aria-pressed={comparing} data-testid="compare" onClick={() => actions.compare(!comparing)}>
                      {comparing ? "Stop comparing" : "Compare side by side"}
                    </button>
                  ) : undefined
                }
              >
                {room.submissions.length === 0 ? (
                  <p className="text-ink-2">Answers appear here as students send them.</p>
                ) : (
                  <table className="w-full" data-testid="submissions">
                    <thead>
                      <tr className="text-left text-ink-2">
                        <th className="py-1 font-medium">Name</th>
                        <th className="py-1 text-right font-medium">Volume</th>
                        <th className="py-1 text-right font-medium">Surface area</th>
                      </tr>
                    </thead>
                    <tbody className="num">
                      <tr className="border-t border-rule text-ink-2">
                        <td className="py-1">Yours</td>
                        <td className="py-1 text-right">{fixed(own.volume)}</td>
                        <td className="py-1 text-right">{fixed(own.surface_area)}</td>
                      </tr>
                      {room.submissions.map((s) => (
                        <tr key={s.from} className="border-t border-rule">
                          <td className="py-1">{s.name}</td>
                          <td className="py-1 text-right">
                            {fixed(s.metrics.volume)} {unit}
                            {"³"}
                          </td>
                          <td className={`py-1 text-right ${s.metrics.surface_area <= least + 1e-9 ? "font-semibold text-amber-ink" : ""}`}>
                            {fixed(s.metrics.surface_area)} {unit}
                            {"²"}
                          </td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                )}
              </Section>
            )}

            <Section title="Prediction poll">
              {room.poll ? (
                <PollView />
              ) : (
                <>
                  <label className="block">
                    <span className="mb-1 block text-ink-2">Question</span>
                    <input type="text" aria-label="Poll question" data-testid="poll-question" className="field" value={question} onChange={(e) => setQuestion(e.target.value)} onKeyDown={(e) => e.stopPropagation()} />
                  </label>
                  <label className="mt-2 block">
                    <span className="mb-1 block text-ink-2">Choices, one per line</span>
                    <textarea
                      aria-label="Poll choices"
                      data-testid="poll-options"
                      rows={3}
                      className="field !h-auto resize-none !py-2 leading-snug"
                      value={options}
                      onChange={(e) => setOptions(e.target.value)}
                      onKeyDown={(e) => e.stopPropagation()}
                    />
                  </label>
                  <button
                    type="button"
                    className="btn mt-2 w-full"
                    data-testid="poll-start"
                    disabled={!question.trim() || options.split("\n").filter((o) => o.trim()).length < 2}
                    onClick={() =>
                      void actions.startPoll(
                        question.trim(),
                        options
                          .split("\n")
                          .map((o) => o.trim())
                          .filter(Boolean),
                      )
                    }
                  >
                    Ask the class and hide answers
                  </button>
                </>
              )}
            </Section>
          </>
        )}

        <Section title="Connection">
          <p className="text-ink-2" data-testid="room-backend">
            {room.backend === "supabase"
              ? "Live over Supabase Realtime: any device with the link can join."
              : supabaseConfigured
                ? "Supabase is configured. A room opens when you freeze a scene."
                : "No sync server is configured, so live answers and polls reach other tabs of this browser only. Shared links still work on any device. Add Supabase keys to connect a whole class."}
          </p>
          {room.id && (
            <button type="button" className="btn mt-2" onClick={() => actions.leaveRoom()}>
              Leave the room
            </button>
          )}
        </Section>
      </div>
    </Drawer>
  );
}
