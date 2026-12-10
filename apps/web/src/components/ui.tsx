"use client";

import { useEffect, useRef, useState, type ButtonHTMLAttributes, type ReactNode } from "react";

/** Square icon button with a tooltip that also names it for screen readers. */
export function IconButton({
  label,
  shortcut,
  pressed,
  below,
  small,
  children,
  ...rest
}: {
  label: string;
  shortcut?: string;
  pressed?: boolean;
  below?: boolean;
  small?: boolean;
  children: ReactNode;
} & ButtonHTMLAttributes<HTMLButtonElement>) {
  return (
    <button type="button" aria-label={label} aria-pressed={pressed} className={`icon-btn has-tip ${small ? "sm" : ""}`} {...rest}>
      {children}
      <span className={`tip ${below ? "below" : ""}`} aria-hidden="true">
        {label}
        {shortcut && <kbd>{shortcut}</kbd>}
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
}: {
  value: T;
  options: { value: T; label: string }[];
  onChange: (v: T) => void;
  label: string;
  size?: "sm" | "md";
}) {
  return (
    <div role="radiogroup" aria-label={label} className="inline-flex rounded-[10px] bg-well p-[3px]">
      {options.map((o) => {
        const on = o.value === value;
        return (
          <button
            key={o.value}
            type="button"
            role="radio"
            aria-checked={on}
            onClick={() => onChange(o.value)}
            className={`${size === "sm" ? "min-h-[1.9em] px-[0.7em] text-[0.93em]" : "min-h-[2.2em] px-[0.95em]"} rounded-[8px] font-medium transition-[background-color,color] duration-150 ${
              on ? "bg-raised text-ink shadow-[0_0_0_1px_var(--rule),0_1px_2px_rgba(15,23,42,0.08)]" : "text-ink-2 hover:text-ink"
            }`}
          >
            {o.label}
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
  width = "5.2em",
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
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      data-testid={testId}
      onClick={() => onChange(!checked)}
      className="group flex min-h-[2.6em] w-full items-center justify-between gap-3 rounded-lg px-1 text-left"
    >
      <span>{label}</span>
      <span className={`relative h-[1.35em] w-[2.4em] shrink-0 rounded-full transition-colors duration-150 ${checked ? "bg-ink" : "bg-rule-strong"}`} aria-hidden="true">
        <span
          className="absolute left-[0.18em] top-[0.18em] h-[1em] w-[1em] rounded-full bg-raised transition-transform duration-150 ease-out"
          style={{ transform: checked ? "translateX(1.04em)" : "none" }}
        />
      </span>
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
  return (
    <input
      type="range"
      aria-label={label}
      data-testid={testId}
      min={min}
      max={max}
      step={step}
      value={value}
      onChange={(e) => onChange(Number(e.target.value))}
      onPointerUp={onEnd}
      onKeyUp={onEnd}
    />
  );
}

export function Section({ title, aside, children }: { title: string; aside?: ReactNode; children: ReactNode }) {
  return (
    <section className="border-t border-rule px-4 py-3.5 first:border-t-0">
      <div className="mb-2.5 flex items-center justify-between gap-2">
        <h3 className="text-[0.93em] font-semibold text-ink">{title}</h3>
        {aside}
      </div>
      {children}
    </section>
  );
}

/** A label and its reading, set as one row of a measurement table. */
export function Readout({ label, value, unit, testId, hot }: { label: ReactNode; value: string; unit?: string; testId?: string; hot?: boolean }) {
  return (
    <div className="flex items-baseline justify-between gap-3 py-[0.28em]">
      <span className="text-ink-2">{label}</span>
      <span className={`num whitespace-nowrap ${hot ? "text-amber-ink" : "text-ink"}`}>
        <span data-testid={testId} data-answer="" className="text-[1.08em] font-medium">
          {value}
        </span>
        {unit && <span className="ml-1 text-ink-3">{unit}</span>}
      </span>
    </div>
  );
}

/** True once mounted on the client: for content that must not be server-rendered. */
export function useMounted() {
  const [m, setM] = useState(false);
  useEffect(() => setM(true), []);
  return m;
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
