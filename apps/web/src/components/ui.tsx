"use client";

import { ChevronDown } from "lucide-react";
import { useEffect, useLayoutEffect, useRef, useState, type ButtonHTMLAttributes, type CSSProperties, type ReactNode } from "react";

/** Square icon button with a tooltip that also names it for screen readers. */
export function IconButton({
  label,
  hint,
  shortcut,
  pressed,
  tip = "side",
  small,
  className = "",
  children,
  ...rest
}: {
  label: string;
  /** One line on what it does, shown under the name. */
  hint?: string;
  shortcut?: string;
  pressed?: boolean;
  /** Where the tooltip opens. */
  tip?: "side" | "below" | "below end" | "above";
  small?: boolean;
  children: ReactNode;
} & ButtonHTMLAttributes<HTMLButtonElement>) {
  return (
    <button type="button" aria-label={label} aria-pressed={pressed} className={`icon-btn has-tip ${small ? "sm" : ""} ${className}`} {...rest}>
      {children}
      <span className={`tip ${tip === "side" ? "" : tip}`} aria-hidden="true">
        <b>{label}</b>
        {shortcut && <kbd>{shortcut}</kbd>}
        {hint && <i>{hint}</i>}
      </span>
    </button>
  );
}

export function Segmented<T extends string>({
  value,
  options,
  onChange,
  label,
  size = "md",
  bare,
  className = "",
}: {
  value: T | "";
  options: { value: T; label: string; icon?: ReactNode }[];
  onChange: (v: T) => void;
  label: string;
  size?: "sm" | "md";
  /** No trough: the control sits directly on a panel. */
  bare?: boolean;
  className?: string;
}) {
  const root = useRef<HTMLDivElement>(null);
  const thumb = useRef<HTMLSpanElement>(null);
  // The thumb is measured from the chosen button and moved without a render.
  useLayoutEffect(() => {
    const place = () => {
      const on = root.current?.querySelector<HTMLElement>('[aria-checked="true"]');
      const t = thumb.current;
      if (!t) return;
      t.style.opacity = on ? "1" : "0";
      if (!on) return;
      t.style.width = `${on.offsetWidth}px`;
      t.style.transform = `translateX(${on.offsetLeft}px)`;
      // The first placement is a jump; later ones slide.
      requestAnimationFrame(() => (t.dataset.ready = "true"));
    };
    place();
    const watch = new ResizeObserver(place);
    if (root.current) watch.observe(root.current);
    return () => watch.disconnect();
  }, [value, options.length]);
  const move = (by: number) => {
    const i = options.findIndex((o) => o.value === value);
    const next = options[(i + by + options.length) % options.length];
    onChange(next.value);
    requestAnimationFrame(() => root.current?.querySelector<HTMLElement>('[aria-checked="true"]')?.focus());
  };
  return (
    <div ref={root} role="radiogroup" aria-label={label} className={`seg ${size === "sm" ? "sm" : ""} ${bare ? "bare" : ""} ${className}`}>
      <span ref={thumb} className="thumb" aria-hidden="true" />
      {options.map((o, i) => {
        const on = o.value === value;
        return (
          <button
            key={o.value}
            type="button"
            role="radio"
            aria-checked={on}
            tabIndex={on || (value === "" && i === 0) ? 0 : -1}
            onClick={() => onChange(o.value)}
            onKeyDown={(e) => {
              const by = e.key === "ArrowRight" || e.key === "ArrowDown" ? 1 : e.key === "ArrowLeft" || e.key === "ArrowUp" ? -1 : 0;
              if (!by) return;
              e.preventDefault();
              e.stopPropagation();
              move(by);
            }}
          >
            {o.icon}
            <span>{o.label}</span>
          </button>
        );
      })}
    </div>
  );
}

/**
 * A numeric field that shows a formatted value at rest and commits on Enter
 * or blur. While focused it holds the user's text and ignores outside updates.
 */
