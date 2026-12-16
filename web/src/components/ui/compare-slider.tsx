/**
 * Before and after, one over the other, with a divider you drag (spec B2: History "tap, compare
 * slider"). The panel's own slider, not a native range: a `role="slider"` handle that takes a
 * finger, a mouse, and the arrow keys, Home and End.
 */
import { type KeyboardEvent, type PointerEvent, type ReactNode, useRef, useState } from "react";

export function CompareSlider({ before, after, label }: { before: ReactNode; after: ReactNode; label: string }) {
  const [at, setAt] = useState(50);
  const box = useRef<HTMLDivElement>(null);
  const fromPointer = (e: PointerEvent) => {
    const r = box.current?.getBoundingClientRect();
    if (!r) return;
    setAt(Math.min(100, Math.max(0, ((e.clientX - r.left) / r.width) * 100)));
  };
  const onKey = (e: KeyboardEvent) => {
    const by = e.shiftKey ? 25 : 5;
    const next =
      e.key === "ArrowLeft" || e.key === "ArrowDown" ? at - by : e.key === "ArrowRight" || e.key === "ArrowUp" ? at + by : e.key === "Home" ? 0 : e.key === "End" ? 100 : null;
    if (next === null) return;
    e.preventDefault();
    setAt(Math.min(100, Math.max(0, next)));
  };
  return (
    <div
      ref={box}
      className="relative w-full touch-none select-none overflow-hidden bg-black"
      style={{ aspectRatio: "1280 / 800" }}
      onPointerDown={(e) => {
        (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
        fromPointer(e);
      }}
      onPointerMove={(e) => e.buttons && fromPointer(e)}
    >
      <div className="absolute inset-0">{after}</div>
      <div className="absolute inset-0" style={{ clipPath: `inset(0 ${100 - at}% 0 0)` }}>
        {before}
      </div>
      <div
        role="slider"
        tabIndex={0}
        aria-label={label}
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={Math.round(at)}
        aria-valuetext={`${Math.round(at)}% before`}
        onKeyDown={onKey}
        className="absolute inset-y-0 w-11 -translate-x-1/2 cursor-ew-resize focus-visible:outline-none"
        style={{ left: `${at}%` }}
      >
        <span className="absolute inset-y-0 left-1/2 w-1 -translate-x-1/2 bg-accent" />
        <span className="absolute left-1/2 top-1/2 flex h-11 w-11 -translate-x-1/2 -translate-y-1/2 items-center justify-center bg-accent text-label text-black">
          {"<>"}
        </span>
      </div>
      <span className="pointer-events-none absolute bottom-0 left-0 bg-black px-2 py-0.5 text-label text-white">Before</span>
      <span className="pointer-events-none absolute bottom-0 right-0 bg-yellow px-2 py-0.5 text-label text-ink">After</span>
    </div>
  );
}
