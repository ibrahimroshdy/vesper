/**
 * The one surface every Select and Menu sits on (D10, in Vesper's look). A floating
 * panel pinned to its trigger from 768 px up; below that a bottom sheet with a
 * title and Done, which follows the visual viewport so the keyboard never covers
 * it, and which Back closes.
 *
 * Both are portalled and positioned against the viewport: every in-place panel
 * is one scrolling ancestor away from being clipped.
 *
 * Escape and an outside tap close the top overlay only, and focus returns to the
 * trigger. A tap on anything else that takes focus keeps it.
 */
import {
  type CSSProperties,
  type ReactNode,
  type RefObject,
  useCallback,
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import { createPortal } from "react-dom";
import {
  type Anchor,
  isNode,
  type PlaceOptions,
  placePanel,
  viewportChange,
} from "../../lib/floating";
import { attachSheetDrag } from "../../lib/sheet-drag";
import { useIsPhone } from "../../lib/useBreakpoint";
import { useCloseOnBack } from "../../lib/useCloseOnBack";
import { useFocusTrap } from "../../lib/useFocusTrap";
import { useOverlayLayer } from "../../lib/useOverlayLayer";
import { usePresence } from "../../lib/usePresence";
import { cn } from "../../lib/utils";
import { useVisibleBox } from "../../lib/visual-viewport";

export interface SurfaceProps {
  open: boolean;
  onClose: () => void;
  /** What the panel is pinned to, and where focus returns. */
  anchor: RefObject<HTMLElement | null>;
  /** The sheet's title, and the panel's accessible name. */
  title: string;
  align?: PlaceOptions["align"];
  width?: number;
  /** The trigger's width, but never narrower than this. */
  minWidth?: number;
  /** Height the desktop panel would like before it flips above its trigger. */
  wants?: number;
  /** Tab cycles inside (a Popover). A Select or Menu takes Tab as "leave" instead. */
  trap?: boolean;
  /** The child owns scrolling (a search box above a list). */
  ownScroll?: boolean;
  /** Keep one height while results change: a search box above a list. */
  fixedHeight?: boolean;
  /** Close by Done rather than by a pick. Hidden on the desktop panel. */
  doneLabel?: string;
  role?: "dialog" | "none";
  children: ReactNode;
}

export function Surface(props: SurfaceProps) {
  const phone = useIsPhone();
  // A phone's sheet stays a moment after closing, to leave on the drawer curve.
  const { shown, leaving } = usePresence(props.open && phone, 300);
  if (phone ? !shown : !props.open) return null;
  return createPortal(
    phone ? <BottomSheet {...props} leaving={leaving} /> : <FloatingPanel {...props} />,
    document.body,
  );
}

/**
 * Focus returns to the trigger, unless a tap outside has already moved it
 * somewhere. Looked at after the panel is gone: until then focus is still in it.
 */
function useReturnFocus(anchor: RefObject<HTMLElement | null>) {
  useLayoutEffect(
    () => () => {
      const to = anchor.current;
      setTimeout(() => {
        const now = document.activeElement;
        if (to?.isConnected && (!now || now === document.body)) to.focus();
      }, 0);
    },
    [anchor],
  );
}

function FloatingPanel({
  onClose,
  anchor,
  title,
  align,
  width,
  minWidth,
  wants,
  trap,
  ownScroll,
  role = "dialog",
  children,
}: SurfaceProps) {
  const panel = useRef<HTMLDivElement>(null);
  const measure = useCallback(() => {
    const r = anchor.current?.getBoundingClientRect();
    if (!r) return null;
    return placePanel(r, window.innerWidth, window.innerHeight, {
      align,
      width: width ?? (minWidth ? Math.max(r.width, minWidth) : undefined),
      wants,
    });
  }, [anchor, align, width, minWidth, wants]);
  // Measured during the first render, not after it: a panel hidden until a layout
  // effect places it cannot take focus when its contents ask for it on mount.
  const [pin, setPin] = useState<Anchor | null>(measure);
  const { isTop } = useOverlayLayer(true, onClose);
  useFocusTrap(panel, !!trap);
  useReturnFocus(anchor);

  const place = useCallback(() => setPin(measure()), [measure]);

  useEffect(() => {
    const inside = (t: EventTarget | null) =>
      isNode(t) && (!!panel.current?.contains(t) || !!anchor.current?.contains(t));
    const onDown = (e: Event) => {
      if (!inside(e.target) && isTop()) onClose();
    };
    /**
     * A fixed panel does not move with its trigger. It follows the trigger
     * rather than closing on a scroll, and only leaves once the trigger itself
     * has left the screen.
     */
    let frame = 0;
    const onMove = (e: Event) => {
      const what = viewportChange(
        inside(e.target),
        anchor.current?.getBoundingClientRect() ?? null,
        window.innerHeight,
      );
      if (what === "ignore") return;
      if (what === "close") return onClose();
      if (frame) return;
      frame = requestAnimationFrame(() => {
        frame = 0;
        place();
      });
    };
    // pointerdown, not click: it fires before focus moves.
    document.addEventListener("pointerdown", onDown);
    window.addEventListener("scroll", onMove, true);
    window.addEventListener("resize", onMove);
    return () => {
      if (frame) cancelAnimationFrame(frame);
      document.removeEventListener("pointerdown", onDown);
      window.removeEventListener("scroll", onMove, true);
      window.removeEventListener("resize", onMove);
    };
  }, [anchor, isTop, onClose, place]);

  return (
    <div
      ref={panel}
      data-surface=""
      // A picker keeps focus on its trigger's list, so it is not a dialog; it is still a
      // named landmark, because it is portalled out of every other one.
      role={role === "dialog" ? "dialog" : "region"}
      aria-label={title}
      tabIndex={-1}
      // z-[60]: above a Sheet (z-50) and the Drawer (z-40) it may have opened from.
      className="m-pop fixed z-overlay flex flex-col overflow-hidden border-2 border-ink bg-paper text-ink outline-none"
      style={
        pin
          ? {
              top: pin.top,
              bottom: pin.bottom,
              left: pin.left,
              width: pin.width,
              maxHeight: pin.maxH,
            }
          : { visibility: "hidden" }
      }
    >
      {ownScroll ? (
        children
      ) : (
        <div className="min-h-0 flex-1 overflow-y-auto overscroll-contain">{children}</div>
      )}
    </div>
  );
}

function BottomSheet({
  onClose,
  anchor,
  title,
  ownScroll,
  fixedHeight,
  doneLabel = "Done",
  leaving = false,
  children,
}: SurfaceProps & { leaving?: boolean }) {
  const panel = useRef<HTMLDivElement>(null);
  const strip = useRef<HTMLDivElement>(null);
  const titleId = useId();
  const live = !leaving;
  const box = useVisibleBox(live);
  const { dismissible } = useOverlayLayer(live, onClose);
  useCloseOnBack(live, onClose);
  useFocusTrap(panel, live);
  useReturnFocus(anchor);
  useEffect(() => {
    const el = panel.current;
    if (!live || !el) return;
    return attachSheetDrag(el, { strip: strip.current, onDismiss: onClose });
  }, [live, onClose]);

  // Above the dock (D33), unless the keyboard has taken its place.
  const keyboard = !!box && window.innerHeight - box.top - box.height > 80;
  const frame = {
    ...(box
      ? { top: box.top, height: box.height, "--sheet-vh": `${box.height}px` }
      : { top: 0, bottom: 0 }),
    "--sheet-clear": keyboard ? "8px" : "var(--bottom-nav-h)",
  } as unknown as CSSProperties;

  return (
    <div
      data-surface=""
      aria-hidden={leaving || undefined}
      {...(leaving ? ({ inert: "" } as Record<string, string>) : {})}
      className="fixed inset-x-0 z-overlay flex flex-col items-center justify-end"
      style={frame}
    >
      <button
        type="button"
        tabIndex={-1}
        aria-label="Close"
        className={cn(
          "absolute inset-0 cursor-default touch-none bg-black/60",
          leaving ? "m-fade-out" : "m-fade",
        )}
        onClick={() => dismissible() && onClose()}
      />
      <div
        ref={panel}
        role="dialog"
        aria-modal="true"
        aria-labelledby={titleId}
        tabIndex={-1}
        className={cn(
          "relative mb-[var(--sheet-clear)] flex w-full flex-col overflow-hidden border-t-2 border-ink bg-paper text-ink outline-none",
          leaving ? "m-sheet-out" : "m-sheet-in",
          fixedHeight
            ? "h-[calc(var(--sheet-vh,100dvh)-var(--m-safe-top)-var(--sheet-clear))]"
            : "max-h-[calc(var(--sheet-vh,100dvh)-var(--m-safe-top)-var(--sheet-clear))]",
        )}
      >
        <div ref={strip} className="bg-black text-white">
          <div aria-hidden className="flex h-5 items-center justify-center">
            <span className="h-1 w-10 bg-white/50" />
          </div>
          <div className="flex shrink-0 items-center justify-between gap-3 pb-2 pl-4 pr-2">
            <h2 id={titleId} className="min-w-0 text-title font-bold">
              {title}
            </h2>
            <button
              type="button"
              onClick={onClose}
              className="press min-h-[44px] shrink-0 bg-yellow px-4 text-body font-bold text-ink"
            >
              {doneLabel}
            </button>
          </div>
        </div>
        {ownScroll ? (
          children
        ) : (
          <div className="min-h-0 flex-1 overflow-y-auto overscroll-contain pb-2">{children}</div>
        )}
      </div>
    </div>
  );
}
