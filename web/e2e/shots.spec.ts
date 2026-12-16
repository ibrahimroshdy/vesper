/**
 * The screenshot walk: every page of the panel at 390 (a phone) and 1440 (a desktop) in the day
 * palette, written to SHOTS_DIR (default test-results/shots) for the review against the mockups.
 * Runs in `shots-390-light` and `wide-1440-light` only; checks no ellipsis and no sideways scroll
 * on each page as it goes.
 */
import { expect, test } from "@playwright/test";
import { editor, expectNoEllipsis, expectNoSideScroll, isDesk, openRegion, reset, signIn } from "./helpers";

const dir = process.env.SHOTS_DIR ?? "test-results/shots";

test("every page, 390 and 1440, day", async ({ page }, info) => {
  test.skip(!["shots-390-light", "wide-1440-light"].includes(info.project.name), "the walk runs at 390 and 1440 in the day palette");
  test.setTimeout(180_000);
  const tag = isDesk(page) ? "1440" : "390";
  const snap = async (name: string) => {
    await page.waitForLoadState("networkidle");
    await page.waitForTimeout(400);
    await expectNoEllipsis(page);
    await expectNoSideScroll(page);
    await page.screenshot({ path: `${dir}/${tag}-${name}.png` });
  };
  await reset(page, "demo");
  // A change or two, so History has pairs and the picture something to flash.
  await signIn(page, "/layouts/living-room/screens/weather");
  await openRegion(page, "tiles");
  await editor(page, /^Tiles/).getByRole("button", { name: "Rain", exact: true }).click();
  await editor(page).getByRole("button", { name: /^Apply/ }).click();
  await expect(page.getByText("WEATHER: Rain off, applied to 1 wall")).toBeVisible();

  const pages: [string, string][] = [
    ["walls", "/walls"],
    ["wall", "/walls/living-room"],
    ["wall-sun", "/walls/living-room?theme=1"],
    ["layouts", "/layouts"],
    ["rotation", "/layouts/living-room"],
    ["rotation-play", "/layouts/living-room?play=1"],
    ["rotation-new-screen", "/layouts/living-room?new=screen"],
    ["screen-weather", "/layouts/living-room/screens/weather"],
    ["widget-tiles", "/layouts/living-room/screens/weather?region=tiles"],
    ["widget-now", "/layouts/living-room/screens/weather?region=now"],
    ["screen-now", "/layouts/living-room/screens/now"],
    ["widget-clock", "/layouts/living-room/screens/now?region=slab"],
    ["screen-homelab", "/layouts/living-room/screens/homelab"],
    ["widget-checks", "/layouts/living-room/screens/homelab?region=checks"],
    ["screen-world", "/layouts/living-room/screens/world?region=clocks"],
    ["screen-sky", "/layouts/living-room/screens/sky?region=prayers"],
    ["screen-markets", "/layouts/living-room/screens/markets?region=board"],
    ["screen-ahead", "/layouts/living-room/screens/ahead?region=list"],
    ["history", "/history"],
    ["templates", "/templates"],
    ["settings", "/settings"],
  ];
  for (const [name, url] of pages) {
    await page.goto(url);
    await snap(name);
  }

  // The pickers, open.
  await page.goto("/layouts/living-room");
  await page.getByRole("button", { name: /^Place: / }).click();
  await page.getByRole("dialog", { name: "The layout's place" }).getByRole("searchbox").fill("Lon");
  await expect(page.getByRole("dialog", { name: "The layout's place" }).getByRole("button", { name: /^London.*United Kingdom/ }).first()).toBeVisible();
  await snap("picker-place");
  await page.goto("/layouts/living-room/screens/markets?region=board");
  await editor(page).getByRole("button", { name: "Add a market" }).click();
  await expect(page.getByRole("dialog", { name: "MARKETS board" }).getByRole("button", { name: "Add Gold" })).toBeVisible();
  await snap("picker-symbol");
  await page.goto("/history");
  await page.getByRole("button", { name: "Living room: WEATHER: Rain off. Compare" }).click();
  await expect(page.getByRole("slider")).toBeVisible();
  await snap("history-compare");
  await page.goto("/walls/living-room/mirror");
  await snap("mirror");
});
