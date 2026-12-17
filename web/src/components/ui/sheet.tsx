/**
 * Sheet: the form and action surface. On a phone a bottom sheet that rises above the dock on
 * the drawer curve and follows the visual viewport, so the keyboard never covers a field;
 * drag it down by its bar, or by its content once that is at the top, to dismiss it. From
 * 768 px a centred card. Back, Escape, the scrim and Close all close it, the top one first.
 * It ends in an explicit Apply (the caller's button, `type="submit"` with `onSubmit`, so Enter
 * in a field presses it); `dirty` asks before throwing an edit away, whichever way out is taken.
 *
 * `closeOnBack={false}` for a sheet whose open state is the URL (`?screen=`): Back already
 * closes it.
 */
import { type CSSProperties, useCallback, useEffect, useId, useRef } from "react";
import { attachSheetDrag } from "../../lib/sheet-drag";
import { useIsPhone } from "../../lib/useBreakpoint";
import { useCloseOnBack } from "../../lib/useCloseOnBack";
import { useFocusTrap } from "../../lib/useFocusTrap";
import { useUnsaved } from "../../lib/useUnsaved";
import { useOverlayLayer } from "../../lib/useOverlayLayer";
import { usePresence } from "../../lib/usePresence";
import { cn } from "../../lib/utils";
import { useVisibleBox } from "../../lib/visual-viewport";
import { Close } from "../icons";

const KEYBOARD_PX = 80;

export function Sheet({
  open,
  onClose,
  title,
  children,
  footer,
  closeOnBack = true,
  dirty = false,
  variant = "bottom",
  wide = false,
  onSubmit,
}: {
  open: boolean;
  onClose: () => void;
  title: React.ReactNode;
  children: React.ReactNode;
  /** The sheet's Apply row, kept in view under a scrolling body. */
  footer?: React.ReactNode;
  closeOnBack?: boolean;
  /** An edit would be lost: ask first. */
  dirty?: boolean;
  /** "card": a centred question on a phone too. */
  variant?: "bottom" | "card";
  /** From 768 px a wider card (48 rem): for a picture that must be big (fitting a screen). */
  wide?: boolean;
  /** Enter in a field, or the footer's submit button. */
  onSubmit?: () => void;
}) {
  const panelRef = useRef<HTMLDivElement>(null);
  const stripRef = useRef<HTMLDivElement>(null);
  const titleId = useId();
  const phone = useIsPhone();
  const card = variant === "card";
  const { shown, leaving } = usePresence(open, card || !phone ? 140 : 240);

  const edited = open && dirty;
  const mayLeave = useUnsaved(edited);
  const tryClose = useCallback(async () => {
    if (await mayLeave()) onClose();
  }, [mayLeave, onClose]);

  const { dismissible } = useOverlayLayer(open, () => void tryClose());
  const box = useVisibleBox(open && phone);
  useCloseOnBack(open, () => void tryClose(), closeOnBack || edited, edited);
  useFocusTrap(panelRef, open);

  const drags = open && phone && !card;
  useEffect(() => {
    const panel = panelRef.current;
    if (!drags || !panel) return;
    // With an edit in it the sheet comes back up, and asks.
    return attachSheetDrag(panel, { strip: stripRef.current, onDismiss: () => void tryClose(), stays: edited, leaveMs: 240 });
  }, [drags, edited, tryClose]);

  if (!shown) return null;
  const keyboard =
    !!box && typeof window !== "undefined" && window.innerHeight - box.top - box.height > KEYBOARD_PX;
  const clear = phone && !card ? (keyboard ? "0px" : "var(--bottom-nav-h)") : "0px";
  const frame = {
    ...(box
      ? { top: box.top, height: box.height, bottom: "auto", "--sheet-vh": `${box.height}px` }
      : { top: 0, bottom: 0 }),
    "--sheet-clear": clear,
  } as unknown as CSSProperties;

  const inside = (
    <>
      <div className="min-h-0 flex-1 overflow-y-auto overscroll-contain px-4 pb-4 pt-4">{children}</div>
      {footer && <div className="shrink-0 border-t-2 border-ink bg-paper px-4 py-3">{footer}</div>}
    </>
  );

  return (
    <div
      data-surface=""
      aria-hidden={leaving || undefined}
      {...(leaving ? ({ inert: "" } as Record<string, string>) : {})}
      className={cn("fixed inset-x-0 z-modal flex justify-center md:items-center", card ? "items-center" : "items-end")}
      style={frame}
    >
      <button
        type="button"
        tabIndex={-1}
        aria-label="Close"
        className={cn("absolute inset-0 cursor-default touch-none bg-black/60", leaving ? "m-fade-out" : "m-fade")}
        onClick={() => dismissible() && void tryClose()}
      />
      <div
        ref={panelRef}
        role="dialog"
        aria-modal="true"
        aria-labelledby={titleId}
        tabIndex={-1}
        className={cn(
          "relative flex flex-col bg-paper text-ink outline-none",
          card
            ? "max-h-[calc(var(--sheet-vh,100dvh)-2rem)] w-[calc(100%-2rem)] border-2 border-ink"
            : "mb-[var(--sheet-clear)] max-h-[calc(var(--sheet-vh,100dvh)-var(--m-safe-top)-var(--sheet-clear)-8px)] w-full",
          "md:mb-0 md:max-h-[88vh] md:w-full md:border-2 md:border-ink",
          wide ? "md:max-w-3xl" : "md:max-w-lg",
          !phone || card ? (leaving ? "m-card-out" : "m-card-in") : leaving ? "m-sheet-out" : "m-sheet-in",
        )}
      >
        <div ref={stripRef} className="shrink-0 bg-black text-white">
          {!card && (
            <div aria-hidden className="flex h-5 items-center justify-center md:hidden">
              <span className="h-1 w-10 bg-white/50" />
            </div>
          )}
          <div className={cn("flex items-center justify-between gap-3 pb-1.5 pl-4 pr-1.5", card || !phone ? "pt-1.5" : "")}>
            <h2 id={titleId} className="min-w-0 text-title font-bold">
              {title}
            </h2>
            <button
              type="button"
              aria-label="Close"
              onClick={() => void tryClose()}
              className="press flex h-11 w-11 shrink-0 items-center justify-center text-white hover:bg-white/10"
            >
              <Close />
            </button>
          </div>
        </div>
        {onSubmit ? (
          <form
            noValidate
            className="contents"
            onSubmit={(e) => {
              e.preventDefault();
              onSubmit();
            }}
          >
            {inside}
          </form>
        ) : (
          inside
        )}
      </div>
    </div>
  );
}
