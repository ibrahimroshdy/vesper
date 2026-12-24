/**
 * The top bar's slots: a page puts its one action there with <BarActions>, portalled into the
 * bar, and may name itself with <BarTitle> (a screen's or a page's own name) instead of the
 * route's title, so the bar stays one component and the page keeps its own controls.
 */
import { createContext, type ReactNode, useContext, useEffect, useState } from "react";
import { createPortal } from "react-dom";

const Ctx = createContext<{
  el: HTMLElement | null;
  setEl: (e: HTMLElement | null) => void;
  title: string | null;
  setTitle: (t: string | null) => void;
}>({
  el: null,
  setEl: () => {},
  title: null,
  setTitle: () => {},
});

export function ShellBarProvider({ children }: { children: ReactNode }) {
  const [el, setEl] = useState<HTMLElement | null>(null);
  const [title, setTitle] = useState<string | null>(null);
  return <Ctx.Provider value={{ el, setEl, title, setTitle }}>{children}</Ctx.Provider>;
}

export const useBarSlot = () => useContext(Ctx).setEl;
export const useBarTitle = () => useContext(Ctx).title;

export function BarActions({ children }: { children: ReactNode }) {
  const { el } = useContext(Ctx);
  return el ? createPortal(children, el) : null;
}

/** The bar says this while the page is up. */
export function BarTitle({ children }: { children: string }) {
  const { setTitle } = useContext(Ctx);
  useEffect(() => {
    setTitle(children);
    return () => setTitle(null);
  }, [children, setTitle]);
  return null;
}
