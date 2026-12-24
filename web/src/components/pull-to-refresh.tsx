/**
 * Pull to refresh on the Screens list (phones): arms only at the top after 16 px, off under
 * sheets and while a drag is on, refetches without reloading, and says how it went. The
 * gesture's rules are in lib/pull.
 */
import { useQueryClient } from "@tanstack/react-query";
import { useEffect, useRef, useState } from "react";
import { dragBusy } from "../lib/drag";
import { attachPull, MAX_PULL, overlayOpen, type PullResult, pullResult } from "../lib/pull";
import { Refresh } from "./icons";

type Phase =
  | { kind: "idle" }
  | { kind: "pulling"; distance: number }
  | { kind: "refreshing" }
  | { kind: "done"; said: PullResult };

const WORDS: Record<PullResult, string> = { updated: "Updated", offline: "Offline", failed: "Couldn't refresh" };

export function PullToRefresh({ targetId = "scroll-root" }: { targetId?: string }) {
  const qc = useQueryClient();
  const [phase, setPhase] = useState<Phase>({ kind: "idle" });
  const busy = useRef(false);

  useEffect(() => {
    const el = document.getElementById(targetId);
    if (!el || window.matchMedia("(hover: hover) and (pointer: fine)").matches) return;
    let hide: ReturnType<typeof setTimeout> | undefined;
    const refresh = async () => {
      if (busy.current) return;
      busy.current = true;
      setPhase({ kind: "refreshing" });
      try {
        await qc.refetchQueries({ type: "active" }).catch(() => undefined);
      } finally {
        const failed = qc
          .getQueryCache()
          .findAll({ type: "active" })
          .some((q) => q.state.status === "error");
        setPhase({ kind: "done", said: pullResult(navigator.onLine !== false, failed) });
        busy.current = false;
        clearTimeout(hide);
        hide = setTimeout(() => setPhase((p) => (p.kind === "done" ? { kind: "idle" } : p)), 1400);
      }
    };
    const detach = attachPull(el, {
      canArm: () => !busy.current && !overlayOpen(document),
      scrollTop: () => el.scrollTop,
      paused: dragBusy,
      onPull: (distance) => setPhase({ kind: "pulling", distance }),
      onRelease: (go) => (go ? void refresh() : setPhase({ kind: "idle" })),
    });
    return () => {
      detach();
      clearTimeout(hide);
    };
  }, [qc, targetId]);

  if (phase.kind === "idle") return null;
  const pulled = phase.kind === "pulling" ? phase.distance : MAX_PULL / 2;
  return (
    <div
      className="pointer-events-none fixed inset-x-0 z-bar flex justify-center md:hidden"
      style={{ top: "calc(var(--m-safe-top) + var(--m-header-h) + 8px)", transform: `translateY(${Math.round(pulled / 2)}px)` }}
    >
      {phase.kind === "done" ? (
        <output className="bg-black px-3 py-1.5 text-small font-bold text-white">{WORDS[phase.said]}</output>
      ) : (
        <span className="flex h-10 w-10 items-center justify-center bg-black text-white" aria-label={phase.kind === "refreshing" ? "Refreshing" : undefined}>
          <Refresh
            className={phase.kind === "refreshing" ? "h-5 w-5 animate-spin motion-reduce:animate-none" : "h-5 w-5"}
            style={phase.kind === "pulling" ? { transform: `rotate(${pulled * 3}deg)` } : undefined}
          />
        </span>
      )}
    </div>
  );
}
