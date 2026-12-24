/**
 * The panel says what is so: an offline screen does not look live, the countdown follows the
 * pages the screen really shows, Undo never takes back someone else's change unasked, every
 * layout can be found, and a hub that does not answer is said in words.
 */
import { expect, type Page, test } from "@playwright/test";
import { editor, isDesk, isPhone, live, openRegion, reset, shot, signIn } from "./helpers";

const KEY = "e2e-honest-screen-key-00000000000000000000000";
const profile = { width: 1280, height: 800, depth: "rgb", refreshSecs: 1, animated: false };

/** `n` layouts more, "Room 01" the oldest of them. */
async function rooms(page: Page, n: number) {
  for (let i = 1; i <= n; i++) {
    const r = await page.request.post("/api/v1/layouts", {
      data: { name: `Room ${String(i).padStart(2, "0")}`, from: { layout: "living-room" } },
    });
    expect(r.status()).toBe(201);
  }
}

test("an offline screen does not look live, and Identify says why it did nothing", async ({ page }) => {
  await reset(page, "demo");
  await signIn(page, "/screens/kitchen");
  await expect(page.getByText(/^Offline since .*, last on SKY$/)).toBeVisible();
  await expect(page.getByText("Live", { exact: true })).toHaveCount(0);
  await expect(page.getByText(/, \d+ s( left)?$/)).toHaveCount(0);
  await expect(page.getByText(/, on now$/)).toHaveCount(0);
  let asked = 0;
  page.on("request", (r) => {
    if (r.url().endsWith("/identify")) asked += 1;
  });
  await page.getByRole("button", { name: "Identify" }).click();
  await expect(page.getByText("Kitchen is offline, so it cannot show its name.")).toBeVisible();
  expect(asked).toBe(0);
  await shot(page, "offline-screen");
  // The one that is online still counts down.
  await page.goto("/screens/living-room");
  await expect(page.getByText("Live", { exact: true })).toBeVisible();
  await expect(page.getByText(/, \d+ s$/).first()).toBeVisible();
});

test("a page with nothing to show is left out of the countdown, and the layout says so", async ({ page }) => {
  await reset(page, "demo");
  // As a hub with no Gatus and no Prometheus answers it.
  await page.route("**/api/v1/layouts/living-room/turns", (r) => r.fulfill({ json: { turns: ["now", "world"] } }));
  await signIn(page, "/screens/living-room");
  const strip = isDesk(page) ? page.getByRole("complementary", { name: "Up next" }).getByRole("listitem") : page.getByRole("list", { name: "Rotation" }).getByRole("listitem");
  await expect(strip).toHaveCount(isDesk(page) ? 1 : 2);
  await page.goto("/layouts/living-room");
  const tile = page.getByRole("button", { name: /^HOMELAB, / });
  await expect(tile).toHaveAccessibleName(/nothing to show yet, so screens skip it/);
  await expect(page.getByText(/^2 pages, 28 s a loop/)).toBeVisible();
  await shot(page, "skipped");
});

test("Undo asks before it takes back what someone else changed after it", async ({ page }) => {
  await reset(page);
  await signIn(page, "/layouts/living-room/pages/weather");
  await openRegion(page, "tiles");
  await editor(page, /^Tiles/).getByRole("button", { name: "Rain", exact: true }).click();
  await editor(page).getByRole("button", { name: /^Apply/ }).click();
  const undo = page.getByRole("status").getByRole("button", { name: "Undo" });
  await expect(undo).toBeVisible();
  const now = await live(page);
  const r = await page.request.put("/api/v1/layouts/living-room", {
    data: { layout: { ...now.layout, theme: "night" }, baseRev: now.rev },
  });
  expect(r.status()).toBe(200);
  await undo.click();
  const q = page.getByRole("dialog", { name: "Undo later changes too?" });
  await expect(q).toContainText("Living room changed again after this.");
  await shot(page, "undo-later");
  await q.getByRole("button", { name: "Cancel" }).click();
  await expect(q).toHaveCount(0);
  expect((await live(page)).layout.theme).toBe("night");
  expect((await live(page)).rev).toBe(now.rev + 1);
});

test("every layout can be found, past the first twenty too", async ({ page }) => {
  await reset(page);
  await signIn(page);
  await rooms(page, 25);
  const other = { key: KEY, profile, version: "v0.0.0" };
  const { code } = (await (await page.request.post("/api/v1/enrol", { data: other })).json()) as { code: string };
  await page.goto(`/screens?claim=${code}`);
  await page.getByLabel("Name", { exact: true }).fill("Hall");
  await page.getByRole("button", { name: /^Layout/ }).click();
  await page.getByRole("option", { name: "Room 01", exact: true }).click();
  await page.getByRole("button", { name: "Claim", exact: true }).last().click();
  await expect(page.getByText("Hall is claimed. It shows Room 01 in a moment.")).toBeVisible();
  // The filter looks at all of them, not at the page it is on.
  await page.goto("/layouts?use=used");
  const rows = page.getByRole("list", { name: "Layouts" }).getByRole("link");
  await expect(rows).toHaveCount(2);
  await expect(rows.filter({ hasText: "Room 01" })).toBeVisible();
  await expect(page.getByText("2 layouts", { exact: true })).toBeVisible();
  await page.goto("/layouts?use=unused");
  await expect(page.getByText("1 to 20 of 24 layouts")).toBeVisible();
  await page.getByRole("button", { name: "Next page" }).click();
  await expect(page.getByText("21 to 24 of 24 layouts")).toBeVisible();
});

