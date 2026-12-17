/**
 * An edit that is open: nobody's change is lost under it, "Throw away" throws it away, every way
 * out asks first, a sign-in in the middle keeps it, and making, forgetting or deleting a thing
 * ends on the right page.
 */
import { expect, type Page, test } from "@playwright/test";
import { editor, isDesk, isPhone, live, menu, openRegion, reset, shot, signIn } from "./helpers";

test.beforeEach(async ({ page }) => {
  await reset(page);
});

const WEATHER = "/layouts/living-room/screens/weather";
const question = (page: Page) => page.getByRole("dialog", { name: "Throw away this change?" });
const rain = (page: Page) => editor(page, /^Tiles/).getByRole("button", { name: "Rain", exact: true });
const applyButton = (page: Page) => editor(page).getByRole("button", { name: /^Apply/ });

/** The weather tiles open with Rain switched off and not applied. */
async function edited(page: Page) {
  await signIn(page, "/layouts/living-room");
  await page.getByRole("button", { name: /^WEATHER, / }).click();
  await expect(page).toHaveURL(new RegExp(`${WEATHER}$`));
  await openRegion(page, "tiles");
  await rain(page).click();
  await expect(rain(page)).toHaveAttribute("aria-pressed", "false");
}

/** A change made from another phone. */
async function elsewhere(page: Page, change: (l: Record<string, unknown>) => Record<string, unknown>) {
  const now = await live(page);
  const r = await page.request.put("/api/v1/layouts/living-room", { data: { layout: change(now.layout), baseRev: now.rev } });
  expect(r.status()).toBe(200);
}

test("a change made elsewhere survives an edit that was open before it", async ({ page }) => {
  await edited(page);
  await elsewhere(page, (l) => ({ ...l, theme: "night" }));
  // The first Apply learns of it, the edit stays, and the second one lands on top of it.
  await applyButton(page).click();
  await expect(page.getByText("Someone changed this layout first. You are looking at the latest now.")).toBeVisible();
  await expect(rain(page)).toHaveAttribute("aria-pressed", "false");
  await expect(applyButton(page)).toBeEnabled();
  await applyButton(page).click();
  await expect.poll(async () => (await live(page)).rev).toBe(3);
  const after = await live(page);
  expect(after.layout.theme).toBe("night");
  expect(after.layout.screens.weather!.regions.tiles!.options.show).not.toContain("rain");
});

test("Throw away throws the edit away", async ({ page }) => {
  await edited(page);
  if (isDesk(page)) {
    // Another part.
    await page.locator('[data-region="hours"]').click();
    await question(page).getByRole("button", { name: "Throw away" }).click();
    await expect(page).toHaveURL(/region=hours/);
    await expect(applyButton(page)).toBeDisabled();
    await page.locator('[data-region="tiles"]').click();
  } else {
    await editor(page).getByRole("button", { name: "Close" }).click();
    await question(page).getByRole("button", { name: "Throw away" }).click();
    await expect(page).toHaveURL(new RegExp(`${WEATHER}$`));
    await expect(page.getByRole("dialog")).toHaveCount(0);
    await openRegion(page, "tiles");
  }
  await expect(rain(page)).toHaveAttribute("aria-pressed", "true");
  await expect(applyButton(page)).toBeDisabled();
});

test("Throw away closes a naming sheet, and Back is not left pointing at it", async ({ page }) => {
  await signIn(page, "/layouts/living-room");
  await menu(page, "Layout actions", "Rename");
  const sheet = page.getByRole("dialog", { name: "Rename layout" });
  await sheet.getByLabel("Name").fill("Lounge");
  await sheet.getByRole("button", { name: "Close" }).click();
  await question(page).getByRole("button", { name: "Throw away" }).click();
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await expect(page).toHaveURL(/\/layouts\/living-room$/);

  await page.goto("/walls");
  await page.getByRole("button", { name: "Claim a wall" }).first().click();
  const claim = page.getByRole("dialog", { name: "Claim a wall" });
  await claim.getByLabel("Name").fill("Hall");
  await claim.getByRole("button", { name: "Close" }).click();
  await question(page).getByRole("button", { name: "Throw away" }).click();
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await expect(page).toHaveURL(/\/walls$/);
});

test("Back asks before it loses an edit, as often as it is pressed", async ({ page }) => {
  await edited(page);
  await page.goBack();
  await question(page).getByRole("button", { name: "Keep editing" }).click();
  await expect(question(page)).toHaveCount(0);
  await expect(rain(page)).toHaveAttribute("aria-pressed", "false");
  // As soon as a hand can: the question's own entry is off the history by then.
  await page.waitForTimeout(150);
  await page.goBack();
  await question(page).getByRole("button", { name: "Throw away" }).click();
  await expect(page).toHaveURL(new RegExp(`${WEATHER}$`));
  await expect(question(page)).toHaveCount(0);
  // One more is the page before, not a dead press.
  await page.goBack();
  await expect(page).toHaveURL(/\/layouts\/living-room$/);
});

