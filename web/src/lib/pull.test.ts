/**
 * The gesture that must never cost a tap. Driven with synthetic touches on a plain
 * EventTarget: what matters is when preventDefault is called, because that is what
 * cancels the click.
 */
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { ARM_PX, attachPull, MAX_PULL, overlayOpen, pullResult } from "./pull";

function touch(type: string, points: { x: number; y: number }[], target?: unknown) {
  const e = new Event(type, { cancelable: true }) as Event & { touches: unknown };
  e.touches = points.map((p) => ({ clientX: p.x, clientY: p.y }));
  if (target) Object.defineProperty(e, "target", { value: target });
  return e;
}

let el: EventTarget;
let pulls: number[];
let released: boolean[];
let canArm: boolean;
let top: number;
let detach: () => void;

beforeEach(() => {
  el = new EventTarget();
  pulls = [];
  released = [];
  canArm = true;
  top = 0;
  detach = attachPull(el, {
    canArm: () => canArm,
    scrollTop: () => top,
    onPull: (d) => pulls.push(d),
    onRelease: (r) => released.push(r),
  });
});
afterEach(() => detach());

const down = (x = 100, y = 100, target?: unknown) =>
  el.dispatchEvent(touch("touchstart", [{ x, y }], target));
const move = (x: number, y: number) => {
  const e = touch("touchmove", [{ x, y }]);
  el.dispatchEvent(e);
  return e;
};
const up = () => el.dispatchEvent(touch("touchend", []));

describe("a tap is left alone", () => {
  it("prevents nothing below the arming distance, however much the thumb drifts", () => {
    down();
    for (let d = 1; d < ARM_PX; d += 3) expect(move(100, 100 + d).defaultPrevented).toBe(false);
    up();
    expect(pulls).toEqual([]);
    expect(released).toEqual([]);
  });

  it("lets a sideways move go for good", () => {
    down();
    move(130, 105);
    expect(move(130, 160).defaultPrevented).toBe(false);
    up();
    expect(released).toEqual([]);
  });

  it("lets an upward scroll go for good", () => {
    down();
    move(100, 90);
    expect(move(100, 160).defaultPrevented).toBe(false);
  });
});

describe("a pull", () => {
  it("claims at 16 px down and only prevents from then on", () => {
    down();
    expect(move(100, 100 + ARM_PX - 1).defaultPrevented).toBe(false);
    expect(move(100, 100 + ARM_PX).defaultPrevented).toBe(true);
    expect(move(100, 160).defaultPrevented).toBe(true);
    up();
    expect(released).toEqual([true]);
  });

  it("never lets the indicator run past its limit", () => {
    down();
    move(100, 900);
    expect(pulls.at(-1)).toBe(MAX_PULL);
  });

  it("is called off by pushing back above the arming distance", () => {
    down();
    move(100, 140);
    move(100, 105);
    up();
    expect(released).toEqual([false]);
  });

  it("is called off by a cancelled touch", () => {
    down();
    move(100, 140);
    el.dispatchEvent(touch("touchcancel", []));
    expect(released).toEqual([false]);
  });
});

describe("when it does not arm", () => {
  it("not with the page scrolled", () => {
    top = 40;
    down();
    expect(move(100, 160).defaultPrevented).toBe(false);
  });
  it("not while something is open over the page", () => {
    canArm = false;
    down();
    expect(move(100, 160).defaultPrevented).toBe(false);
  });
  it("not from a field or a sheet", () => {
    const closest = vi.fn(() => ({}));
    down(100, 100, { closest });
    expect(move(100, 160).defaultPrevented).toBe(false);
    expect(closest).toHaveBeenCalled();
  });
  it("not with two fingers", () => {
    el.dispatchEvent(
      touch("touchstart", [
        { x: 1, y: 1 },
        { x: 2, y: 2 },
      ]),
    );
    expect(move(100, 160).defaultPrevented).toBe(false);
  });
});

describe("around the gesture", () => {
  it("knows when an overlay is open", () => {
    expect(overlayOpen({ querySelector: () => null })).toBe(false);
    expect(overlayOpen({ querySelector: () => ({}) })).toBe(true);
  });
  it("says what happened", () => {
    expect(pullResult(true, false)).toBe("updated");
    expect(pullResult(false, false)).toBe("offline");
    expect(pullResult(true, true)).toBe("failed");
  });
});

describe("a drag under way", () => {
  it("lets go of the pull for good, so a lifted row does not refresh the page", () => {
    const target = new EventTarget();
    let paused = false;
    const moved: number[] = [];
    const out: boolean[] = [];
    const off = attachPull(target, {
      canArm: () => true,
      scrollTop: () => 0,
      paused: () => paused,
      onPull: (d) => moved.push(d),
      onRelease: (r) => out.push(r),
    });
    target.dispatchEvent(touch("touchstart", [{ x: 10, y: 10 }]));
    paused = true;
    const move = touch("touchmove", [{ x: 10, y: 60 }]);
    target.dispatchEvent(move);
    paused = false;
    target.dispatchEvent(touch("touchmove", [{ x: 10, y: 90 }]));
    target.dispatchEvent(touch("touchend", []));
    off();
    expect(move.defaultPrevented).toBe(false);
    expect(moved).toEqual([]);
    expect(out).toEqual([]);
  });
});
