/**
 * A dialog keeps the keyboard. While it's open, Tab cycles inside it and
 * never wanders behind the scrim; when it closes, focus returns to whatever
 * opened it. Without this a keyboard or screen-reader user is dropped into
 * the page underneath with no way back.
 *
 * On a touch screen focus goes to the dialog itself rather than its first
 * field: focusing an input there opens the keyboard over the form you have not
 * read yet.
 */
import { type RefObject, useEffect } from "react";

const FOCUSABLE =
  'a[href],button:not([disabled]),input:not([disabled]),select:not([disabled]),textarea:not([disabled]),[tabindex]:not([tabindex="-1"])';

const coarse = () =>
  typeof window !== "undefined" && window.matchMedia?.("(pointer: coarse)").matches === true;

export function useFocusTrap(ref: RefObject<HTMLElement | null>, open: boolean) {
  useEffect(() => {
    if (!open) return;
    const root = ref.current;
    const restoreTo = document.activeElement as HTMLElement | null;
    const visible = () =>
      Array.from(root?.querySelectorAll<HTMLElement>(FOCUSABLE) ?? []).filter(
        (el) => el.offsetParent !== null,
      );

    // Move focus in: a control already asking for it (autoFocus), else the first
    // control that is not just the way out, else the dialog itself. A touch screen
    // always takes the dialog: a focused field raises the keyboard, and a focused
    // button draws a ring nobody asked for.
    if (!root?.contains(document.activeElement)) {
      const first = visible().find((el) => !el.matches('[aria-label="Close"]'));
      if (first && !coarse()) first.focus();
      else root?.focus?.();
    }

    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Tab" || !root) return;
      const items = visible();
      if (items.length === 0) {
        e.preventDefault();
        return;
      }
      const firstEl = items[0]!;
      const lastEl = items[items.length - 1]!;
      if (e.shiftKey && (document.activeElement === firstEl || document.activeElement === root)) {
        e.preventDefault();
        lastEl.focus();
      } else if (!e.shiftKey && document.activeElement === lastEl) {
        e.preventDefault();
        firstEl.focus();
      }
    };

    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("keydown", onKey);
      // Never steal focus from whatever a tap outside has just moved it to.
      const now = document.activeElement;
      if (!now || now === document.body || root?.contains(now)) restoreTo?.focus?.();
    };
  }, [open, ref]);
}
