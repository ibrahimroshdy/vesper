/**
 * An edit that is not applied yet (D8, D17): `mayLeave` asks before it is thrown away, and while
 * there is one, a link anywhere on the page asks too. Back is `useCloseOnBack`'s.
 */
import { useCallback, useEffect, useRef } from "react";
import { useNavigate } from "react-router-dom";
import { useConfirm } from "../components/ui/confirm";
import { goBack, sheetsOver } from "./useCloseOnBack";
import { inPanel } from "./where";

export function useUnsaved(dirty: boolean): () => Promise<boolean> {
  const confirm = useConfirm();
  const navigate = useNavigate();
  const ref = useRef(dirty);
  ref.current = dirty;
  const mayLeave = useCallback(
    async () =>
      !ref.current ||
      confirm({
        title: "Throw away this change?",
        body: "It has not been applied.",
        confirmLabel: "Throw away",
        cancelLabel: "Keep editing",
        tone: "danger",
      }),
    [confirm],
  );

  useEffect(() => {
    if (!dirty) return;
    const onClick = (e: MouseEvent) => {
      if (e.button !== 0 || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
      const a = e.target instanceof Element ? e.target.closest("a[href]") : null;
      if (!(a instanceof HTMLAnchorElement) || (a.target && a.target !== "_self") || a.origin !== window.location.origin) return;
      // Before the router sees it.
      e.preventDefault();
      e.stopPropagation();
      void mayLeave().then(async (ok) => {
        if (!ok) return;
        await goBack(sheetsOver());
        navigate(`${inPanel(a.pathname)}${a.search}${a.hash}`);
      });
    };
    document.addEventListener("click", onClick, true);
    return () => document.removeEventListener("click", onClick, true);
  }, [dirty, mayLeave, navigate]);
  return mayLeave;
}
