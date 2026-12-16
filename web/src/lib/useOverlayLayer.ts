/**
 * Register an open overlay: Escape closes it only while it is the top one, and
 * `dismissible()` tells a scrim or an outside tap whether it may close it now.
 */
import { useCallback, useEffect, useRef, useState } from "react";
import { nextOverlayId, overlays } from "./overlays";

export function useOverlayLayer(open: boolean, onClose: () => void) {
  const [id] = useState(nextOverlayId);
  const close = useRef(onClose);
  close.current = onClose;

  useEffect(() => {
    if (!open) return;
    overlays.push(id);
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape" && overlays.isTop(id)) {
        e.stopPropagation();
        close.current();
      }
    };
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("keydown", onKey);
      overlays.remove(id, Date.now());
    };
  }, [open, id]);

  const isTop = useCallback(() => overlays.isTop(id), [id]);
  /** A tap may close this overlay: it is on top, and no overlay left just now. */
  const dismissible = useCallback(() => overlays.isTop(id) && overlays.settled(Date.now()), [id]);
  return { isTop, dismissible };
}
