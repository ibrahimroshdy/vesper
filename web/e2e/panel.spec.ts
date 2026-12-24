/**
 * The panel end to end, against the mock hub: sign in, claim a /display screen, open a scanned
 * claim link while signed out, reorder MONEY
 * before MARKETS and see the mirror change, undo, restore a version, save and apply a template,
 * and on every route: no ellipsis, no middle dot, no sideways scroll.
 */
import { expect, type Page, test } from "@playwright/test";
import { choose, expectNoEllipsis, expectNoSideScroll, isDesk, isPhone, menu, PASSWORD, reset, shot, signIn } from "./helpers";

test.beforeEach(async ({ page }) => {
  await reset(page);
});

/** The order of the tab bar the mock draws in a mirror frame. */
async function mirrorOrder(page: Page): Promise<string[]> {
  const svg = await (await page.request.get("/api/v1/screens/living-room/mirror.png")).text();
  return [...svg.matchAll(/text-anchor="middle" fill="[^"]+">([A-Z]+)</g)].map((m) => m[1]!);
}

async function rotationOrder(page: Page): Promise<string[]> {
  return page.locator('ol[aria-label="Rotation"] > li').evaluateAll((els) => els.map((e) => e.getAttribute("data-page")!));
}

test("sign in, then the screens", async ({ page }) => {
  await page.goto("/screens");
  await expect(page).toHaveURL(/\/login\?next=%2Fscreens$/);
  await page.getByLabel("Password", { exact: true }).fill("wrong");
  await page.getByRole("button", { name: "Sign in" }).click();
  await expect(page.getByText("That password is not right")).toBeVisible();
  await shot(page, "login-error");
  await page.getByLabel("Password", { exact: true }).fill("vesper-dev");
  await page.getByRole("button", { name: "Sign in" }).click();
  await expect(page).toHaveURL(/\/screens$/);
  await expect(page.getByRole("main").getByText("Living room", { exact: true }).first()).toBeVisible();
  await expect(page.getByText(/^Online, v/)).toBeVisible();
  await expect(page.getByRole("img", { name: "What Living room shows now" })).toBeVisible();
  await shot(page, "screens");
});

test("claim a browser screen from /display", async ({ page, browser }) => {
  const screenCtx = await browser.newContext({ viewport: { width: 1280, height: 800 } });
  const screen = await screenCtx.newPage();
  await screen.goto("/display");
  // The hub's own claim card (code and QR), the frame every waiting screen shows.
  const card = screen.getByRole("img", { name: /^Claim this screen: [A-Z2-9]{6}$/ });
  await expect(card).toBeVisible();
  expect(await card.getAttribute("src")).toMatch(/^blob:/);
  const code = (await card.getAttribute("alt"))!.slice(-6);
  await screen.screenshot({ path: `${process.env.SHOTS_DIR ?? "test-results/shots"}/${test.info().project.name}/display-claim.png` });

  await signIn(page);
  await expect(page.getByText(code, { exact: true })).toBeVisible();
  await page.getByRole("button", { name: "Claim", exact: true }).click();
  const sheet = page.getByRole("dialog", { name: "Claim a screen" });
  await expect(sheet.getByLabel("Code")).toHaveValue(code);
  await sheet.getByLabel("Name").fill("Hall");
  await shot(page, "claim-sheet");
  await sheet.getByRole("button", { name: "Claim", exact: true }).click();
  await expect(page.getByText("Hall is claimed. It shows Living room in a moment.")).toBeVisible();
  await expect(page.getByText(code, { exact: true })).toHaveCount(0);
  await expect(page.getByRole("main").getByText("Hall", { exact: true })).toBeVisible();

  // The browser screen leaves its code and shows its frames.
  await expect(screen.getByRole("img", { name: "The screen" })).toBeVisible({ timeout: 10_000 });
  // Its first heartbeat says what it is; the screen's page says so in plain words.
  await page.goto("/screens/hall");
  await expect(page.getByRole("region", { name: "Display" }).getByText(/^Chrome \d+ on /)).toBeVisible({ timeout: 10_000 });
  await screenCtx.close();
});

test("a browser screen the hub sends no claim card still shows its code", async ({ browser }) => {
  const screenCtx = await browser.newContext({ viewport: { width: 1280, height: 800 } });
  const screen = await screenCtx.newPage();
  await screen.route("**/api/v1/screen/frame", (r) => r.fulfill({ status: 500, body: "{}" }));
  await screen.goto("/display");
  // The page's own words, big: the code and where to type it.
  const code = screen.getByRole("img", { name: /^Claim this screen: [A-Z2-9]{6}$/ });
  await expect(code).toBeVisible();
  const said = (await code.getAttribute("aria-label"))!.slice(-6);
  await expect(code.getByText(said, { exact: true })).toBeVisible();
  await expect(code.getByText("Type the code in Vesper, under Screens, then Claim.")).toBeVisible();
  await screenCtx.close();
});

test("a claim link scanned while signed out opens the claim sheet after sign-in", async ({ page }) => {
  // What the QR on a screen's claim card opens.
  await page.goto("/screens?claim=ABCDEF");
  await expect(page).toHaveURL(/\/login\?next=%2Fscreens%3Fclaim%3DABCDEF$/);
  await page.getByLabel("Password", { exact: true }).fill(PASSWORD);
  await page.getByRole("button", { name: "Sign in" }).click();
  await expect(page).toHaveURL(/\/screens\?claim=ABCDEF$/);
  const sheet = page.getByRole("dialog", { name: "Claim a screen" });
  await expect(sheet.getByLabel("Code")).toHaveValue("ABCDEF");
  await shot(page, "claim-from-link");
});

test("a name being typed for a screen stays when the waiting screens load or change", async ({ page }) => {
  await signIn(page);
  // The list answers late, as on a phone that has just scanned the code.
  let answer = () => {};
  const held = new Promise<void>((go) => (answer = go));
  await page.route(/\/api\/v1\/screens(\?.*)?$/, async (route) => {
    await held;
    await route.continue();
  });
  await page.goto("/screens?claim=ABCDEF");
  const sheet = page.getByRole("dialog", { name: "Claim a screen" });
  await sheet.getByLabel("Name").fill("Hall");
  answer();
  await expect(page.getByRole("main").getByText("Living room", { exact: true }).first()).toBeAttached();
  await expect(sheet.getByLabel("Name")).toHaveValue("Hall");
  await expect(sheet.getByLabel("Code")).toHaveValue("ABCDEF");
});

test("sign-in never sends the owner off the panel", async ({ page }) => {
  await page.goto(`/login?next=${encodeURIComponent("//example.com/screens")}`);
  await page.getByLabel("Password", { exact: true }).fill(PASSWORD);
  await page.getByRole("button", { name: "Sign in" }).click();
  await expect(page).toHaveURL(/^http:\/\/127\.0\.0\.1:\d+\/screens$/);
});

test("reorder MONEY before MARKETS, see the mirror change, undo", async ({ page }) => {
  await signIn(page, "/layouts/living-room");
  const before = await mirrorOrder(page);
  expect(before.indexOf("MONEY")).toBeGreaterThan(before.indexOf("MARKETS"));
  await shot(page, "layout");

  // Keyboard: lift the tile, one place back in reading order, drop.
  const tile = page.getByRole("button", { name: /^MONEY, 7 in the loop/ });
  await tile.focus();
  // dnd-kit listens for the arrows a tick after the lift, as a person's hand would be slower.
  await page.keyboard.press("Space");
  await page.waitForTimeout(150);
  await page.keyboard.press("ArrowLeft");
  await page.waitForTimeout(150);
  await page.keyboard.press("Space");

  await expect(page.getByText("MONEY moved before MARKETS, applied to 1 screen")).toBeVisible();
  await expect.poll(() => rotationOrder(page)).toEqual(["now", "homelab", "world", "sky", "weather", "money", "markets", "ahead"]);
  await expect.poll(() => mirrorOrder(page)).toEqual(["NOW", "HOMELAB", "WORLD", "SKY", "WEATHER", "MONEY", "MARKETS", "AHEAD"]);
  await shot(page, "layout-applied");

  await page.getByRole("button", { name: "Undo" }).click();
  await expect(page.getByText("Undone")).toBeVisible();
  await expect.poll(() => rotationOrder(page)).toEqual(["now", "homelab", "world", "sky", "weather", "markets", "money", "ahead"]);
  await expect.poll(() => mirrorOrder(page)).toEqual(before);

  const history = await (await page.request.get("/api/v1/versions?layout=living-room")).json();
  expect(history.items.map((v: { summary: string }) => v.summary)).toEqual([
    "Restored rev 1",
    "MONEY moved before MARKETS",
    "Started from the screen's config",
  ]);
});

test("reorder by dragging with a mouse", async ({ page }) => {
  test.skip(isPhone(page), "a phone drags by touch; the keyboard test covers the same move");
  await signIn(page, "/layouts/living-room");
  const money = page.locator('ol[aria-label="Rotation"] li[data-page="money"]');
  const markets = page.locator('ol[aria-label="Rotation"] li[data-page="markets"]');
  const from = (await money.boundingBox())!;
  const to = (await markets.boundingBox())!;
  await page.mouse.move(from.x + from.width / 2, from.y + from.height / 2);
  await page.mouse.down();
  await page.mouse.move(from.x + from.width / 2, from.y + from.height / 2 - 10, { steps: 4 });
  await page.mouse.move(to.x + to.width / 2, to.y + to.height / 2, { steps: 12 });
  await page.mouse.up();
  await expect(page.getByText(/applied to 1 screen/)).toBeVisible();
  await expect.poll(() => rotationOrder(page)).toEqual(["now", "homelab", "world", "sky", "weather", "money", "markets", "ahead"]);
});

test("a page's own settings apply at once, and Back closes a widget sheet first", async ({ page }) => {
  await signIn(page, "/layouts/living-room");
  await page.getByRole("button", { name: /^SKY, 4 in the loop/ }).click();
  await expect(page).toHaveURL(/\/layouts\/living-room\/pages\/sky$/);
  await page.getByRole("button", { name: "More on screen" }).click();
  await expect(page.getByText("SKY on screen 15 s, applied to 1 screen")).toBeVisible();
  await page.getByRole("button", { name: "20 s", exact: true }).click();
  await expect(page.getByText("SKY on screen 20 s, applied to 1 screen")).toBeVisible();
  // SKY's arc reads on yellow, sky and pink only: no other swatch is offered.
  await expect(page.getByRole("button", { name: "Blue", exact: true })).toHaveCount(0);
  await page.getByRole("button", { name: "Pink", exact: true }).click();
  await expect(page.getByText("SKY wears pink, applied to 1 screen")).toBeVisible();
  await shot(page, "page-sky");
  await expect.poll(async () => (await (await page.request.get("/api/v1/layouts/living-room")).json()).layout.rotation[3]).toMatchObject({
    page: "sky",
    dwell: 20,
    colour: "pink",
  });

  // Back closes a widget's sheet (its URL) before it leaves the page.
  await page.locator('[data-region="moon"]').click();
  await expect(page).toHaveURL(/region=moon/);
  await page.goBack();
  await expect(page).not.toHaveURL(/region=/);
  await expect(page).toHaveURL(/\/pages\/sky$/);
});

test("restore a version from History", async ({ page }) => {
  await signIn(page, "/layouts/living-room");
  await page.getByRole("button", { name: "Night", exact: true }).click();
  await expect(page.getByText("Theme pinned to night, applied to 1 screen")).toBeVisible();

  await page.goto("/history");
  await expect(page.getByText("Theme pinned to night", { exact: true })).toBeVisible();
  await shot(page, "history");
  await page.getByRole("button", { name: "Living room: Started from the screen's config. Compare" }).click();
  const sheet = page.getByRole("dialog", { name: "Living room, rev 1" });
  await expect(sheet.getByText("Theme follows the sun")).toBeVisible();
  await shot(page, "compare");
  await sheet.getByRole("button", { name: "Restore" }).click();
  await page.getByRole("dialog", { name: "Restore rev 1 of Living room?" }).getByRole("button", { name: "Restore" }).click();
  await expect(page.getByText("Applied to 1 screen")).toBeVisible();
  await expect(page.getByText("Restored rev 1", { exact: true })).toBeVisible();

  const live = await (await page.request.get("/api/v1/layouts/living-room")).json();
  expect(live).toMatchObject({ rev: 3, layout: { theme: "auto" } });
});

test("save a snapshot and a template, then apply the template", async ({ page }) => {
  await signIn(page, "/layouts/living-room");
  await page.getByRole("button", { name: "Deep", exact: true }).click();
  await expect(page.getByText("Theme pinned to deep, applied to 1 screen")).toBeVisible();

  await menu(page, "Layout actions", "Save as template");
  const t = page.getByRole("dialog", { name: "Save as template" });
  await t.getByLabel("Name").fill("Calm");
  await t.getByRole("button", { name: "Save" }).click();
  await expect(page.getByText("Template Calm saved")).toBeVisible();

  await menu(page, "Layout actions", "Save snapshot");
  const s = page.getByRole("dialog", { name: "Save snapshot" });
  await s.getByLabel("Name").fill("Ramadan");
  await s.getByRole("button", { name: "Save" }).click();
  await expect(page.getByText("Snapshot Ramadan saved")).toBeVisible();

  // Back to the sun, then bring Calm (deep) back through the template.
  await page.getByRole("button", { name: "Follow the sun", exact: true }).click();
  await expect(page.getByText("Theme follows the sun, applied to 1 screen")).toBeVisible();

  await page.goto("/templates");
  await expect(page.getByText("Vesper default")).toBeVisible();
  await shot(page, "templates");
  await expect(page.getByRole("button", { name: "Vesper default actions" })).toBeVisible();
  await menu(page, "Calm actions", "Apply to a layout");
  const a = page.getByRole("dialog", { name: "Apply Calm" });
  await choose(page, /^Layout/, "Living room");
  await a.getByRole("button", { name: "Apply" }).click();
  await expect(page.getByText("Applied to 1 screen")).toBeVisible();

  const live = await (await page.request.get("/api/v1/layouts/living-room")).json();
  expect(live.layout.theme).toBe("deep");
  const snaps = await (await page.request.get("/api/v1/versions?kind=snapshot")).json();
  expect(snaps.items[0].snapshot).toBe("Ramadan");

  // A snapshot can be renamed from the history.
  await page.goto("/history?kind=snapshot");
  await expect(page.getByText("Snapshot: Ramadan")).toBeVisible();
  await page.getByRole("button", { name: /Compare$/ }).first().click();
  await page.getByRole("button", { name: "Rename snapshot" }).click();
  const r = page.getByRole("dialog", { name: "Rename snapshot" });
  await r.getByLabel("Name").fill("Eid");
  await r.getByRole("button", { name: "Apply" }).click();
  await expect(page.getByText("Snapshot renamed to Eid")).toBeVisible();
  await expect.poll(async () => (await (await page.request.get("/api/v1/snapshots")).json())[0].name).toBe("Eid");
});

test("the built-in template cannot be renamed or deleted", async ({ page }) => {
  await signIn(page, "/templates");
  await page.getByRole("button", { name: "Vesper default actions" }).click();
  await expect(page.getByRole("menuitem", { name: "New layout from this" })).toBeVisible();
  await expect(page.getByRole("menuitem", { name: "Rename" })).toHaveCount(0);
  await expect(page.getByRole("menuitem", { name: "Delete" })).toHaveCount(0);
});

const ROUTES = [
  "/screens",
  "/screens/living-room",
  "/screens/living-room?theme=1",
  "/layouts",
  "/layouts/living-room",
  "/layouts/living-room?play=1",
  "/layouts/living-room?new=page",
  "/layouts/living-room?screen=markets",
  "/layouts/living-room/pages/now",
  "/layouts/living-room/pages/homelab?region=machines",
  "/layouts/living-room/pages/world?region=clocks",
  "/layouts/living-room/pages/sky?region=prayers",
  "/layouts/living-room/pages/weather?region=tiles",
  "/layouts/living-room/pages/markets?region=board",
  "/layouts/living-room/pages/ahead?region=list",
  "/history",
  "/templates",
  "/settings",
  "/screens/living-room/mirror",
];

test("every route: no ellipsis, no middle dot, no sideways scroll", async ({ page }) => {
  await reset(page, "demo");
  await signIn(page);
  for (const r of ROUTES) {
    await page.goto(r);
    await page.waitForLoadState("networkidle");
    await page.waitForTimeout(300);
    await expectNoEllipsis(page);
    await expectNoSideScroll(page);
    await shot(page, `route${r.replace(/[/?=]+/g, "-")}`);
  }
  // A long name wraps instead of being cut.
  await page.request.patch("/api/v1/screens/kitchen", {
    data: { name: "The kitchen screen beside the very long window over the garden" },
  });
  await page.goto("/screens/kitchen");
  await expect(page.getByRole("heading", { name: "The kitchen screen beside the very long window over the garden", level: 1 })).toBeVisible();
  await expectNoEllipsis(page);
  await expectNoSideScroll(page);
  await shot(page, "long-name");
  // Signed out pages too.
  await page.goto("/settings");
  await page.getByRole("button", { name: "Sign out" }).click();
  await expect(page).toHaveURL(/\/login$/);
  await expectNoEllipsis(page);
  await expectNoSideScroll(page);
});

test("a screen's page: identify, the rotation, and Back closes a sheet first", async ({ page }) => {
  await reset(page, "demo");
  await signIn(page, "/screens/living-room");
  // A filmstrip under the mirror on a phone and a tablet; what comes next beside it on a desktop.
  if (isDesk(page)) await expect(page.getByRole("complementary", { name: "Up next" })).toBeVisible();
  else await expect(page.getByRole("list", { name: "Rotation" })).toBeVisible();
  await page.getByRole("button", { name: "Identify" }).click();
  await expect(page.getByText("Living room shows its name for 10 seconds")).toBeVisible();
  await menu(page, "Screen actions", "Rename");
  await expect(page).toHaveURL(/\?rename=1$/);
  await page.goBack();
  await expect(page.getByRole("dialog", { name: "Rename screen" })).toHaveCount(0);
  await expect(page).toHaveURL(/\/screens\/living-room$/);
  await shot(page, "screen");
});

test("pull to refresh arms only at the top, on a touch screen", async ({ page }) => {
  test.skip(!isPhone(page), "phones only");
  await signIn(page);
  // On plain words: a pull never starts on a field, such as the search below them.
  const box = (await page.getByText("Put a few words on the screens for a while.").boundingBox())!;
  const x = box.x + box.width / 2;
  const y = box.y + box.height / 2;
  const cdp = await page.context().newCDPSession(page);
  const touch = (type: "touchStart" | "touchMove" | "touchEnd", ty: number) =>
    cdp.send("Input.dispatchTouchEvent", {
      type,
      touchPoints: type === "touchEnd" ? [] : [{ x, y: ty }],
    });
  await touch("touchStart", y);
  for (let i = 1; i <= 10; i++) await touch("touchMove", y + i * 12);
  await touch("touchEnd", y + 120);
  await expect(page.getByText("Updated")).toBeVisible();
});
