/**
 * The service worker's life, as far as a person is concerned: "A new version is
 * ready, Reload". A new worker installs and waits; the page swaps to it when
 * the person says so. It used to take over and reload the page by itself, which
 * threw away whatever was on screen in the middle of a form.
 */
import { useSyncExternalStore } from "react";

let waiting: ServiceWorker | null = null;
const listeners = new Set<() => void>();

function setWaiting(next: ServiceWorker | null) {
  waiting = next;
  for (const l of listeners) l();
}

export function registerWorker(): void {
  if (!("serviceWorker" in navigator)) return;
  let asked = false;
  const onAsk = () => {
    asked = true;
  };
  window.addEventListener("vesper:apply-update", onAsk);
  // Only a swap the person asked for reloads. The first install also changes the
  // controller, and reloading for that would cost a page load for nothing.
  navigator.serviceWorker.addEventListener("controllerchange", () => {
    if (!asked) return;
    asked = false;
    window.location.reload();
  });
  window.addEventListener("load", () => {
    // Fail quietly: an environment that refuses workers still gets the full app.
    navigator.serviceWorker
      .register("/sw.js")
      .then((reg) => {
        const watch = (worker: ServiceWorker | null) => {
          worker?.addEventListener("statechange", () => {
            if (worker.state === "installed" && navigator.serviceWorker.controller)
              setWaiting(worker);
          });
        };
        if (reg.waiting && navigator.serviceWorker.controller) setWaiting(reg.waiting);
        watch(reg.installing);
        reg.addEventListener("updatefound", () => watch(reg.installing));
        void reg.update();
        // A newer build is checked for on every return to the foreground.
        document.addEventListener("visibilitychange", () => {
          if (document.visibilityState === "visible") void reg.update();
        });
      })
      .catch(() => {});
  });
}

export function applyUpdate(): void {
  window.dispatchEvent(new Event("vesper:apply-update"));
  waiting?.postMessage({ type: "SKIP_WAITING" });
}

export function useUpdateReady(): boolean {
  return useSyncExternalStore(
    (l) => {
      listeners.add(l);
      return () => {
        listeners.delete(l);
      };
    },
    () => waiting !== null,
    () => false,
  );
}