export function NumberField({
  value,
  format,
  onCommit,
  label,
  testId,
  disabled,
  className = "",
  width = "5.4em",
  answer,
}: {
  value: number;
  format: (v: number) => string;
  onCommit: (v: number) => void;
  label: string;
  testId?: string;
  disabled?: boolean;
  className?: string;
  width?: string;
  answer?: boolean;
}) {
  const [draft, setDraft] = useState<string | null>(null);
  const ref = useRef<HTMLInputElement>(null);
  const shown = format(value);
  const commit = () => {
    if (draft === null) return;
    const v = Number(draft.replace(",", ".").trim());
    setDraft(null);
    if (draft.trim() !== "" && Number.isFinite(v) && draft.trim() !== shown) onCommit(v);
  };
  return (
    <input
      ref={ref}
      type="text"
      inputMode="decimal"
      autoComplete="off"
      aria-label={label}
      data-testid={testId}
      data-answer={answer ? "" : undefined}
      disabled={disabled}
      value={draft ?? shown}
      style={{ width }}
      className={`field num text-right ${className}`}
      onFocus={(e) => {
        setDraft(shown);
        // Select after the click settles, but only if the field still has focus:
        // selecting a field that was already left would pull focus back into it.
        const el = e.target;
        requestAnimationFrame(() => {
          if (document.activeElement === el) el.select();
        });
      }}
      onChange={(e) => setDraft(e.target.value)}
      onBlur={commit}
      onKeyDown={(e) => {
        e.stopPropagation();
        if (e.key === "Enter") {
          commit();
          ref.current?.blur();
        } else if (e.key === "Escape") {
          setDraft(null);
          requestAnimationFrame(() => ref.current?.blur());
        }
      }}
    />
  );
}

/** A name that can be dragged sideways to change the number it labels. Shift is finer, Alt ignores the step. */
export function Scrub({ value, step, min = -Infinity, onChange, onEnd, children, className = "" }: { value: number; step: number; min?: number; onChange: (v: number) => void; onEnd: () => void; children: ReactNode; className?: string }) {
  const from = useRef<{ x: number; v: number } | null>(null);
  return (
    <span
      className={`scrub ${className}`}
      onPointerDown={(e) => {
        if (e.button !== 0) return;
        e.currentTarget.setPointerCapture(e.pointerId);
        from.current = { x: e.clientX, v: value };
      }}
      onPointerMove={(e) => {
        const f = from.current;
        if (!f || Math.abs(e.clientX - f.x) < 3) return;
        const raw = f.v + ((e.clientX - f.x) / 12) * step * (e.shiftKey ? 0.1 : 1);
        const grain = e.shiftKey ? step / 10 : step / 2;
        const next = Math.max(min, e.altKey ? raw : Math.round(raw / grain) * grain);
        if (next !== value) onChange(next);
      }}
      onPointerUp={() => {
        if (from.current) onEnd();
        from.current = null;
      }}
      onPointerCancel={() => {
        from.current = null;
      }}
    >
      {children}
    </span>
  );
}

/** Text field that commits on Enter or blur and can be cancelled with Escape. */
export function TextField({
  value,
  onCommit,
  label,
  testId,
  className = "",
  placeholder,
  invalid,
  live,
  style,
}: {
  value: string;
  onCommit: (v: string) => void;
  label: string;
  testId?: string;
  className?: string;
  placeholder?: string;
  invalid?: boolean;
  /** Commit on every keystroke as well. */
  live?: boolean;
  style?: CSSProperties;
}) {
  const [draft, setDraft] = useState<string | null>(null);
  const ref = useRef<HTMLInputElement>(null);
  const commit = () => {
    if (draft !== null && draft !== value) onCommit(draft);
    setDraft(null);
  };
  return (
    <input
      ref={ref}
      type="text"
      autoComplete="off"
      autoCapitalize="off"
      spellCheck={false}
      aria-label={label}
      aria-invalid={invalid || undefined}
      data-testid={testId}
      placeholder={placeholder}
      value={draft ?? value}
      style={style}
      className={`field ${className}`}
      onFocus={() => setDraft(value)}
      onChange={(e) => {
        setDraft(e.target.value);
        if (live) onCommit(e.target.value);
      }}
      onBlur={commit}
      onKeyDown={(e) => {
        e.stopPropagation();
        if (e.key === "Enter") {
          commit();
          ref.current?.blur();
        } else if (e.key === "Escape") {
          if (live && draft !== null) onCommit(value);
          setDraft(null);
          requestAnimationFrame(() => ref.current?.blur());
        }
      }}
    />
  );
}

export function Toggle({ checked, onChange, label, testId }: { checked: boolean; onChange: (v: boolean) => void; label: string; testId?: string }) {
  return (
    <button type="button" role="switch" aria-checked={checked} data-testid={testId} onClick={() => onChange(!checked)} className="flex min-h-[2.75em] w-full cursor-pointer items-center justify-between gap-3 text-left">
      <span>{label}</span>
      <span className="switch" aria-hidden="true" />
    </button>
  );
}