test("an applied edit leaves Back with one step to each page", async ({ page }) => {
  await edited(page);
  await applyButton(page).click();
  await expect(page).toHaveURL(new RegExp(`${WEATHER}$`));
  await page.goBack();
  await expect(page).toHaveURL(/\/layouts\/living-room$/);
});

test("a sheet dragged down with an edit in it asks, and comes back", async ({ page }) => {
  test.skip(!isPhone(page), "a phone's gesture");
  await edited(page);
  const bar = editor(page).locator("h2").first();
  const b = (await bar.boundingBox())!;
  const cdp = await page.context().newCDPSession(page);
  const x = b.x + 40;
  const touch = (type: string, y?: number) =>
    cdp.send("Input.dispatchTouchEvent", { type: type as "touchStart", touchPoints: y === undefined ? [] : [{ x, y }] });
  await touch("touchStart", b.y + 5);
  for (let d = 20; d <= 420; d += 40) await touch("touchMove", b.y + 5 + d);
  await touch("touchEnd");
  await expect(question(page)).toBeVisible();
  await question(page).getByRole("button", { name: "Keep editing" }).click();
  await expect(rain(page)).toBeInViewport();
  await expect(rain(page)).toHaveAttribute("aria-pressed", "false");
});

test("the desktop's other ways out ask too: Escape, a screen in the rotation, the sidebar", async ({ page }) => {
  test.skip(!isDesk(page), "the three-pane editor");
  await edited(page);
  await page.locator("body").press("Escape");
  await question(page).getByRole("button", { name: "Keep editing" }).click();
  await expect(rain(page)).toHaveAttribute("aria-pressed", "false");

  await page.getByRole("complementary", { name: "Rotation" }).getByRole("link", { name: /SKY/ }).click();
  await question(page).getByRole("button", { name: "Keep editing" }).click();
  await expect(page).toHaveURL(/screens\/weather/);
  await expect(rain(page)).toHaveAttribute("aria-pressed", "false");

  await page.getByRole("link", { name: "History" }).first().click();
  await question(page).getByRole("button", { name: "Throw away" }).click();
  await expect(page).toHaveURL(/\/history$/);
  expect((await live(page)).rev).toBe(1);
});

test("a session that ends in the middle of an edit keeps it through the sign-in", async ({ page }) => {
  await edited(page);
  await page.context().clearCookies();
  await applyButton(page).click();
  await expect(page).toHaveURL(/\/login/);
  await page.getByLabel("Password", { exact: true }).fill("vesper-dev");
  await page.getByRole("button", { name: "Sign in" }).click();
  await expect(page).toHaveURL(/region=tiles/);
  await expect(rain(page)).toHaveAttribute("aria-pressed", "false");
  await expect(applyButton(page)).toBeEnabled();
  // Once: the next visit starts clean.
  await page.reload();
  await expect(rain(page)).toHaveAttribute("aria-pressed", "true");
});

test("a new screen and a new layout open when they are made", async ({ page }) => {
  await signIn(page, "/layouts/living-room");
  await page.getByRole("button", { name: "New screen" }).click();
  const s = page.getByRole("dialog", { name: "New screen" });
  await s.getByLabel("Name").fill("Eid");
  await s.getByRole("button", { name: "Make it" }).click();
  await expect(page).toHaveURL(/\/layouts\/living-room\/screens\/custom-1$/);
  await page.waitForTimeout(300);
  await expect(page).toHaveURL(/\/layouts\/living-room\/screens\/custom-1$/);

  await page.goto("/layouts");
  await page.getByRole("button", { name: "New layout" }).first().click();
  const n = page.getByRole("dialog", { name: "New layout" });
  await n.getByLabel("Name").fill("Guest room");
  await n.getByRole("button", { name: "Create" }).click();
  await expect(page).toHaveURL(/\/layouts\/guest-room$/);
  await page.waitForTimeout(300);
  await expect(page).toHaveURL(/\/layouts\/guest-room$/);
  await shot(page, "new-layout");

  // And deleted: back on the list, which says so, not on the layout that is gone.
  await menu(page, "Layout actions", "Delete layout");
  await page.getByRole("dialog", { name: "Delete Guest room?" }).getByRole("button", { name: "Delete layout" }).click();
  await expect(page).toHaveURL(/\/layouts$/);
  await page.waitForTimeout(300);
  await expect(page).toHaveURL(/\/layouts$/);
  await expect(page.getByText("Guest room is deleted")).toBeVisible();
});

test("Enter does what the sheet's button does", async ({ page }) => {
  await signIn(page, "/layouts/living-room");
  await menu(page, "Layout actions", "Rename");
  const sheet = page.getByRole("dialog", { name: "Rename layout" });
  await sheet.getByLabel("Name").press("Enter");
  // Nothing changed yet: nothing to apply.
  await expect(sheet).toBeVisible();
  await sheet.getByLabel("Name").fill("Lounge");
  await sheet.getByLabel("Name").press("Enter");
  await expect(page.getByText("Renamed to Lounge. Its link stays the same.")).toBeVisible();
  await expect(page.getByRole("dialog")).toHaveCount(0);
});
