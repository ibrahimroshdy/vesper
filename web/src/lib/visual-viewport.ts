/**
 * The visual viewport: the part of the page a person can see. On a phone it ends
 * at the top of the keyboard while the layout viewport, which `fixed` follows,
 * still runs under it; a bottom sheet sized to the window puts its last rows
 * behind the keyboard. A sheet that reads this box stays above it.
 */
import { useEffect, useState } from "react";

export interface VisibleBox {
  top: number;
  height: number;
}

interface ViewportLike {
  offsetTop: number;
  height: number;
  scale: number;
}

/** The box, or null when pinch-zoomed: the box is then a small window into the page. */
export function boxOf(vv: ViewportLike | null | undefined): VisibleBox | null {
  if (!vv || vv.scale > 1.01) return null;
  return { top: Math.round(vv.offsetTop), height: Math.round(vv.height) };
}

export function useVisibleBox(enabled: boolean): VisibleBox | null {
  const [box, setBox] = useState<VisibleBox | null>(() =>
    enabled && typeof window !== "undefined" ? boxOf(window.visualViewport) : null,
  );
  useEffect(() => {
    const vv = window.visualViewport;
    if (!enabled || !vv) {
      setBox(null);
      return;
    }
    const update = () =>
      setBox((prev) => {
        const next = boxOf(vv);
        return prev && next && prev.top === next.top && prev.height === next.height ? prev : next;
      });
    update();
    vv.addEventListener("resize", update);
    vv.addEventListener("scroll", update);
    return () => {
      vv.removeEventListener("resize", update);
      vv.removeEventListener("scroll", update);
    };
  }, [enabled]);
  return box;
}
