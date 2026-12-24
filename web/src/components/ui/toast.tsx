/**
 * What just happened, in a yellow block above the dock: "Applied to 2 screens", with Undo for
 * 10 seconds. An error is a red block and stays until dismissed. On a phone with a sheet open it
 * sits at the top: at the bottom it lay over the sheet's own Apply.
 */
import { createContext, useCallback, useContext, useMemo, useRef, useState } from "react";
import { useOverlayOpen } from "../../lib/overlays";
import { useIsPhone } from "../../lib/useBreakpoint";
import { cn } from "../../lib/utils";
import { Close } from "../icons";

type Tone = "ok" | "error";
export interface ToastOptions {
  action?: { label: string; onClick: () => void };
  sticky?: boolean;
  durationMs?: number;
}
interface Item extends ToastOptions {
  id: number;
  text: string;
  tone: Tone;
}

const Ctx = createContext<{ show: (text: string, tone?: Tone, o?: ToastOptions) => void }>({
  show: () => {},
});

export function ToastProvider({ children }: { children: React.ReactNode }) {
  const [items, setItems] = useState<Item[]>([]);
  const serial = useRef(0);
  const drop = useCallback((id: number) => setItems((p) => p.filter((t) => t.id !== id)), []);

  const show = useCallback(
    (text: string, tone: Tone = "ok", o: ToastOptions = {}) => {
      const id = ++serial.current;
      // One confirmation at a time: a newer "Applied" replaces the older one.
      setItems((prev) => [...prev.filter((t) => t.tone === "error" || t.sticky), { id, text, tone, ...o }]);
      if (tone === "ok" && !o.sticky) setTimeout(() => drop(id), o.durationMs ?? (o.action ? 10_000 : 3_000));
    },
    [drop],
  );
  const value = useMemo(() => ({ show }), [show]);
  const phone = useIsPhone();
  const over = useOverlayOpen() && phone;

  return (
    <Ctx.Provider value={value}>
      {children}
      <div
        className={cn(
          "pointer-events-none fixed inset-x-0 z-toast flex flex-col items-center gap-2 px-4",
          over ? "top-0 pt-[calc(var(--m-safe-top)+8px)]" : "bottom-0 pb-[calc(var(--bottom-nav-h)+8px)] md:pb-6",
        )}
        role="status"
        aria-live="polite"
      >
        {items.map((t) => (
          <div
            key={t.id}
            data-toast={t.tone}
            className={cn(
              "m-pop pointer-events-auto flex w-full max-w-md items-center gap-3 py-1 pl-4 pr-1 text-body font-bold",
              t.tone === "error" ? "bg-red text-white" : "bg-yellow text-ink",
            )}
          >
            <span className="min-w-0 flex-1 py-2">{t.text}</span>
            {t.action && (
              <button
                type="button"
                className="press min-h-[44px] shrink-0 px-3 underline underline-offset-4"
                onClick={() => {
                  t.action!.onClick();
                  drop(t.id);
                }}
              >
                {t.action.label}
              </button>
            )}
            <button
              type="button"
              aria-label="Dismiss"
              onClick={() => drop(t.id)}
              className="press flex h-11 w-11 shrink-0 items-center justify-center"
            >
              <Close className="h-4 w-4" />
            </button>
          </div>
        ))}
      </div>
    </Ctx.Provider>
  );
}

export const useToast = () => useContext(Ctx);
