/**
 * "Are you sure?" in the panel's own voice: a promise and the app's
 * own card, never `window.confirm`. The button says what will happen; `tone="danger"` makes
 * the destructive choice look destructive. Escape, the scrim and Close all mean no.
 *
 *   const confirm = useConfirm();
 *   if (!(await confirm({ title: "Forget Kitchen?", tone: "danger", confirmLabel: "Forget" }))) return;
 */
import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState } from "react";
import { afterHistory } from "../../lib/useCloseOnBack";
import { Button } from "./button";
import { Sheet } from "./sheet";

export interface ConfirmRequest {
  title: string;
  /** The consequence, in a sentence. */
  body?: React.ReactNode;
  confirmLabel?: string;
  cancelLabel?: string;
  tone?: "default" | "danger";
}

const Ctx = createContext<(req: ConfirmRequest) => Promise<boolean>>(() => Promise.resolve(false));

export function ConfirmProvider({ children }: { children: React.ReactNode }) {
  const [req, setReq] = useState<ConfirmRequest | null>(null);
  const settle = useRef<((ok: boolean) => void) | null>(null);
  const answer = useRef<(() => void) | null>(null);

  const confirm = useCallback(
    (next: ConfirmRequest) =>
      new Promise<boolean>((resolve) => {
        settle.current?.(false);
        settle.current = resolve;
        setReq(next);
      }),
    [],
  );
  const close = useCallback((ok: boolean) => {
    const tell = settle.current;
    settle.current = null;
    if (tell) answer.current = () => tell(ok);
    setReq(null);
  }, []);
  // The answer comes once the question is gone, its history entry too: what it lets go on often
  // closes a sheet or leaves the page, and that step back must be its own.
  useEffect(() => {
    if (req || !answer.current) return;
    const tell = answer.current;
    answer.current = null;
    afterHistory(tell);
  }, [req]);
  const value = useMemo(() => confirm, [confirm]);

  return (
    <Ctx.Provider value={value}>
      {children}
      <Sheet open={req !== null} onClose={() => close(false)} title={req?.title ?? ""} variant="card">
        <div className="grid gap-4">
          {req?.body && <div className="text-body text-ink">{req.body}</div>}
          <div className="grid grid-cols-2 gap-2 md:flex md:justify-end">
            <Button variant="secondary" onClick={() => close(false)}>
              {req?.cancelLabel ?? "Cancel"}
            </Button>
            <Button variant={req?.tone === "danger" ? "danger" : "primary"} onClick={() => close(true)} autoFocus>
              {req?.confirmLabel ?? "Confirm"}
            </Button>
          </div>
        </div>
      </Sheet>
    </Ctx.Provider>
  );
}

export const useConfirm = () => useContext(Ctx);
