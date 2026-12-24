/**
 * Live apply (spec D5): every direct change PUTs the whole layout with the rev it was based
 * on. The hub writes a version and every screen on the layout picks it up on its next poll. A
 * toast says "Applied to N screens" with Undo for 10 seconds; Undo restores the version that
 * was live before, which the hub writes as a new version, so Undo is itself undoable, and it
 * asks first when the layout has changed since.
 *
 * Saves to one layout go one at a time, each from the revision the previous answer gave
 * (`createApplyQueue`), so two quick edits both land. A change made elsewhere first (409)
 * refetches and says so; an invalid layout (422) comes back with its key.
 */
import { useCallback } from "react";
import { api, invalidateLayouts, queryClient, keys } from "../api";
import { HubError } from "../api/client";
import type { Layout, LayoutDetail } from "../api/types";
import { createApplyQueue } from "../lib/apply-queue";
import { errorMessage } from "../lib/errors";
import { plural } from "../lib/utils";
import { useConfirm } from "./ui/confirm";
import { useToast } from "./ui/toast";

export const appliedWords = (n: number) => (n === 0 ? "Saved. No screen uses this layout yet." : `Applied to ${plural(n, "screen")}`);

/** A change to a layout, as Undo needs it: the version it made and the one live before it. */
export interface Change {
  before: number;
  made: number;
}

async function undoTo(slug: string, rev: number) {
  // Newest first, 20 a page: it is further down when much has changed since.
  for (let page = 1; ; page++) {
    const { items } = await api.versions({ layout: slug, page });
    const v = items.find((x) => x.rev === rev);
    if (v) return api.restore(v.id);
    if (!items.length) throw new HubError(404, "That version is no longer in the history");
  }
}

/**
 * Undo: the version before the change is live again. When the layout has changed since, by this
 * phone or another, that goes too, so it asks first. True when it was done.
 */
export function useUndo() {
  const toast = useToast();
  const confirm = useConfirm();
  return useCallback(
    async (slug: string, c: Change): Promise<boolean> => {
      try {
        const now = await api.layout(slug);
        if (
          now.rev !== c.made &&
          !(await confirm({
            title: "Undo later changes too?",
            body: `${now.name} changed again after this. Undo brings back the version from before it, so the later changes go as well. History keeps them.`,
            confirmLabel: "Undo them all",
            tone: "danger",
          }))
        )
          return false;
        await undoTo(slug, c.before);
        toast.show("Undone");
        void invalidateLayouts();
        return true;
      } catch (e) {
        toast.show(errorMessage(e), "error");
        return false;
      }
    },
    [toast, confirm],
  );
}

/** One queue for the panel: every page's edits to a layout go through it in order. */
const queue = createApplyQueue((slug, body) => api.saveLayout(slug, body));

export function useApply(slug: string) {
  const toast = useToast();
  const undo = useUndo();
  return useCallback(
    async (
      detail: LayoutDetail,
      next: Layout,
      words?: string,
    ): Promise<{ ok: true; rev: number; before: number } | { ok: false; key?: string; conflict?: boolean; message: string }> => {
      // Show it at once; the hub's answer settles it.
      queryClient.setQueryData<LayoutDetail>([...keys.layouts, "one", slug], { ...detail, layout: next });
      try {
        // The same words go to History, so the toast and the version agree (D17).
        const { answer: ans, base } = await queue.save(slug, next, detail.rev, words);
        queryClient.setQueryData<LayoutDetail>([...keys.layouts, "one", slug], (cur) => ({
          ...(cur ?? detail),
          // A later edit already shown stays shown; its own answer settles it.
          layout: cur && cur.layout !== next ? cur.layout : next,
          rev: Math.max(ans.rev, cur?.rev ?? 0),
        }));
        void invalidateLayouts();
        toast.show(words ? `${words}, ${appliedWords(ans.appliedTo).replace(/^A/, "a")}` : appliedWords(ans.appliedTo), "ok", {
          action: { label: "Undo", onClick: () => void undo(slug, { before: base, made: ans.rev }) },
        });
        return { ok: true, rev: ans.rev, before: base };
      } catch (e) {
        queryClient.setQueryData<LayoutDetail>([...keys.layouts, "one", slug], detail);
        if (e instanceof HubError && e.status === 409) {
          void invalidateLayouts();
          toast.show("Someone changed this layout first. You are looking at the latest now.", "error");
          return { ok: false, conflict: true, message: e.message };
        }
        if (e instanceof HubError && e.status === 422) return { ok: false, key: e.key, message: e.message };
        toast.show(errorMessage(e), "error");
        return { ok: false, message: errorMessage(e) };
      }
    },
    [slug, toast, undo],
  );
}
