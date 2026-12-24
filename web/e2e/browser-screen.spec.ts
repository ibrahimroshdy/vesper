/**
 * A browser screen on its screen page (spec "browser screens", D37): what the device is and how it is
 * doing in plain words, every reading it sent, and the picture size picked from a list, applied
 * at once with Undo. And the hub's /display page itself: the full-screen prompt, its picture kept
 * clear of the prompt, OK on a remote. At 375 and 1440 px, day and night; screenshots go to
 * SHOTS_DIR (default test-results/shots).
 */
import { expect, type Page, test } from "@playwright/test";
import { choose, expectNoEllipsis, expectNoSideScroll, reset, signIn } from "./helpers";

const dir = process.env.SHOTS_DIR ?? "test-results/shots";
const KEY = "e2e-browser-screen-key-0000000000000000000000";

/** What an old LG TV's browser sends, as the page measures it. */
const TV = {
  kind: "browser",
  mode: { width: 1920, height: 1080, refreshHz: 60 },
  modes: [],
  pixelRatio: 1,
  browser: {
    name: "Chrome",
    version: "38.0.2125.102",
    os: "webOS TV",
    userAgent: "Mozilla/5.0 (Web0S; Linux/SmartTV) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/38.0.2125.102 Safari/537.36 WebAppManager",
    screen: { width: 1920, height: 1080 },
    window: { width: 1920, height: 1080 },
    orientation: "landscape",
    refreshHz: 60,
    fps: 0.98,
    frameMs: 140,
    frame: { width: 1920, height: 1080 },
    fullscreen: true,
    canFullscreen: true,
    wake: "video",
    installed: false,
  },
};

/** A browser screen enrolled, claimed as Hall and heard from, all through the API. */
async function browserScreen(page: Page) {
  const profile = { width: 1920, height: 1080, depth: "rgb", refreshSecs: 1, animated: false };
  const r = await page.request.post("/api/v1/enrol", { data: { key: KEY, profile, version: "v0.0.0", display: TV } });
  const { code } = (await r.json()) as { code: string };
  const c = await page.request.post("/api/v1/screens/claim", { data: { code, name: "Hall", layout: "living-room" } });
  expect(c.status()).toBe(201);
  const hb = await page.request.post("/api/v1/screen/heartbeat", {
    headers: { authorization: `Bearer ${KEY}` },
    data: { version: "v0.0.0", page: "now", rev: 1, width: 1920, height: 1080, uptimeSecs: 30, display: TV },
  });
  expect(hb.status()).toBe(204);
}

const hall = async (page: Page) =>
  (await (await page.request.get("/api/v1/screens/hall")).json()) as { displaySettings: { renderSize?: string } };

test("a browser screen says what it is, how it is doing, and takes a picture size", async ({ page }, info) => {
  test.skip(!/^(phone-375|wide-1440)-/.test(info.project.name), "375 and 1440, day and night");
  test.setTimeout(120_000);
  const tag = info.project.name.replace(/^(phone|wide)-/, "");
  await reset(page, "plain");
  await signIn(page, "/screens");
  await browserScreen(page);
  await page.goto("/screens/hall");
  const sec = page.getByRole("region", { name: "Display" });
  await expect(sec.getByText("Chrome 38 on webOS TV", { exact: true })).toBeVisible();
  await expect(sec.getByText("1920 x 1080, 60 Hz, 1 picture a second, full screen, kept awake by video", { exact: true })).toBeVisible();
  const about = sec.getByRole("definition");
  await expect(about.filter({ hasText: "140 ms" })).toBeVisible();
  await expect(about.filter({ hasText: "60 Hz, measured" })).toBeVisible();
  await expect(about.filter({ hasText: "Video, a tiny muted one kept playing" })).toBeVisible();
  await expect(sec.getByText(/WebAppManager$/)).toBeVisible();
  // A browser cannot be given a mode: it has a picture size instead.
  await expect(sec.getByText("This display sets its own mode")).toHaveCount(0);
  await expect(sec.getByRole("button", { name: /^Picture size/ })).toBeVisible();

  // Each choice says the size it gives on this screen when its name does not.
  await page.getByRole("button", { name: /^Picture size/ }).click();
  await page.getByRole("option", { name: "Half, for a slow TV 960 x 540" }).click();
  await expect(page.getByText("Pictures at half size, on Hall")).toBeVisible();
  expect((await hall(page)).displaySettings.renderSize).toBe("half");
  await page.getByRole("button", { name: "Undo" }).click();
  await expect(page.getByText("Undone")).toBeVisible();
  await expect.poll(async () => (await hall(page)).displaySettings.renderSize).toBeUndefined();
  await choose(page, /^Picture size/, "1280 x 720");
  await expect.poll(async () => (await hall(page)).displaySettings.renderSize).toBe("1280x720");

  // Text size and edges, as every screen has them.
  await sec.getByRole("button", { name: "115%" }).click();
  await expect(sec.getByRole("button", { name: "115%" })).toHaveAttribute("aria-pressed", "true");
  await expect(sec.getByRole("button", { name: "Fit edges" })).toBeVisible();

  await page.waitForLoadState("networkidle");
  await expectNoEllipsis(page);
  await expectNoSideScroll(page);
  await sec.scrollIntoViewIfNeeded();
  await page.screenshot({ path: `${dir}/${tag}-browser-screen-screen.png`, fullPage: false });
});

