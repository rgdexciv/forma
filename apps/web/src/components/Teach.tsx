"use client";

// Teaching from the front of the room: the big screen as a clean stage, a
// ladder of lesson steps, and the code a phone scans to present on this screen.

import { ArrowDown, ArrowUp, ChevronLeft, ChevronRight, Eye, EyeOff, Play, Save, Smartphone, Trash2, X } from "lucide-react";
import { useEffect, useMemo, useRef } from "react";
import { renderSVG } from "uqr";
import { fixed } from "@/lib/format";
import { screen } from "@/store/present";
import { lesson } from "@/store/teach";
import { actions, useStore } from "@/store/store";
import { Drawer } from "./Drawers";
import { factNumber } from "./panels/ShapesPanel";
import { IconButton, Section, TextField, Toggle } from "./ui";

function StepRow({ i }: { i: number }) {
  const step = useStore((s) => s.scene.lesson.steps[i]);
  const at = useStore((s) => s.scene.lesson.at);
  const count = useStore((s) => s.scene.lesson.steps.length);
  if (!step) return null;
  const on = i === at;
  return (
    <li className={`card mb-1.5 p-2 ${on ? "shadow-[inset_3px_0_0_var(--amber)]" : ""}`} data-testid={`step-${i}`}>
      <div className="flex items-center gap-1">
        <button type="button" className="btn btn-quiet !min-h-8 shrink-0 !px-2 font-semibold" aria-pressed={on} data-testid={`step-go-${i}`} onClick={() => lesson.go(i)}>
          {i + 1}
        </button>
        <TextField value={step.prompt} label={`Question for step ${i + 1}`} placeholder="Question for the class (optional)" testId={`step-prompt-${i}`} className="!min-h-8 min-w-0 flex-1" onCommit={(v) => lesson.prompt(i, v)} />
        <IconButton small tip="above" label={step.hide ? "Values hidden at this step" : "Values shown at this step"} hint="Hidden values make the class predict first." pressed={step.hide} onClick={() => lesson.hide(i, !step.hide)}>
          {step.hide ? <EyeOff size={15} strokeWidth={1.75} /> : <Eye size={15} strokeWidth={1.75} />}
        </IconButton>
      </div>
      <div className="mt-1 flex justify-end gap-0.5">
        <IconButton small tip="above" label="Save the model as it is now into this step" data-testid={`step-save-${i}`} onClick={() => lesson.save(i)}>
          <Save size={14} strokeWidth={1.75} />
        </IconButton>
        <IconButton small tip="above" label="Move earlier" disabled={i === 0} onClick={() => lesson.move(i, -1)}>
          <ArrowUp size={14} strokeWidth={1.75} />
        </IconButton>
        <IconButton small tip="above" label="Move later" disabled={i === count - 1} onClick={() => lesson.move(i, 1)}>
          <ArrowDown size={14} strokeWidth={1.75} />
        </IconButton>
        <IconButton small tip="above" label="Remove this step" onClick={() => lesson.remove(i)}>
          <Trash2 size={14} strokeWidth={1.75} />
        </IconButton>
      </div>
    </li>
  );
}

function PhoneRemote() {
  const r = useStore((s) => s.ui.remote);
  // The SVG is drawn by the QR library from a link this page made itself (random letters only): there is no outside text in it.
  const svg = useMemo(() => (r.link ? renderSVG(r.link, { border: 2 }) : ""), [r.link]);
  if (r.status === "off")
    return (
      <>
        <p className="mb-2 text-ink-2 [text-wrap:pretty]">Scan a code with a phone or tablet and Forma opens there, with the model on it. This screen then shows whatever that device shows: the model, the camera, each lesson step. It works from any network, the link is end-to-end encrypted, and nothing is stored anywhere.</p>
        <button type="button" className="btn btn-primary w-full" data-testid="remote-start" onClick={() => void screen.start()}>
          <Smartphone size={16} strokeWidth={1.75} />
          Show a code for the phone
        </button>
      </>
    );
  return (
    <div data-testid="remote-panel">
      {r.status !== "connected" && r.link && (
        <>
          <div className="mx-auto w-[13rem] rounded-[14px] bg-white p-2" aria-label="QR code to present from a phone" role="img" dangerouslySetInnerHTML={{ __html: svg }} />
          <p className="mt-2 text-center text-ink-2">Scan with the phone&apos;s camera.</p>
        </>
      )}
      <p className="mt-2 font-medium" role="status" data-testid="remote-status">
        {r.status === "starting" && "Getting ready…"}
        {r.status === "waiting" && "Waiting for a phone."}
        {r.status === "connected" && "A phone is presenting. This screen follows it."}
        {r.status === "error" && (r.error ?? "Presenting stopped.")}
      </p>
      {r.link && <input readOnly aria-label="Link for the phone" data-testid="remote-link" className="field num mt-2" value={r.link} onFocus={(e) => e.target.select()} />}
      <button type="button" className="btn mt-2 w-full" data-testid="remote-stop" onClick={() => screen.stop()}>
        <X size={15} strokeWidth={2} />
        {r.status === "connected" ? "Stop presenting" : "Take the code down"}
      </button>
    </div>
  );
}

