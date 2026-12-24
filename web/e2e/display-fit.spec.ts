/**
 * Display fit on a screen's page (spec "display fit"): what the screen read about its display, the
 * mode, upside down, the text size, and fitting the edges against the live mirror while the
 * screen shows its calibration card. At 375 and 1440 px, day and night; screenshots go to
 * SHOTS_DIR (default test-results/shots).
 */
import { expect, type Page, test } from "@playwright/test";
import { choose, expectNoEllipsis, expectNoSideScroll, reset, signIn } from "./helpers";

const dir = process.env.SHOTS_DIR ?? "test-results/shots";

async function screen(page: Page) {
  return (await (await page.request.get("/api/v1/screens/living-room")).json()) as {
    displaySettings: { mode: unknown; rotate: number; edges: Record<string, number>; textScale: number };
    calibrateUntil?: string;
  };
}

test("a screen's display: detected, mode, upside down, text size, and fitting the edges", async ({ page }, info) => {
  test.skip(!/^(phone-375|wide-1440)-/.test(info.project.name), "375 and 1440, day and night");
  test.setTimeout(120_000);
  const tag = info.project.name.replace(/^(phone|wide)-/, "");
  await reset(page, "plain");
  await signIn(page, "/screens/living-room");
  const sec = page.getByRole("region", { name: "Display" });
  await expect(sec.getByText("1920 x 1080, 60 Hz, 140 cm wide")).toBeVisible();
  await expect(sec.getByText("HDMI-A-1")).toBeVisible();

  // The mode: the screen's own list, "Best for this display" first; applied at once, with Undo.
  await choose(page, /^Mode/, "1280 x 720, 60 Hz");
  await expect(page.getByText("Mode 1280 x 720, 60 Hz, on Living room")).toBeVisible();
  expect((await screen(page)).displaySettings.mode).toEqual({ width: 1280, height: 720, refreshHz: 60 });
  await page.getByRole("button", { name: "Undo" }).click();
  await expect(page.getByText("Undone")).toBeVisible();
  expect((await screen(page)).displaySettings.mode).toBeNull();

  await sec.getByRole("switch", { name: /Turn upside down/ }).click();
  await expect.poll(async () => (await screen(page)).displaySettings.rotate).toBe(180);
  await sec.getByRole("button", { name: "130%" }).click();
  await expect.poll(async () => (await screen(page)).displaySettings.textScale).toBe(130);
  await expect(sec.getByRole("button", { name: "130%" })).toHaveAttribute("aria-pressed", "true");
  await page.waitForLoadState("networkidle");
  await expectNoEllipsis(page);
  await expectNoSideScroll(page);
  await sec.scrollIntoViewIfNeeded();
  await page.screenshot({ path: `${dir}/${tag}-screen.png` });

  // Fit edges: the screen calibrates while the sheet is open; each step saves at once.
  await sec.getByRole("button", { name: "Fit edges" }).click();
  await expect(page).toHaveURL(/fit=1/);
  const fit = page.getByRole("dialog", { name: "Fit edges" });
  await expect(fit.locator("[data-fit-mirror] img")).toBeVisible();
  await expect.poll(async () => !!(await screen(page)).calibrateUntil).toBe(true);
  for (let i = 0; i < 3; i++) await fit.getByRole("button", { name: "More left" }).click();
  await expect(fit.getByRole("group", { name: "Left" }).locator("output")).toHaveText("1.5 %");
  await expect.poll(async () => (await screen(page)).displaySettings.edges.left).toBe(1.5);
  // The safe area outlined on the mirror, in percents of the picture.
  await expect.poll(() => fit.locator("[data-safe-area]").evaluate((e) => (e as HTMLElement).style.left)).toBe("1.5%");
  // Same on all sides: every edge to the largest, then they move together.
  await fit.getByRole("switch", { name: "Same on all sides" }).click();
  await fit.getByRole("button", { name: "More top" }).click();
  await expect.poll(async () => (await screen(page)).displaySettings.edges).toEqual({ top: 2, right: 2, bottom: 2, left: 2 });
  await expect(fit.getByRole("button", { name: "Less bottom" })).toBeEnabled();
  await page.waitForTimeout(1200);
  await expectNoEllipsis(page);
  await expectNoSideScroll(page);
  await page.screenshot({ path: `${dir}/${tag}-fit.png` });
  await fit.getByRole("button", { name: "Done" }).click();
  await expect(fit).toHaveCount(0);
  await expect.poll(async () => !!(await screen(page)).calibrateUntil).toBe(false);
  await expect(sec.getByText("2 % in on every side")).toBeVisible();
});

test("a screen that offered no modes says so, and Back ends the fitting", async ({ page }, info) => {
  test.skip(!/^(phone-375|wide-1440)-light/.test(info.project.name), "375 and 1440");
  await reset(page, "demo");
  await signIn(page, "/screens/kitchen");
  const sec = page.getByRole("region", { name: "Display" });
  await expect(sec.getByText("Detected size")).toBeVisible();
  await expect(sec.getByText("This display sets its own mode")).toBeVisible();
  await sec.getByRole("button", { name: "Fit edges" }).click();
  await expect(page.getByRole("dialog", { name: "Fit edges" })).toBeVisible();
  const kitchen = async () => (await (await page.request.get("/api/v1/screens/kitchen")).json()) as { calibrateUntil?: string };
  await expect.poll(async () => !!(await kitchen()).calibrateUntil).toBe(true);
  await page.goBack();
  await expect(page.getByRole("dialog", { name: "Fit edges" })).toHaveCount(0);
  await expect.poll(async () => !!(await kitchen()).calibrateUntil).toBe(false);
});