export function Slider({
  value,
  min,
  max,
  step,
  onChange,
  onEnd,
  label,
  testId,
}: {
  value: number;
  min: number;
  max: number;
  step: number;
  onChange: (v: number) => void;
  onEnd?: () => void;
  label: string;
  testId?: string;
}) {
  const part = max > min ? Math.max(0, Math.min(1, (value - min) / (max - min))) : 0;
  return (
    <input
      type="range"
      aria-label={label}
      data-testid={testId}
      min={min}
      max={max}
      step={step}
      value={value}
      // The filled part ends under the centre of the 18px thumb.
      style={{ "--at": `calc(${part * 100}% + ${9 - part * 18}px)` } as CSSProperties}
      onChange={(e) => onChange(Number(e.target.value))}
      onPointerUp={onEnd}
      onKeyUp={onEnd}
    />
  );
}

/** A slider under its name, with the current value at the far end of the line. */
export function Dial({ name, reading, ...slider }: { name: ReactNode; reading: ReactNode } & Parameters<typeof Slider>[0]) {
  return (
    <div className="py-0.5">
      <div className="flex items-baseline justify-between gap-3">
        <span className="text-ink-2">{name}</span>
        <span className="num font-medium">{reading}</span>
      </div>
      <Slider {...slider} />
    </div>
  );
}

/** A part of the inspector. The heading folds it away. */
export function Section({ title, aside, children, fold = true }: { title: string; aside?: ReactNode; children: ReactNode; fold?: boolean }) {
  const [open, setOpen] = useState(true);
  return (
    <section className="border-t border-rule px-4 py-3 first:border-t-0">
      <div className="flex min-h-8 items-center justify-between gap-2">
        {fold ? (
          <h3 className="min-w-0">
            <button type="button" aria-expanded={open} onClick={() => setOpen(!open)} className="group -ml-1 flex cursor-pointer items-center gap-1 rounded-md px-1 py-1 font-semibold">
              <span className="truncate">{title}</span>
              <ChevronDown size={14} strokeWidth={2} className={`shrink-0 text-ink-3 transition-transform duration-150 ${open ? "" : "-rotate-90"}`} />
            </button>
          </h3>
        ) : (
          <h3 className="truncate font-semibold">{title}</h3>
        )}
        {open && aside}
      </div>
      {open && <div className="pt-1.5">{children}</div>}
    </section>
  );
}

/** A label and its reading, set as one row of a measurement table. */
export function Readout({ label, value, unit, testId, hot }: { label: ReactNode; value: string; unit?: string; testId?: string; hot?: boolean }) {
  return (
    <div className="flex items-baseline justify-between gap-3 py-[0.3em]">
      <span className="text-ink-2">{label}</span>
      <span className={`num whitespace-nowrap ${hot ? "text-amber-ink" : "text-ink"}`}>
        <span data-testid={testId} data-answer="" className="text-[1.06em] font-semibold">
          {value}
        </span>
        {unit && <span className="ml-1 text-ink-3">{unit}</span>}
      </span>
    </div>
  );
}

/** The one reading a panel is about, set large. */
export function Headline({ label, value, unit, testId, hot }: { label: ReactNode; value: string; unit?: string; testId?: string; hot?: boolean }) {
  return (
    <div>
      <div className="text-ink-2">{label}</div>
      <div className={`flex items-baseline gap-1.5 ${hot ? "text-amber-ink" : ""}`}>
        <span data-testid={testId} data-answer="" className="reading text-[2.5em] leading-[1.1]">
          {value}
        </span>
        {unit && <span className="text-[1.1em] text-ink-3">{unit}</span>}
      </div>
    </div>
  );
}

/** Close on Escape or a click outside the referenced element. */
export function useDismiss(open: boolean, onClose: () => void) {
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!open) return;
    const key = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    const down = (e: PointerEvent) => {
      if (ref.current && !ref.current.contains(e.target as Node)) onClose();
    };
    window.addEventListener("keydown", key);
    window.addEventListener("pointerdown", down, true);
    return () => {
      window.removeEventListener("keydown", key);
      window.removeEventListener("pointerdown", down, true);
    };
  }, [open, onClose]);
  return ref;
}
