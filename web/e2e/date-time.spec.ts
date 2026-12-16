/**
 * Date and time and the top bar (spec "Date and time and the top bar", decisions D34 and D35):
 * formats picked by example cards written for today on the layout page, and the top bar as a part
 * of every screen's picture, its options in a sheet or the right pane, applied live with Undo.
 * Run at 375 and 1440 in both palettes.
 */
import { expect, type Page, test } from "@playwright/test";
import { editor, expectNoEllipsis, expectNoSideScroll, live, openRegion, reset, shot, signIn } from "./helpers";

test.beforeEach(async ({ page }) => {
  await reset(page);
});

const formats = async (page: Page) => (await live(page)).layout.formats as Record<string, unknown>;
const section = (page: Page) => page.locator("section", { has: page.getByRole("heading", { name: "Date and time" }) });

test("date and time by example: a date card, the weekday, a time card, the leading zero", async ({ page }) => {
  await signIn(page, "/layouts/living-room");
  const s = section(page);
  await s.scrollIntoViewIfNeeded();
  const dates = s.getByRole("group", { name: "Date" });
  // Ten cards, today written in each; the layout's own is pressed.
  await expect(dates.getByRole("button")).toHaveCount(10);
  await expect(dates.getByRole("button", { pressed: true })).toHaveCount(1);
  await expectNoEllipsis(page);
  await expectNoSideScroll(page);
  await shot(page, "date-time");

  // "Thu 12 Nov 2026": the short month with the short weekday.
  await dates.getByRole("button").nth(1).click();
  await expect.poll(async () => [(await formats(page)).date, (await formats(page)).weekday]).toEqual(["day-mon-year", "short"]);
  await expect(dates.getByRole("button").nth(1)).toHaveAttribute("aria-pressed", "true");
  // The year off: no card has it now, the toggle says so.
  await s.getByRole("switch", { name: /^Year/ }).click();
  await expect.poll(async () => (await formats(page)).year).toBe(false);
  await s.getByRole("group", { name: "Weekday" }).getByRole("button", { name: "No weekday" }).click();
  await expect.poll(async () => (await formats(page)).weekday ?? "off").toBe("off");
  await expect(dates.getByRole("button").nth(4)).toHaveAttribute("aria-pressed", "true");

  // "2:09 pm": a 12-hour clock in small letters; then its leading zero.
  const times = s.getByRole("group", { name: "Time" });
  await times.getByRole("button").nth(4).click();
  await expect.poll(async () => [(await formats(page)).clock, (await formats(page)).meridiem]).toEqual(["12h", "lower"]);
  await expect(s.getByRole("switch", { name: /^Leading zero/ })).toHaveAttribute("aria-checked", "false");
  await s.getByRole("switch", { name: /^Leading zero/ }).click();
  await expect.poll(async () => (await formats(page)).leadingZero).toBe(true);
  await expect(page.getByText(/Hours with a leading zero/)).toBeVisible();
  await page.getByRole("button", { name: "Undo" }).click();
  await expect.poll(async () => (await formats(page)).leadingZero ?? null).toBeNull();
  await shot(page, "date-time-changed");
});

test("the top bar is a part of every screen: its date on by default, turned off live", async ({ page }) => {
  await signIn(page, "/layouts/living-room/screens/sky");
  await expect(page.locator('[data-region="bar"]')).toHaveCount(1);
  // A layout that never set the bar shows its date (decision W13): the row says so.
  await expect.poll(async () => (await live(page)).layout.bar ?? null).toBeNull();
  await expect(page.locator('[data-row="bar"]')).toContainText("Top bar");
  await expect(page.locator('[data-row="bar"]')).toContainText("Date");
  await openRegion(page, "bar");
  const ed = editor(page, /Top bar/);
  await expect(ed.getByText("On every screen", { exact: false }).first()).toBeVisible();
  // Date on, the short weekday, no year: the bar's own, with no "Same as layout" for them.
  await expect(ed.getByRole("switch", { name: /^Date$/ })).toHaveAttribute("aria-checked", "true");
  await expect(ed.getByRole("switch", { name: /^Year$/ })).toHaveAttribute("aria-checked", "false");
  const weekday = ed.locator('[data-option="weekday"]');
  await expect(weekday.getByRole("button", { name: "Short" })).toHaveAttribute("aria-pressed", "true");
  await expect(weekday.getByRole("button", { name: "Same as layout" })).toHaveCount(0);
  await expect(ed.locator('[data-option="dateFormat"]').getByText("Same as layout").first()).toBeVisible();
  // Turned off, it is saved off.
  await ed.getByRole("switch", { name: /^Date$/ }).click();
  await ed.getByRole("switch", { name: /^Seconds$/ }).click();
  await expectNoEllipsis(page);
  await expectNoSideScroll(page);
  await shot(page, "top-bar-draft");
  await ed.getByRole("button", { name: /^Apply/ }).click();
  await expect(page.getByText(/Top bar: seconds, date/)).toBeVisible();
  await expect.poll(async () => (await live(page)).layout.bar).toEqual({ date: false, seconds: false });
  await shot(page, "top-bar-applied");
  await page.getByRole("button", { name: "Undo" }).click();
  await expect.poll(async () => (await live(page)).layout.bar ?? null).toBeNull();
});
