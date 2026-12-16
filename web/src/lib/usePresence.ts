/**
 * Keep a closing overlay on screen long enough to leave: `shown` stays true
 * for `ms` after `open` turns false, with `leaving` set, so the panel can play its
 * exit. Reduced motion shortens the wait to a 120 ms fade.
 */
import { useEffect, useState } from "react";

export function usePresence(open: boolean, ms: number): { shown: boolean; leaving: boolean } {
  const [shown, setShown] = useState(open);
  useEffect(() => {
    if (open) {
      setShown(true);
      return;
    }
    const reduced = window.matchMedia?.("(prefers-reduced-motion: reduce)").matches;
    const t = setTimeout(() => setShown(false), reduced ? 120 : ms);
    return () => clearTimeout(t);
  }, [open, ms]);
  return { shown: open || shown, leaving: !open && shown };
}
