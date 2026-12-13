"use client";

// The phone or tablet side of the remote. It never loads the geometry engine:
// it shows what the big screen reports and sends small commands back.

import { ChevronLeft, ChevronRight, Eye, EyeOff, Maximize, Minus, Pause, Play, Plus } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { connect, readState, type Carrier, type Channel, type Command, type Pairing, type RemoteParam, type StageState } from "@/lib/remote";
import * as I from "./icons";
import { Slider, Toggle } from "./ui";

/** "lost": the big screen went quiet and the remote is reconnecting. */
type Link = "connecting" | "open" | "lost" | "closed" | "error";

const VIEWS: { v: Extract<Command, { t: "view" }>["v"]; label: string }[] = [
  { v: "iso", label: "3D" },
  { v: "top", label: "Top" },
  { v: "front", label: "Front" },
  { v: "right", label: "Side" },
  { v: "bottom", label: "Bottom" },
];

const show = (v: number, step: number) => (step >= 1 ? String(Math.round(v)) : String(Number(v.toPrecision(4))));

/** A drag area that turns the model, and pinches to zoom. Moves are sent once a frame. */
function TurnPad({ send }: { send: (c: Command) => void }) {
  const pointers = useRef(new Map<number, { x: number; y: number }>());
  const acc = useRef({ dx: 0, dy: 0, zoom: 1 });
  const raf = useRef(0);
  const flush = () => {
    raf.current = 0;
    const a = acc.current;
    if (a.dx || a.dy) send({ t: "orbit", dx: a.dx * 1.5, dy: a.dy * 1.5 });
    if (a.zoom !== 1) send({ t: "zoom", f: a.zoom });
    acc.current = { dx: 0, dy: 0, zoom: 1 };
  };
  const queue = () => {
    if (!raf.current) raf.current = requestAnimationFrame(flush);
  };
  return (
    <div
      className="relative grid h-[38dvh] min-h-[14rem] touch-none select-none place-items-center rounded-[18px] bg-well text-ink-3"
      data-testid="remote-pad"
      aria-label="Turn the model: drag. Zoom: pinch."
      onPointerDown={(e) => {
        e.currentTarget.setPointerCapture(e.pointerId);
        pointers.current.set(e.pointerId, { x: e.clientX, y: e.clientY });
      }}
      onPointerMove={(e) => {
        const p = pointers.current.get(e.pointerId);
        if (!p) return;
        if (pointers.current.size === 2) {
          const [a, b] = [...pointers.current.values()];
          const before = Math.hypot(a.x - b.x, a.y - b.y);
          p.x = e.clientX;
          p.y = e.clientY;
          const [c, d] = [...pointers.current.values()];
          const after = Math.hypot(c.x - d.x, c.y - d.y);
          if (before > 0 && after > 0) acc.current.zoom *= before / after;
        } else {
          acc.current.dx += e.clientX - p.x;
          acc.current.dy += e.clientY - p.y;
          p.x = e.clientX;
          p.y = e.clientY;
        }
        queue();
      }}
      onPointerUp={(e) => {
        pointers.current.delete(e.pointerId);
        if (pointers.current.size === 0) send({ t: "release" });
      }}
      onPointerCancel={(e) => pointers.current.delete(e.pointerId)}
    >
      <span className="pointer-events-none flex flex-col items-center gap-1 text-center">
        <I.Orbit />
        Drag to turn, all the way round.
        <br />
        Pinch to zoom.
      </span>
    </div>
  );
}

