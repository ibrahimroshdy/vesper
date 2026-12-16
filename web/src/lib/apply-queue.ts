/**
 * Live apply sends the whole layout with the revision it was based on, and the hub refuses an
 * old one with a 409. Two quick edits were both based on the revision the editor showed, so the
 * second was refused although nothing else had changed. Saves to one layout now go one at a
 * time, each from the revision the previous answer gave: a revision this panel itself moved on
 * from is followed to where its own saves took it. A change made elsewhere is still a 409.
 */
import type { Layout, SaveAnswer, SaveLayoutBody } from "../api/types";

export type Save = (slug: string, body: SaveLayoutBody) => Promise<SaveAnswer>;

export interface Applied {
  answer: SaveAnswer;
  /** The revision it was applied on: Undo goes back to it. */
  base: number;
}

export function createApplyQueue(save: Save) {
  const tail = new Map<string, Promise<unknown>>();
  // Per layout: a revision this panel saved from, and the one its save made.
  const moved = new Map<string, Map<number, number>>();
  const follow = (slug: string, rev: number) => {
    const m = moved.get(slug);
    let r = rev;
    for (let i = 0; m && m.has(r) && i < 1000; i++) r = m.get(r)!;
    return r;
  };
  return {
    save(slug: string, layout: Layout, baseRev: number, summary?: string): Promise<Applied> {
      const run = async (): Promise<Applied> => {
        const base = follow(slug, baseRev);
        const answer = await save(slug, { layout, baseRev: base, ...(summary ? { summary } : {}) });
        if (!moved.has(slug)) moved.set(slug, new Map());
        moved.get(slug)!.set(base, answer.rev);
        return { answer, base };
      };
      const prev = tail.get(slug) ?? Promise.resolve();
      const next = prev.then(run, run);
      tail.set(
        slug,
        next.catch(() => undefined),
      );
      return next;
    },
  };
}