test("with the hub away, Sign out stays signed in and says so, and a page that cannot load offers a reload", async ({ page }) => {
  await reset(page);
  await signIn(page, "/settings");
  await page.route("**/api/v1/auth/logout", (r) => r.abort());
  await page.getByRole("button", { name: "Sign out", exact: true }).last().click();
  await expect(page.getByText("Can't reach the hub, so you are still signed in here. Try again.")).toBeVisible();
  await expect(page).toHaveURL(/\/settings$/);
  await page.route("**/src/pages/history.tsx*", (r) => r.abort());
  await page.getByRole("link", { name: "History" }).first().click();
  await expect(page.getByText("Can't reach the hub. Check the connection and try again.")).toBeVisible();
  await shot(page, "page-lost");
  await page.unroute("**/src/pages/history.tsx*");
  await page.getByRole("button", { name: "Reload" }).click();
  await expect(page.getByLabel("Search changes")).toBeVisible();
});

test("a word about a change never covers the sheet's own button on a phone", async ({ page }) => {
  test.skip(!isPhone(page), "a phone's bottom sheet");
  await reset(page);
  await signIn(page, "/screens/living-room?theme=1");
  const sheet = page.getByRole("dialog", { name: "Sun" });
  await sheet.getByRole("button", { name: "Night", exact: true }).click();
  const said = page.getByRole("status").getByText(/applied to 1 screen$/i);
  await expect(said).toBeVisible();
  const a = (await said.boundingBox())!;
  const b = (await sheet.boundingBox())!;
  expect(a.y + a.height).toBeLessThan(b.y);
  await shot(page, "toast-over-sheet");
});

test("a browser screen says Offline when the hub's door answers for it", async ({ browser, page }, info) => {
  test.skip(!/^(phone-375|wide-1440)-light/.test(info.project.name), "the /display page has one look");
  await reset(page);
  await signIn(page);
  const ctx = await browser.newContext({ viewport: { width: 1280, height: 800 } });
  const screen = await ctx.newPage();
  await screen.goto("/display");
  const card = screen.getByRole("img", { name: /^Claim this screen: / });
  await expect(card).toBeVisible();
  const code = (await card.getAttribute("alt"))!.slice(-6);
  const c = await page.request.post("/api/v1/screens/claim", { data: { code, name: "Hall", layout: "living-room" } });
  expect(c.status()).toBe(201);
  await expect(screen.getByRole("img", { name: "The screen" })).toBeVisible();
  const offline = screen.getByText("Offline, showing the last picture");
  await expect(offline).toBeHidden();
  // A proxy in front of a hub that is restarting.
  await screen.route("**/api/v1/screen/frame", (r) => r.fulfill({ status: 502, body: "Bad gateway" }));
  await expect(offline).toBeVisible({ timeout: 8000 });
  await screen.unroute("**/api/v1/screen/frame");
  await expect(offline).toBeHidden({ timeout: 8000 });
  await ctx.close();
});

test("the panel's words: a count of one, inches, and what a message cannot hold", async ({ page }) => {
  await reset(page);
  await signIn(page);
  await expect(page.getByText("1 screen", { exact: true })).toBeVisible();
  await page.goto("/settings");
  await expect(page.getByText("where the hub runs; every browser then signs in again", { exact: false })).toBeVisible();
  await expect(page.getByText(/^Panel \d/)).toHaveCount(0);
  await page.goto("/nowhere");
  await expect(page.getByText("There is no page here.")).toBeVisible();
  await page.getByRole("link", { name: "Go to Screens" }).click();
  await expect(page).toHaveURL(/\/screens$/);
});

test("a prayer widget says what it shows on a layout with sun times", async ({ page }) => {
  await reset(page, "demo");
  await signIn(page, "/layouts/living-room");
  await page.getByRole("button", { name: "Sun times", exact: true }).click();
  await expect(page.getByText(/^Daily rhythm: sun times/)).toBeVisible();
  await page.goto("/layouts/living-room/pages/now");
  await expect(page.getByRole("button", { name: /^Part \d, Next prayer: Shows the next sun time\. Change$/ })).toBeVisible();
  await openRegion(page, "card2");
  await expect(editor(page, /^Next prayer/).getByText("Shows the next sun time: this layout's daily rhythm is not prayer times.")).toBeVisible();
  await shot(page, "sun-part");
});

test("a search box's hint fits in it on every page", async ({ page }) => {
  await reset(page);
  await signIn(page, "/layouts/living-room/pages/markets");
  await openRegion(page, "board");
  await editor(page, /^Board/).getByRole("button", { name: "Add a market" }).click();
  const search = page.getByRole("dialog", { name: "MARKETS board" }).getByRole("searchbox");
  const over = await search.evaluate((el: HTMLInputElement) => {
    const css = getComputedStyle(el);
    const pen = document.createElement("canvas").getContext("2d")!;
    pen.font = css.font;
    return pen.measureText(el.placeholder).width - (el.clientWidth - parseFloat(css.paddingLeft) - parseFloat(css.paddingRight));
  });
  expect(over).toBeLessThanOrEqual(0);
});
