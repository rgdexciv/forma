"use client";

// The presenting device's side: a chip in the header that says where the link
// to the big screen stands, and the one question asked on connecting.

import { MonitorUp, Smartphone } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { canvas } from "@/store/bus";
import { presenter } from "@/store/present";
import { useStore, type PresentStatus } from "@/store/store";
import { useDismiss } from "./ui";

/** Stop presenting, and take the pairing out of the address so a reload does not start again. */
export function leave() {
  presenter.stop();
  history.replaceState(null, "", location.pathname + location.search);
}

const WORD: Record<PresentStatus["status"], string> = {
  off: "",
  connecting: "Connecting",
  waiting: "Waiting",
  choose: "Connecting",
  live: "Live",
  lost: "Reconnecting",
  closed: "Ended",
  error: "Not connected",
};

export function about(p: PresentStatus): { head: string; body: string } {
  const link = p.carrier === "direct" ? "Direct link, end-to-end encrypted." : p.carrier === "relay" ? "Relayed, end-to-end encrypted." : "";
  switch (p.status) {
    case "live":
      return { head: "The big screen shows this device", body: `Whatever you do here appears there: the model, the camera, each lesson step. ${link}` };
    case "lost":
      return { head: "Reconnecting to the big screen", body: "It went quiet. This keeps trying, and sends everything again when it answers." };
    case "waiting":
      return { head: "Waiting to be let in", body: "Press Allow on the big screen. It asks once for each device." };
    case "closed":
      return { head: "Presenting has ended", body: p.error ?? "The big screen stopped it. Your workspace is still here." };
    case "error":
      return { head: "The big screen is not answering", body: p.error ?? "Check that its code is still on show, then scan it again." };
    default:
      return { head: "Connecting to the big screen", body: p.error ?? "This takes a few seconds." };
  }
}

/** Where the link to the big screen stands. Opens to say more, and to stop. */
export function PresentingChip() {
  const p = useStore((s) => s.ui.presenting);
  const [open, setOpen] = useState(false);
  const ref = useDismiss(open, () => setOpen(false));
  if (p.status === "off") return null;
  const over = p.status === "closed" || p.status === "error";
  const tone = p.status === "live" ? "bg-[var(--tension)]" : over ? "bg-[var(--compression)]" : "bg-[var(--amber)]";
  const { head, body } = about(p);
  return (
    <div className="relative shrink-0" ref={ref}>
      <button type="button" className="btn btn-quiet !min-h-9 !gap-2 !px-2.5" aria-expanded={open} aria-label={`Presenting: ${WORD[p.status]}`} data-testid="presenting-chip" onClick={() => setOpen(!open)}>
        <span className={`h-2.5 w-2.5 rounded-full ${tone} ${p.status === "live" || over ? "" : "animate-pulse"}`} aria-hidden="true" />
        <span role="status">{WORD[p.status]}</span>
      </button>
      {open && (
        <div className="panel panel-solid enter absolute right-0 top-[calc(100%+12px)] z-50 w-[min(20rem,calc(100vw-1.5rem))] origin-top-right p-4" role="dialog" aria-label="Presenting">
          <p className="flex items-center gap-2 font-semibold">
            <MonitorUp size={17} strokeWidth={1.75} />
            {head}
          </p>
          <p className="mt-1.5 text-ink-2 [text-wrap:pretty]">{body}</p>
          <button type="button" className="btn mt-3 w-full" data-testid="presenting-stop" onClick={leave}>
            {over ? "Dismiss" : "Stop presenting"}
          </button>
        </div>
      )}
    </div>
  );
}

/**
 * The presenter's pointer: a dot on the place of the model being pointed at. It is a point
 * of the model, not of the screen, so it sits on the same spot whatever each camera shows.
 */
export function PointerDot() {
  const point = useStore((s) => s.ui.point);
  const dot = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!point) return;
    let raf = 0;
    // The camera may be moving under it: place it again every frame.
    const place = () => {
      const p = canvas()?.project(point[0], point[1], point[2]);
      if (dot.current && p) {
        dot.current.style.transform = `translate(${p.x.toFixed(1)}px, ${p.y.toFixed(1)}px)`;
        dot.current.style.visibility = p.behind ? "hidden" : "visible";
      }
      raf = requestAnimationFrame(place);
    };
    place();
    return () => cancelAnimationFrame(raf);
  }, [point]);
  if (!point) return null;
  return <div ref={dot} className="pointer-dot" data-testid="pointer-dot" aria-hidden="true" />;
}

/** Asked once, when both devices hold a workspace: whose goes on the big screen. */
export function PresentingChoice() {
  const p = useStore((s) => s.ui.presenting);
  const title = useStore((s) => s.scene.title);
  if (p.status !== "choose" || !p.offer) return null;
  const { offer } = p;
  const theirs = [`${offer.bench} bench`, offer.steps > 0 ? `${offer.steps} lesson ${offer.steps === 1 ? "step" : "steps"}` : ""].filter(Boolean).join(", ");
  return (
    <div className="absolute inset-0 z-[60] grid place-items-end bg-[color-mix(in_srgb,var(--paper)_60%,transparent)] p-3 md:place-items-center">
      <div role="dialog" aria-modal="true" aria-labelledby="present-q" className="panel panel-solid enter w-full max-w-[28rem] p-5" data-testid="present-choice">
        <h2 id="present-q" className="text-[1.3em] font-semibold leading-tight tracking-[-0.015em] [text-wrap:balance]">
          Which workspace goes on the big screen?
        </h2>
        <p className="mt-1.5 text-ink-2 [text-wrap:pretty]">Both devices have one. The other stays saved where it is.</p>
        <button type="button" className="btn btn-primary mt-4 !h-auto w-full !justify-start !gap-3 !whitespace-normal !py-3 text-left" data-testid="present-mine" onClick={() => presenter.choose("mine")}>
          <Smartphone size={20} strokeWidth={1.75} className="shrink-0" />
          <span className="min-w-0">
            <span className="block">This device&apos;s</span>
            <span className="block truncate font-normal opacity-80">{title}</span>
          </span>
        </button>
        <button type="button" className="btn mt-2 !h-auto w-full !justify-start !gap-3 !whitespace-normal !py-3 text-left" data-testid="present-screen" onClick={() => presenter.choose("screen")}>
          <MonitorUp size={20} strokeWidth={1.75} className="shrink-0" />
          <span className="min-w-0">
            <span className="block">The big screen&apos;s</span>
            <span className="block truncate font-normal text-ink-2">
              {offer.title} · {theirs}
            </span>
          </span>
        </button>
        <button type="button" className="btn btn-quiet mt-2 w-full" data-testid="present-cancel" onClick={leave}>
          Do not present
        </button>
      </div>
    </div>
  );
}