/** A slider for one value on the big screen. Its range holds still while a finger is on it. */
function Control({ name, unit, value, min, max, step, log, onChange, onEnd, testId }: { name: string; unit: string; value: number; min: number; max: number; step: number; log?: boolean; onChange: (v: number) => void; onEnd: () => void; testId: string }) {
  const [held, setHeld] = useState<{ min: number; max: number } | null>(null);
  const lo = held?.min ?? min;
  const hi = held?.max ?? max;
  const toSlider = (v: number) => (log ? Math.log10(Math.max(v, lo)) : v);
  const fromSlider = (x: number) => (log ? 10 ** x : x);
  const nudge = (dir: 1 | -1) => {
    const next = log ? value * (dir > 0 ? 1.1 : 1 / 1.1) : value + dir * step * (step >= 1 ? 1 : 5);
    onChange(Math.min(hi, Math.max(lo, step >= 1 ? Math.round(next) : next)));
    onEnd();
  };
  return (
    <div className="py-1.5" onPointerDown={() => setHeld({ min, max })} onPointerUp={() => setHeld(null)}>
      <div className="flex items-baseline justify-between gap-3">
        <span className="text-ink-2">{name}</span>
        <span className="num font-semibold">
          {show(value, step)}
          {unit && <span className="ml-1 font-normal text-ink-3">{unit}</span>}
        </span>
      </div>
      <div className="flex items-center gap-2">
        <button type="button" className="btn !h-11 !w-11 shrink-0 !p-0" aria-label={`Less ${name}`} onClick={() => nudge(-1)}>
          <Minus size={16} strokeWidth={2} />
        </button>
        <Slider label={name} testId={testId} value={toSlider(value)} min={toSlider(lo)} max={toSlider(hi)} step={log ? (toSlider(hi) - toSlider(lo)) / 400 : step} onChange={(x) => onChange(step >= 1 ? Math.round(fromSlider(x)) : fromSlider(x))} onEnd={onEnd} />
        <button type="button" className="btn !h-11 !w-11 shrink-0 !p-0" aria-label={`More ${name}`} onClick={() => nudge(1)}>
          <Plus size={16} strokeWidth={2} />
        </button>
      </div>
    </div>
  );
}

function ParamControl({ p, send }: { p: RemoteParam; send: (c: Command) => void }) {
  if (p.options.length > 0)
    return (
      <label className="block py-1.5">
        <span className="mb-1 block text-ink-2">{p.name}</span>
        <select className="field" value={Math.round(p.value)} onChange={(e) => send({ t: "param", key: p.key, v: Number(e.target.value) })}>
          {p.options.map((o, i) => (
            <option key={o} value={i}>
              {o}
            </option>
          ))}
        </select>
      </label>
    );
  return <Control name={p.name} unit="" value={p.value} min={p.min} max={p.max} step={p.step} log={p.log} testId={`remote-param-${p.key}`} onChange={(v) => send({ t: "param", key: p.key, v })} onEnd={() => send({ t: "seal" })} />;
}

