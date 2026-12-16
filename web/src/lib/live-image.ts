/**
 * A picture fetched again and again while it is on screen: the mirror at one frame a second.
 * It pauses when the tab is hidden (`visibilitychange`) and when the picture is scrolled out
 * of view, so a phone in a pocket costs the hub nothing. A new frame replaces the old only
 * once it has arrived: no flicker, and a failed fetch keeps the last good frame, marked.
 */
import { useEffect, useRef, useState } from "react";

export interface LiveImage {
  url: string | null;
  failed: boolean;
}

/** Should the loop fetch now? */
export const shouldPoll = (visible: boolean, onScreen: boolean, enabled: boolean) =>
  enabled && visible && onScreen;

export function useLiveImage(
  fetcher: () => Promise<Blob>,
  opts: { everyMs?: number; enabled?: boolean; deps?: unknown[] } = {},
): LiveImage & { ref: (el: Element | null) => void } {
  const { everyMs = 1000, enabled = true, deps = [] } = opts;
  const [img, setImg] = useState<LiveImage>({ url: null, failed: false });
  const [el, setEl] = useState<Element | null>(null);
  const [onScreen, setOnScreen] = useState(true);
  const [visible, setVisible] = useState(() => typeof document === "undefined" || document.visibilityState === "visible");
  const fetchRef = useRef(fetcher);
  fetchRef.current = fetcher;

  useEffect(() => {
    const on = () => setVisible(document.visibilityState === "visible");
    document.addEventListener("visibilitychange", on);
    return () => document.removeEventListener("visibilitychange", on);
  }, []);

  useEffect(() => {
    if (!el || typeof IntersectionObserver === "undefined") return;
    const io = new IntersectionObserver((e) => setOnScreen(e.some((x) => x.isIntersecting)));
    io.observe(el);
    return () => io.disconnect();
  }, [el]);

  useEffect(() => {
    if (!shouldPoll(visible, onScreen, enabled)) return;
    let stop = false;
    let timer: ReturnType<typeof setTimeout> | undefined;
    let last: string | null = null;
    const tick = async () => {
      const started = Date.now();
      try {
        const blob = await fetchRef.current();
        if (stop) return;
        const url = URL.createObjectURL(blob);
        setImg((prev) => {
          if (prev.url && prev.url !== last) URL.revokeObjectURL(prev.url);
          return { url, failed: false };
        });
        last = url;
      } catch {
        if (!stop) setImg((p) => ({ ...p, failed: true }));
      }
      if (!stop) timer = setTimeout(tick, Math.max(0, everyMs - (Date.now() - started)));
    };
    void tick();
    return () => {
      stop = true;
      clearTimeout(timer);
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [visible, onScreen, enabled, everyMs, ...deps]);

  return { ...img, ref: setEl };
}
