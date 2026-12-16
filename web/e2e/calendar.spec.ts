/**
 * Your calendar on the layout page (spec 2026-11-12-vesper-your-calendar, decisions D31 to D33):
 * the daily rhythm, the prayer settings with Auto named for the place's country, the holidays'
 * countries with a country the hub has no list for said as such, the kinds, all by taps and one
 * search, applied live with Undo. Run at 375 and 1440 in both palettes.
 */
import { expect, type Page, test } from "@playwright/test";
import { choose, expectNoEllipsis, expectNoSideScroll, isPhone, live, reset, shot, signIn } from "./helpers";

test.beforeEach(async ({ page }) => {
  await reset(page);
});

const calendar = async (page: Page) =>
  ((await live(page)).layout.calendar ?? {}) as Record<string, Record<string, unknown> | string | null>;
const section = (page: Page) => page.locator("section", { has: page.getByRole("heading", { name: "Your calendar" }) });

test("your calendar: the rhythm, the prayer settings and the holidays, live with Undo", async ({ page }) => {
  await signIn(page, "/layouts/living-room");
  const cal = section(page);
  await cal.scrollIntoViewIfNeeded();
  await expect(cal.getByRole("group", { name: "Daily rhythm" }).getByRole("button", { name: "Prayer times" })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
  // Auto says which method and why, for the place's country (Cairo: Egypt).
  await expect(cal.getByRole("button", { name: /Auto: Egyptian General Authority of Survey for Egypt/ })).toBeVisible();
  await expect(cal.getByRole("switch", { name: /Hijri date/ })).toHaveAttribute("aria-checked", "true");
  await expect(cal.getByRole("list", { name: "Holiday countries" })).toContainText("Egypt, your place");
  await expectNoEllipsis(page);
  await expectNoSideScroll(page);
  await shot(page, "calendar-prayer");

  // Sun times: applied at once, said in the hub's words, undone.
  await cal.getByRole("group", { name: "Daily rhythm" }).getByRole("button", { name: "Sun times" }).click();
  await expect(page.getByText(/Daily rhythm: sun times/)).toBeVisible();
  await expect.poll(async () => (await calendar(page)).rhythm).toBe("sun");
  await expect(cal.getByRole("switch", { name: /Hijri date/ })).toHaveAttribute("aria-checked", "false");
  await expect(cal.getByRole("button", { name: /^Method/ })).toHaveCount(0);
  await shot(page, "calendar-sun");
  await page.getByRole("button", { name: "Undo" }).click();
  await expect.poll(async () => (await calendar(page)).rhythm ?? "prayer").toBe("prayer");

  // Prayer settings: Hanafi Asr, a method of the owner's own.
  await cal.getByRole("group", { name: "Asr" }).getByRole("button", { name: "Hanafi" }).click();
  await expect.poll(async () => ((await calendar(page)).prayer as Record<string, unknown>).school).toBe("hanafi");
  await choose(page, /^Method/, "Muslim World League");
  await expect.poll(async () => ((await calendar(page)).prayer as Record<string, unknown>).method).toBe(3);

  // A country the hub has no public holidays for is said so, never given made-up dates.
  await cal.getByRole("button", { name: "Add a country" }).click();
  const picker = page.getByRole("dialog", { name: "Add a country" });
  await picker.getByLabel("Search a country").fill("saud");
  await expect(picker.getByRole("button", { name: /Saudi Arabia/ })).toContainText("No public holiday list");
  await shot(page, "calendar-country-picker");
  await picker.getByRole("button", { name: /Saudi Arabia/ }).click();
  await expect.poll(async () => ((await calendar(page)).holidays as Record<string, unknown>).countries).toEqual(["EG", "SA"]);
  await expect(cal.getByText("No public holiday list for Saudi Arabia.", { exact: false })).toBeVisible();
  await expect(cal.getByRole("button", { name: "Back to Egypt" })).toBeVisible();

  await cal.getByRole("switch", { name: /Market closures/ }).click();
  await expect.poll(async () => ((await calendar(page)).holidays as Record<string, unknown>).markets).toBe(false);
  await expect(cal.getByText(/EGX has not published 2027 yet/)).toBeVisible();

  // Off: what NOW shows instead.
  await cal.getByRole("group", { name: "Daily rhythm" }).getByRole("button", { name: "Off" }).click();
  await expect.poll(async () => (await calendar(page)).rhythm).toBe("off");
  // The Countdown is what it starts as, so another card is the change.
  await choose(page, /^On NOW, instead/, "Agenda");
  await expect.poll(async () => ((await calendar(page)).instead as Record<string, unknown>).now).toBe("agenda");
  await expect(page.getByText(/On NOW, Agenda instead/)).toBeVisible();
  await expect(page.getByRole("option", { name: "Agenda", exact: true })).toHaveCount(0);
  await expectNoEllipsis(page);
  await expectNoSideScroll(page);
  await shot(page, "calendar-off");
  if (isPhone(page)) await expect(cal.getByRole("button", { name: /^On SKY, instead/ })).toBeVisible();
});