test("a browser screen that is not kept awake says so in the hot colour", async ({ page }, info) => {
  test.skip(!/^(phone-375|wide-1440)-light/.test(info.project.name), "375 and 1440");
  await reset(page, "plain");
  await signIn(page, "/screens");
  await browserScreen(page);
  await page.request.post("/api/v1/screen/heartbeat", {
    headers: { authorization: `Bearer ${KEY}` },
    data: { version: "v0.0.0", page: "now", rev: 1, width: 1920, height: 1080, uptimeSecs: 60, display: { ...TV, browser: { ...TV.browser, wake: "none", fullscreen: false } } },
  });
  await page.goto("/screens/hall");
  const sec = page.getByRole("region", { name: "Display" });
  await expect(sec.getByText("1920 x 1080, 60 Hz, 1 picture a second, not full screen, nothing keeps it awake", { exact: true })).toBeVisible();
  await expect(sec.getByText("Nothing keeps this screen awake, so it may sleep. Tap the screen once to start.")).toBeVisible();
});

test("the /display page asks for full screen once, keeps the picture clear of the prompt, and takes OK from a remote", async ({ browser }, info) => {
  test.skip(!/^wide-1440-light/.test(info.project.name), "the /display page has one look");
  const ctx = await browser.newContext({ viewport: { width: 1280, height: 800 }, screen: { width: 1440, height: 900 } });
  const screen = await ctx.newPage();
  await screen.goto("/display");
  const card = screen.getByRole("img", { name: /^Claim this screen: [A-Z2-9]{6}$/ });
  await expect(card).toBeVisible();
  const go = screen.getByRole("button", { name: /Tap for full screen/ });
  await expect(go).toBeVisible();
  await expect(go).toBeFocused();
  // The picture sits above the prompt, never under it.
  const pic = (await card.boundingBox())!;
  const band = (await go.boundingBox())!;
  expect(pic.y + pic.height).toBeLessThanOrEqual(band.y + 1);
  await screen.screenshot({ path: `${dir}/display-prompt.png` });
  // OK on a remote is Enter on the focused prompt.
  await screen.keyboard.press("Enter");
  await expect(go).toBeHidden();
  await expect.poll(() => screen.evaluate(() => !!document.fullscreenElement)).toBe(true);
  // Left full screen: a small corner button, never the big prompt again.
  await screen.evaluate(() => document.exitFullscreen());
  await expect(screen.getByRole("button", { name: "Full screen", exact: true })).toBeVisible();
  await expect(go).toBeHidden();
  await screen.reload();
  await expect(card).toBeVisible();
  await expect(go).toBeHidden();
  await expect(screen.getByRole("button", { name: "Full screen", exact: true })).toBeVisible();
  await ctx.close();
});

test("a browser claimed before 0.7 keeps its key, and so its place on the hub", async ({ browser }, info) => {
  test.skip(!/^wide-1440-light/.test(info.project.name), "the /display page has one look");
  const ctx = await browser.newContext({ viewport: { width: 1280, height: 800 } });
  const screen = await ctx.newPage();
  const key = "a-key-from-0-6-".padEnd(43, "a");
  await screen.addInitScript((k) => window.localStorage.setItem("vesper-wall-key", k), key);
  const asked = screen.waitForRequest((r) => new URL(r.url()).pathname === "/api/v1/enrol");
  await screen.goto("/display");
  expect((await asked).postDataJSON().key).toBe(key);
  await ctx.close();
});
