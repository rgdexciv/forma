"use client";

import { Check, Copy, Search, X } from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import { fixed } from "@/lib/format";
import { supabaseConfigured } from "@/store/room";
import { actions, getCore, useStore } from "@/store/store";
import type { AtlasEntry } from "@/wasm/forma";
import { IconButton, Section, Segmented, Toggle } from "./ui";

function Drawer({ title, onClose, children, testId }: { title: string; onClose: () => void; children: React.ReactNode; testId: string }) {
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
      className="panel enter-right pointer-events-auto absolute bottom-3 right-3 top-[4.6rem] z-40 flex w-[min(27rem,calc(100vw-1.5rem))] flex-col overflow-hidden !bg-[var(--panel-raised)]"
    >
      <div className="flex items-center justify-between border-b border-rule py-1.5 pl-4 pr-1.5">
        <h2 className="text-[1.08em] font-semibold">{title}</h2>
        <IconButton small below label="Close" onClick={onClose}>
          <X size={17} />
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

  return (
    <Drawer title="Math Atlas" testId="atlas" onClose={() => actions.setUI({ atlas: false })}>
      <div className="space-y-2 border-b border-rule px-4 py-3">
        <label className="relative block">
          <Search size={16} className="pointer-events-none absolute left-2.5 top-1/2 -translate-y-1/2 text-ink-3" />
          <input
            type="search"
            aria-label="Search formulas"
            data-testid="atlas-search"
            placeholder="Search by name, symbol, or a question"
            className="field !pl-8"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            onKeyDown={(e) => e.key !== "Escape" && e.stopPropagation()}
          />
        </label>
        <div className="flex flex-wrap items-center gap-2">
          <Segmented label="Level" size="sm" value={level} options={LEVELS} onChange={setLevel} />
          <select aria-label="Subject" data-testid="atlas-subject" className="field !w-auto min-w-0 flex-1" value={subject} onChange={(e) => setSubject(e.target.value)}>
            <option value="">All subjects</option>
            {subjects.map((s) => (
              <option key={s} value={s}>
                {sentence(s)}
              </option>
            ))}
          </select>
        </div>
      </div>
      <div className="scroll-y min-h-0 flex-1" data-testid="atlas-results">
        {hits.length === 0 && (
          <p className="px-4 py-6 text-ink-2">
            Nothing matches {"“"}
            {query}
            {"”"}. Try a plainer word, such as {"“"}volume{"”"}, {"“"}slope{"”"} or {"“"}bridge{"”"}.
          </p>
        )}
        <ul>
          {hits.map((e) => (
            <AtlasRow key={e.id} entry={e} open={open === e.id} onToggle={() => setOpen(open === e.id ? null : e.id)} />
          ))}
        </ul>
      </div>
    </Drawer>
  );
}

function AtlasRow({ entry: e, open, onToggle }: { entry: AtlasEntry; open: boolean; onToggle: () => void }) {
  return (
    <li className="border-b border-rule last:border-b-0" data-testid={`atlas-${e.id}`}>
      <button type="button" aria-expanded={open} onClick={onToggle} className="block w-full px-4 py-2.5 text-left transition-colors duration-150 hover:bg-well">
        <span className="flex items-baseline justify-between gap-3">
          <span className="font-medium">{e.title}</span>
          <span className="shrink-0 text-[0.9em] text-ink-3">{sentence(e.subject)}</span>
        </span>
        <span className="math !not-italic mt-0.5 block text-ink-2">{e.formula}</span>
      </button>
      {open && (
        <div className="enter space-y-3 px-4 pb-4">
          <p>{e.summary}</p>
          <table className="w-full">
            <caption className="mb-1 text-left text-[0.93em] font-semibold">Variables</caption>
            <tbody>
              {e.variables.map((v) => (
                <tr key={v.symbol} className="border-t border-rule">
                  <td className="math w-[5.5em] py-1 pr-2 align-top">{v.symbol}</td>
                  <td className="py-1 pr-2 text-ink-2">{v.name}</td>
                  <td className="py-1 text-right text-ink-3">{v.unit}</td>
                </tr>
              ))}
            </tbody>
          </table>
          <div>
            <h4 className="mb-1 text-[0.93em] font-semibold">Holds when</h4>
            <ul className="list-disc space-y-0.5 pl-5 text-ink-2">
              {e.assumptions.map((a) => (
                <li key={a}>{a}</li>
              ))}
            </ul>
          </div>
          <div>
            <h4 className="mb-1 text-[0.93em] font-semibold">Worked steps</h4>
            <ol className="list-decimal space-y-0.5 pl-5 text-ink-2">
              {e.steps.map((s) => (
                <li key={s}>{s}</li>
              ))}
            </ol>
          </div>
          <button type="button" className="btn btn-primary w-full" data-testid={`atlas-load-${e.id}`} onClick={() => actions.loadAtlas(e)}>
            Load interactive model
          </button>
        </div>
      )}
    </li>
  );
}

// ---------------------------------------------------------------- classroom

function CopyLink({ link }: { link: string }) {
  const [done, setDone] = useState(false);
  return (
    <div className="flex gap-1.5">
      <input readOnly aria-label="Link for students" data-testid="room-link" className="field num min-w-0 text-[0.93em]" value={link} onFocus={(e) => e.target.select()} />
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
      <p className="mb-2 font-medium">{poll.question}</p>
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
              className="relative block min-h-[2.75em] w-full overflow-hidden rounded-lg bg-well px-3 text-left disabled:cursor-default"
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
        <p className="mt-2 text-[0.93em] text-ink-2">{poll.voted === null ? "Pick one. Results stay hidden until your instructor reveals them." : "Vote sent."}</p>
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
          <p className="mt-1 text-[0.93em] text-ink-2">Each equation card has {"“"}Show working{"”"}, which reveals the calculation one step at a time.</p>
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
                  className="field !h-auto resize-none py-1.5"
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
                  <p className="text-[0.93em] text-ink-2">Everyone who opens the link gets an independent copy and can send their answer back.</p>
                </div>
              )}
            </Section>

            {room.role === "host" && (
              <Section
                title={`Answers received: ${room.submissions.length}`}
                aside={
                  room.submissions.length > 0 ? (
                    <button type="button" className="btn !min-h-[2em]" aria-pressed={comparing} data-testid="compare" onClick={() => actions.compare(!comparing)}>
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
                      <tr className="text-left text-[0.93em] text-ink-2">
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
                      className="field !h-auto resize-none py-1.5"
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
          <p className="text-[0.93em] text-ink-2" data-testid="room-backend">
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
