/**
 * View state that lives in the URL. Any control whose position a person
 * might want to return to — a tab, a scope, an explorer's metric — reads
 * and writes a search param through this hook, so every view is a link
 * you can copy, bookmark, or step back to with the browser's own history.
 *
 * The fallback never appears in the URL: a default view stays a clean one.
 */
import { useCallback, useRef } from "react";
import { useLocation, useSearchParams } from "react-router-dom";
import { afterHistory, goBack, sheetsOver } from "./useCloseOnBack";

export function useUrlState<T extends string>(
  key: string,
  fallback: T,
  allowed?: readonly T[],
): [T, (next: T) => void] {
  const [params, setParams] = useSearchParams();
  const raw = params.get(key) as T | null;
  const value = raw && (!allowed || allowed.includes(raw)) ? raw : fallback;

  const set = useCallback(
    (next: T) => {
      setParams(
        (prev) => {
          const p = new URLSearchParams(prev);
          if (next === fallback) p.delete(key);
          else p.set(key, next);
          return p;
        },
        { replace: true },
      );
    },
    [fallback, key, setParams],
  );

  return [value, set];
}

/**
 * The one record a Drawer or Sheet is showing, in the URL (`?txn=`), where Back
 * closes it. Opening adds a history entry, so Back removes the id and the
 * panel with it; closing by any other control takes that entry back off, so Back
 * never needs pressing twice. A link opened straight at a record has no entry of
 * its own to take off: closing just clears the id.
 *
 * Give the panel `closeOnBack={false}`: its open state is the URL already.
 */
export function useUrlDetail(key: string): [string, (next: string) => void] {
  const [params, setParams] = useSearchParams();
  const location = useLocation();
  const value = params.get(key) ?? "";
  const state = location.state as { detail?: string } | null;
  const openedHere = state?.detail === key;
  // Closing is a step back, which takes a moment: a second call in it must not take another.
  const closing = useRef(false);

  const set = useCallback(
    (next: string) =>
      afterHistory(() => {
        const write = (opening: boolean, replace: boolean) =>
          setParams(
            (prev) => {
              const p = new URLSearchParams(prev);
              if (next) p.set(key, next);
              else p.delete(key);
              return p;
            },
            opening ? { replace, state: { ...(state ?? {}), detail: key } } : { replace: true, state },
          );
        // The entries of what is open over this address: a question, an edit's own, a menu's.
        const over = sheetsOver();
        if (!next && openedHere) {
          if (closing.current) return;
          closing.current = true;
          void goBack(1 + over).then(() => {
            closing.current = false;
          });
        } else if (next && !value) write(true, over > 0);
        else if (over) void goBack(over).then(() => write(false, true));
        else write(false, true);
      }),
    [key, openedHere, setParams, state, value],
  );
  return [value, set];
}

/**
 * A list's place in the URL: search, filter, group and page (the list standard). Changing
 * the search, a filter or the grouping goes back to page 1; a default never shows in the
 * URL. The pure halves are `readList` and `writeList`, which the tests ask questions of.
 */
export interface ListSpec<K extends string = string> {
  /** Each key and the value it has when the URL says nothing. */
  defaults: Record<K, string>;
  /** Allowed values per key; anything else reads as the default. */
  allowed?: Partial<Record<K, readonly string[]>>;
}

export type ListState<K extends string = string> = Record<K | "page", string>;

export function readList<K extends string>(params: URLSearchParams, spec: ListSpec<K>): ListState<K> {
  const out: Record<string, string> = {};
  for (const [k, d] of Object.entries(spec.defaults) as [K, string][]) {
    const raw = params.get(k);
    const allowed = spec.allowed?.[k];
    const ok = raw !== null && (!allowed || allowed.includes(raw));
    out[k] = ok ? raw! : d;
  }
  const page = Number(params.get("page"));
  out.page = Number.isInteger(page) && page > 1 ? String(page) : "1";
  return out as ListState<K>;
}

export function writeList<K extends string>(
  params: URLSearchParams,
  spec: ListSpec<K>,
  patch: Record<string, string | number | null>,
): URLSearchParams {
  const p = new URLSearchParams(params);
  for (const [k, v] of Object.entries(patch)) {
    const d = k === "page" ? "1" : (spec.defaults as Record<string, string>)[k];
    const s = v === null ? "" : String(v);
    if (s === "" || s === d) p.delete(k);
    else p.set(k, s);
  }
  if (!("page" in patch)) p.delete("page");
  return p;
}

export function useListState<K extends string>(spec: ListSpec<K>): {
  state: ListState<K>;
  page: number;
  update: (patch: Record<string, string | number | null>) => void;
} {
  const [params, setParams] = useSearchParams();
  const state = readList(params, spec);
  const update = useCallback(
    (patch: Record<string, string | number | null>) =>
      setParams((prev) => writeList(prev, spec, patch), { replace: true }),
    // The spec is a constant per page.
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [setParams],
  );
  return { state, page: Number(state.page), update };
}
