import { describe, expect, it } from "vitest";
import type { Layout, SaveAnswer, SaveLayoutBody } from "../api/types";
import { createApplyQueue } from "./apply-queue";

/** A hub that answers a little later, refusing a save from an old revision with a 409 as the real one does. */
function fakeHub(start = 1) {
  let rev = start;
  const bodies: SaveLayoutBody[] = [];
  const save = async (_slug: string, body: SaveLayoutBody): Promise<SaveAnswer> => {
    await new Promise((r) => setTimeout(r, 5));
    bodies.push(body);
    if (body.baseRev !== rev) throw Object.assign(new Error("changed first"), { status: 409 });
    rev += 1;
    return { rev, versionId: rev, appliedTo: 1 };
  };
  return { save, bodies, bump: () => (rev += 1), rev: () => rev };
}

const layout = (theme: string) => ({ theme }) as unknown as Layout;

describe("applying changes to one layout", () => {
  it("two quick edits both land: the second waits for the first and builds on its revision", async () => {
    const hub = fakeHub(1);
    const q = createApplyQueue(hub.save);
    // Both made from what the editor showed, revision 1.
    const [a, b] = await Promise.all([q.save("living-room", layout("night"), 1), q.save("living-room", layout("deep"), 1)]);
    expect(a.answer.rev).toBe(2);
    expect(b.answer.rev).toBe(3);
    expect(hub.bodies.map((x) => x.baseRev)).toEqual([1, 2]);
    // Each says what it was applied on, so its Undo goes back one step.
    expect([a.base, b.base]).toEqual([1, 2]);
    // Later edits made from revision 1 still follow our own saves.
    const c = await q.save("living-room", layout("day"), 1);
    expect(c.base).toBe(3);
    expect(c.answer.rev).toBe(4);
  });

  it("a change made elsewhere is still a conflict", async () => {
    const hub = fakeHub(1);
    const q = createApplyQueue(hub.save);
    hub.bump(); // someone else saved revision 2
    await expect(q.save("living-room", layout("night"), 1)).rejects.toMatchObject({ status: 409 });
  });

  it("a failed save does not stop the next one", async () => {
    const hub = fakeHub(5);
    const q = createApplyQueue(hub.save);
    const first = q.save("living-room", layout("night"), 4).catch((e) => e);
    const second = q.save("living-room", layout("deep"), 5);
    expect(await first).toMatchObject({ status: 409 });
    expect((await second).answer.rev).toBe(6);
  });

  it("layouts queue apart", async () => {
    const hub = fakeHub(1);
    const q = createApplyQueue(hub.save);
    const other = fakeHub(7);
    const q2 = createApplyQueue(async (slug, body) => (slug === "hall" ? other.save(slug, body) : hub.save(slug, body)));
    const [a, b] = await Promise.all([q2.save("living-room", layout("night"), 1), q2.save("hall", layout("deep"), 7)]);
    expect([a.answer.rev, b.answer.rev]).toEqual([2, 8]);
    expect(q).toBeTruthy();
  });
});
