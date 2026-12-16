/**
 * The picture is the interface (spec B1.1, B1.2). The render, big, with every region of the
 * screen's template as a tappable part (the catalog's rects, scaled from 1280 by 800 to whatever
 * size the picture is drawn at), numbered as the list below numbers them. Hold the picture (a
 * finger, 300 ms) or hold Shift (a keyboard) to see the render from before; let go for after.
 * Changed areas are outlined: dashed for a draft's difference, solid for 2 s after an apply.
 */
import { type ReactNode, useEffect, useRef, useState } from "react";
import type { Rect } from "../api/types";
import { toPct } from "../lib/changed";
import { isTyping } from "../lib/editor-keys";
import { cn } from "../lib/utils";
import { PlainButton } from "./ui/button";

export interface Hotspot {
  id: string;
  /** The part's number, or a word for the top bar ("Bar"). */
  number: number | string;
  rect: Rect;
  /** "Part 2, Tiles". */
  label: string;
}

const HOLD_MS = 300;

export function ScreenPicture({
  src,
  before,
  alt,
  hotspots = [],
  selected,
  onPick,
  dashed = [],
  flash = [],
  lit = [],
  badge,
  shift = false,
  className,
  footer,
}: {
  src: string | null;
  /** The render from before; null when there is none yet. */
  before?: string | null;
  alt: string;
  hotspots?: Hotspot[];
  selected?: string | null;
  onPick?: (id: string) => void;
  /** A draft's changed areas. */
  dashed?: Rect[];
  /** What the last apply changed, for 2 s. */
  flash?: Rect[];
  /** Regions an option being edited affects. */
  lit?: string[];
  badge?: ReactNode;
  /** Holding Shift shows before (a desktop). */
  shift?: boolean;
  className?: string;
  footer?: ReactNode;
}) {
  const [holding, setHolding] = useState(false);
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const held = useRef(false);

  useEffect(() => {
    if (!shift) return;
    const down = (e: KeyboardEvent) => {
      if (e.key === "Shift" && !isTyping(e.target)) setHolding(true);
    };
    const up = (e: KeyboardEvent) => {
      if (e.key === "Shift") setHolding(false);
    };
    // Shift let go while the window was away: the next move of the mouse says so.
    const moved = (e: PointerEvent) => {
      if (!e.shiftKey) setHolding(false);
    };
    window.addEventListener("keydown", down);
    window.addEventListener("keyup", up);
    window.addEventListener("pointermove", moved);
    return () => {
      window.removeEventListener("keydown", down);
      window.removeEventListener("keyup", up);
      window.removeEventListener("pointermove", moved);
    };
  }, [shift]);

  const start = (e: React.PointerEvent) => {
    if (e.pointerType === "mouse" && e.button !== 0) return;
    held.current = false;
    if (timer.current) clearTimeout(timer.current);
    timer.current = setTimeout(() => {
      held.current = true;
      setHolding(true);
      navigator.vibrate?.(8);
    }, HOLD_MS);
  };
  const stop = () => {
    if (timer.current) clearTimeout(timer.current);
    timer.current = null;
    setHolding(false);
  };

  const showBefore = holding && before !== undefined;
  const shown = showBefore ? before : src;

  return (
    <div className={cn("grid gap-2", className)}>
      <div
        data-picture=""
        data-showing={showBefore ? "before" : "after"}
        className="relative w-full select-none overflow-hidden bg-black"
        style={{ aspectRatio: "1280 / 800", WebkitTouchCallout: "none" }}
        onPointerDown={start}
        onPointerUp={stop}
        onPointerCancel={stop}
        onPointerLeave={stop}
        onContextMenu={(e) => e.preventDefault()}
        // A hold is not a tap: the part under the finger does not open.
        onClickCapture={(e) => {
          if (held.current) {
            e.preventDefault();
            e.stopPropagation();
            held.current = false;
          }
        }}
      >
        {shown ? (
          <img src={shown} alt={showBefore ? `${alt}, before` : alt} draggable={false} className="pointer-events-none absolute inset-0 h-full w-full object-contain" />
        ) : showBefore ? (
          <p className="absolute inset-0 flex items-center justify-center p-4 text-center text-body font-bold text-white">No earlier version</p>
        ) : (
          <span aria-hidden className="skeleton absolute inset-0 bg-white/10" />
        )}
        {!showBefore &&
          dashed.map((r, i) => {
            const p = toPct(r);
            return (
              <span
                key={`d${i}`}
                data-changed=""
                aria-hidden
                className="pointer-events-none absolute border-[3px] border-dashed border-accent bg-black/40"
                style={{ left: `${p.left}%`, top: `${p.top}%`, width: `${p.width}%`, height: `${p.height}%` }}
              />
            );
          })}
        {!showBefore &&
          flash.map((r, i) => {
            const p = toPct(r);
            return (
              <span
                key={`f${i}`}
                data-flash=""
                aria-hidden
                className="v-flash pointer-events-none absolute border-4 border-accent"
                style={{ left: `${p.left}%`, top: `${p.top}%`, width: `${p.width}%`, height: `${p.height}%` }}
              />
            );
          })}
        {!showBefore &&
          hotspots.map((h) => {
            const p = toPct(h.rect);
            const on = selected === h.id;
            const glow = lit.includes(h.id);
            return (
              <PlainButton
                key={h.id}
                data-region={h.id}
                aria-label={h.label}
                aria-pressed={on}
                onClick={() => onPick?.(h.id)}
                className={cn(
                  "absolute block border-solid focus-visible:outline-offset-0",
                  on ? "border-[3px] border-white bg-accent/20" : glow ? "border-[3px] border-accent bg-accent/10" : "border-2 border-accent",
                )}
                style={{ left: `${p.left}%`, top: `${p.top}%`, width: `${p.width}%`, height: `${p.height}%` }}
              >
                <span className={cn("absolute left-0 top-0 px-1.5 text-label leading-5", on ? "bg-white text-black" : "bg-accent text-black")}>{h.number}</span>
              </PlainButton>
            );
          })}
        {badge && <span className="pointer-events-none absolute left-2 top-2">{badge}</span>}
        {showBefore && <span className="pointer-events-none absolute left-2 top-2 bg-white px-2 py-0.5 text-label text-black">Before</span>}
      </div>
      {footer}
    </div>
  );
}