/** The ladder of steps: moving along it, each step, and adding the model as a new one. */
export function LessonSteps() {
  const steps = useStore((s) => s.scene.lesson.steps.length);
  const at = useStore((s) => s.scene.lesson.at);
  return (
    <>
      {steps > 0 && (
        <div className="mb-2 flex gap-1.5">
          <button type="button" className="btn flex-1" disabled={at <= 0} data-testid="step-prev" onClick={() => lesson.prev()}>
            <ChevronLeft size={16} strokeWidth={2} />
            Previous
          </button>
          <button type="button" className="btn btn-primary flex-1" disabled={at >= steps - 1} data-testid="step-next" onClick={() => lesson.next()}>
            Next
            <ChevronRight size={16} strokeWidth={2} />
          </button>
        </div>
      )}
      <ol data-testid="steps">
        {Array.from({ length: steps }, (_, i) => (
          <StepRow key={i} i={i} />
        ))}
      </ol>
      <button type="button" className="btn w-full" data-testid="step-add" onClick={() => lesson.add()}>
        Add the model as it is now as a step
      </button>
      {steps === 0 && <p className="mt-1.5 text-ink-2 [text-wrap:pretty]">Build the lesson as a ladder: set up the model, add it as a step, change it, add again. In class, Next glides the model from one step to the next.</p>}
    </>
  );
}

export function TeachDrawer() {
  const present = useStore((s) => s.ui.present);
  const hide = useStore((s) => s.ui.hideAnswers);
  const steps = useStore((s) => s.scene.lesson.steps.length);
  const at = useStore((s) => s.scene.lesson.at);
  return (
    <Drawer title="Teach" testId="teach" onClose={() => actions.setUI({ teach: false })}>
      <div className="scroll-y min-h-0 flex-1">
        <Section title="On the big screen">
          <Toggle checked={present} label="Larger type, stronger contrast" testId="present" onChange={(v) => actions.setPresent(v)} />
          <Toggle checked={hide} label="Hide values until revealed" testId="hide-answers" onChange={(v) => actions.setHideAnswers(v)} />
          <button type="button" className="btn btn-primary mt-1.5 w-full" data-testid="stage-open" onClick={() => actions.setUI({ stage: true, teach: false })}>
            <Play size={15} fill="currentColor" strokeWidth={1.5} />
            Clean stage: only the model
          </button>
          <p className="mt-1.5 text-ink-2">Esc leaves the stage. A clicker&apos;s page keys and the arrow keys step through the lesson.</p>
        </Section>

        <Section title={steps ? `Lesson: step ${Math.max(at + 1, 0)} of ${steps}` : "Lesson"}>
          <LessonSteps />
        </Section>

        <Section title="Present from a phone">
          <PhoneRemote />
        </Section>
      </div>
    </Drawer>
  );
}

/** Asked on the big screen when a device has scanned the code: may it present here? */
export function AllowPhone() {
  const asking = useStore((s) => s.ui.remote.asking);
  const busy = useStore((s) => s.ui.remote.devices > 0);
  const yes = useRef<HTMLButtonElement>(null);
  useEffect(() => yes.current?.focus(), [asking]);
  if (!asking) return null;
  return (
    <div className="absolute inset-0 z-[70] grid place-items-center bg-[color-mix(in_srgb,var(--paper)_60%,transparent)] p-4">
      <div role="alertdialog" aria-modal="true" aria-labelledby="allow-q" aria-describedby="allow-d" className="panel panel-solid enter w-full max-w-[26rem] p-5" data-testid="allow">
        <h2 id="allow-q" className="text-[1.3em] font-semibold leading-tight tracking-[-0.015em]">
          Let this device present here?
        </h2>
        <p className="mt-2 flex items-center gap-2 font-medium">
          <Smartphone size={17} strokeWidth={1.75} />
          <span data-testid="allow-name">{asking.name}</span>
          <span className="font-normal text-ink-3">scanned the code</span>
        </p>
        <p id="allow-d" className="mt-1.5 text-ink-2 [text-wrap:pretty]">
          {busy ? "It takes over from the phone presenting now." : "This screen then shows whatever that device shows, until you take control back."}
        </p>
        <div className="mt-4 flex gap-2">
          <button type="button" className="btn flex-1" data-testid="allow-no" onClick={() => screen.answer(false)}>
            Not now
          </button>
          <button ref={yes} type="button" className="btn btn-primary flex-1" data-testid="allow-yes" onClick={() => screen.answer(true)}>
            Allow
          </button>
        </div>
      </div>
    </div>
  );
}