export default function Remote({ pairing }: { pairing: Pairing }) {
  const [link, setLink] = useState<Link>("connecting");
  const [error, setError] = useState("");
  const [state, setState] = useState<StageState | null>(null);
  const [carrier, setCarrier] = useState<Carrier>("none");
  const channel = useRef<Channel | null>(null);
  const send = (c: Command) => channel.current?.send(c);

  useEffect(() => {
    let stop: (() => void) | null = null;
    let dead = false;
    void connect(pairing, {
      onOpen: (ch) => {
        channel.current = ch;
        // The key from the QR code first: the big screen ignores a remote that does not have it.
        ch.send({ t: "hello", key: pairing.key });
        setError("");
        setLink("open");
      },
      onMessage: (raw) => {
        const s = readState(raw);
        if (s) setState(s);
      },
      onLost: () => setLink("lost"),
      onClose: () => setLink("closed"),
      onError: (text) => {
        setError(text);
        setLink((l) => (l === "open" ? l : "error"));
      },
      onCarrier: setCarrier,
    }).then((s) => {
      if (dead) s();
      else stop = s;
    });
    return () => {
      dead = true;
      stop?.();
    };
  }, [pairing]);

  const steps = state?.steps ?? [];
  const at = state?.at ?? -1;

  return (
    // The page itself never scrolls (the workspace is one fixed canvas), so the remote scrolls inside its own frame.
    <main className="scroll-y h-dvh w-full bg-paper" data-testid="remote">
     <div className="mx-auto w-full max-w-[34rem] px-4 pb-[max(2.5rem,env(safe-area-inset-bottom))] pt-4">
      <header className="mb-3 flex items-center gap-2">
        <I.Mark size={24} />
        <span className="text-[1.15em] font-semibold">Forma remote</span>
        <span className="ml-auto flex items-center gap-1.5 text-ink-2" role="status" data-testid="remote-link-status">
          <span className={`inline-block h-2.5 w-2.5 rounded-full ${link === "open" && state ? "bg-[var(--tension)]" : link === "connecting" || link === "lost" || (link === "error" && error) ? "bg-[var(--amber)]" : "bg-[var(--compression)]"}`} aria-hidden="true" />
          {link === "open" ? (state ? "Connected" : "Waiting for the screen") : link === "connecting" ? "Connecting" : link === "lost" ? "Reconnecting" : link === "closed" ? "The big screen closed the link" : "Still trying"}
        </span>
      </header>
      {link === "open" && state && carrier !== "none" && (
        <p className="-mt-2 mb-2 text-right text-ink-3" data-testid="remote-carrier">
          {carrier === "direct" ? "Direct link · end-to-end encrypted" : "Relayed · end-to-end encrypted"}
        </p>
      )}

      {error && link !== "open" && <p className="card mb-3 p-3 text-danger" role="alert">{error}</p>}

      {state && (
        <>
          <p className="text-ink-3">{state.bench} bench</p>
          <h1 className="mb-3 text-[1.4em] font-semibold leading-tight tracking-[-0.015em]" data-testid="remote-title">
            {state.shape?.name ? state.shape.name.charAt(0).toUpperCase() + state.shape.name.slice(1) : state.title}
          </h1>

          <TurnPad send={send} />
          <div className="mt-2 grid grid-cols-6 gap-1.5">
            {VIEWS.map((v) => (
              <button key={v.v} type="button" className="btn !min-h-11 !px-0" data-testid={`remote-view-${v.v}`} onClick={() => send({ t: "view", v: v.v })}>
                {v.label}
              </button>
            ))}
            <button type="button" className="btn !min-h-11 !px-0" aria-label="Frame the model" onClick={() => send({ t: "frame" })}>
              <Maximize size={16} strokeWidth={1.75} />
            </button>
          </div>

          {steps.length > 0 && (
            <section className="card mt-4 p-3" aria-label="Lesson">
              <p className="text-ink-3" data-testid="remote-step">
                Step {Math.max(at + 1, 0)} of {steps.length}
              </p>
              {at >= 0 && steps[at] && <p className="mt-1 text-[1.15em] font-medium [text-wrap:pretty]">{steps[at]}</p>}
              <div className="mt-3 flex gap-2">
                <button type="button" className="btn !min-h-12 flex-1" disabled={at <= 0} data-testid="remote-prev" onClick={() => send({ t: "step", to: at - 1 })}>
                  <ChevronLeft size={18} strokeWidth={2} />
                  Back
                </button>
                <button type="button" className="btn btn-primary !min-h-12 flex-[2]" disabled={at >= steps.length - 1} data-testid="remote-next" onClick={() => send({ t: "step", to: at + 1 })}>
                  Next
                  <ChevronRight size={18} strokeWidth={2} />
                </button>
              </div>
            </section>
          )}

          <button type="button" className="btn mt-3 !min-h-12 w-full" data-testid="remote-hide" onClick={() => send({ t: "hide", on: !state.hidden })}>
            {state.hidden ? <Eye size={17} strokeWidth={1.75} /> : <EyeOff size={17} strokeWidth={1.75} />}
            {state.hidden ? "Reveal the values" : "Hide the values"}
          </button>

          {state.dims.length > 0 && (
            <section className="mt-4" aria-label="Dimensions">
              <h2 className="mb-1 font-semibold">Change the shape</h2>
              {state.dims.map((d) => (
                <Control key={d.id} name={d.name} unit={d.unit} value={d.value} min={d.min} max={d.max} step={d.step} testId={`remote-dim-${d.id}`} onChange={(v) => send({ t: "dim", id: d.id, v })} onEnd={() => send({ t: "seal" })} />
              ))}
            </section>
          )}

          {state.shape && (
            <section className="mt-4" aria-label="Shape">
              {state.shape.params.length > 0 && <h2 className="mb-1 font-semibold">Change the shape</h2>}
              {state.shape.params.map((p) => (
                <ParamControl key={p.key} p={p} send={send} />
              ))}
              {state.shape.play && (
                <button type="button" className="btn btn-primary mt-2 !min-h-12 w-full" onClick={() => send({ t: "play" })}>
                  {state.shape.playing ? <Pause size={16} fill="currentColor" strokeWidth={1} /> : <Play size={16} fill="currentColor" strokeWidth={1.5} />}
                  {state.shape.playing ? "Pause" : "Play"}
                </button>
              )}
            </section>
          )}

          <div className="mt-4 border-t border-rule pt-2">
            <Toggle checked={state.stage} label="Clean stage on the big screen" testId="remote-stage" onChange={(on) => send({ t: "stage", on })} />
          </div>
        </>
      )}
     </div>
    </main>
  );
}