/** On a clean stage: the question, and the values that answer it. */
export function StageCaption() {
  const scene = useStore((s) => s.scene);
  const metrics = useStore((s) => s.metrics);
  const shape = useStore((s) => s.shape);
  const devices = useStore((s) => s.ui.remote.devices);
  const blank = useStore((s) => s.ui.blank);
  const { steps, at } = scene.lesson;
  const step = at >= 0 ? steps[at] : undefined;
  const unit = scene.solid.unit;
  const values: { label: string; value: string; unit: string }[] =
    scene.mode === "solid" && metrics.solid
      ? [
          { label: "Volume", value: fixed(metrics.volume), unit: `${unit}³` },
          { label: "Surface area", value: fixed(metrics.surface_area), unit: `${unit}²` },
          { label: "Base area", value: fixed(metrics.base_area), unit: `${unit}²` },
        ]
      : scene.mode === "shapes" && shape?.ok
        ? shape.facts
            .filter((f) => f.value !== undefined && f.unit !== "count")
            .slice(0, 3)
            .map((f) => ({ label: f.label, value: factNumber(f.value!, f.unit), unit: f.unit === "area" ? "units²" : f.unit === "vol" ? "units³" : f.unit === "len" ? "units" : f.unit === "deg" ? "°" : "" }))
        : [];
  // Blanked by the presenter: nothing but the way to take control back, kept dim.
  if (blank)
    return (
      <div className="absolute inset-0 z-[25] bg-black" data-testid="blank">
        <button type="button" className="absolute right-4 top-4 cursor-pointer rounded-[10px] px-3 py-1.5 font-medium text-white/40 transition-colors duration-150 hover:text-white/80" data-testid="take-back" onClick={() => screen.takeBack()}>
          Take back control
        </button>
      </div>
    );
  return (
    <>
      <div className="pointer-events-none absolute bottom-8 left-8 z-20 max-w-[min(46rem,calc(100vw-4rem))]" data-testid="stage-caption">
        {step && steps.length > 0 && (
          <p className="mb-1 font-medium text-ink-3">
            Step {at + 1} of {steps.length}
          </p>
        )}
        <h2 className="text-[2.2em] font-semibold leading-tight tracking-[-0.02em] [text-wrap:balance]">{step?.prompt || scene.title}</h2>
        {values.length > 0 && (
          <div className="mt-3 flex flex-wrap gap-x-8 gap-y-2">
            {values.map((v) => (
              <div key={v.label}>
                <div className="text-ink-2">{v.label}</div>
                <div className="num text-[1.9em] font-semibold leading-tight">
                  <span data-answer="">{v.value}</span>
                  {v.unit && <span className="ml-1 text-[0.55em] font-normal text-ink-3">{v.unit}</span>}
                </div>
              </div>
            ))}
          </div>
        )}
      </div>
      <div className="absolute right-4 top-4 z-20 flex items-center gap-2">
        {devices > 0 ? (
          // While a phone presents, this screen follows it: the way out is to take control back.
          <>
            <span className="panel flex items-center gap-1.5 px-3 py-1.5 text-ink-2" data-testid="stage-remote">
              <Smartphone size={14} strokeWidth={1.75} />
              A phone is presenting
            </span>
            <button type="button" className="panel cursor-pointer px-3 py-1.5 font-medium transition-colors duration-150 hover:text-ink" data-testid="take-back" onClick={() => screen.takeBack()}>
              Take back control
            </button>
          </>
        ) : (
          <IconButton tip="below end" label="Leave the stage" shortcut="Esc" data-testid="stage-close" onClick={() => actions.setUI({ stage: false })}>
            <X size={18} strokeWidth={1.75} />
          </IconButton>
        )}
      </div>
    </>
  );
}
