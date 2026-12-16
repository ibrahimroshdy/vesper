/**
 * Panel v2 end to end against the mock hub (plan Task C, C9): the picture is the interface, every
 * option type from the catalog's schema changed by taps alone, hold to compare, the change flash,
 * the desktop's keys, the rotation's Off tray, new screens from templates, Play, the pickers and
 * History's before and after. Every test runs at 375, 768, 1280 and 1440 px in both palettes.
 */
import { expect, type Page, test } from "@playwright/test";
import { choose, closePicker, editor, expectNoEllipsis, expectNoSideScroll, isDesk, isPhone, live, openRegion, reset, shot, signIn } from "./helpers";

test.beforeEach(async ({ page }) => {
  await reset(page);
});

const apply = (page: Page) => editor(page).getByRole("button", { name: /^Apply/ }).click();

test("tap a part, switch a tile off, see the change outlined, apply live, see it flash, undo", async ({ page }) => {
  await signIn(page, "/layouts/living-room/screens/weather");
  // The screen's three parts and the top bar, on every screen.
  await expect(page.locator("[data-region]")).toHaveCount(4);
  await openRegion(page, "tiles");
  const ed = editor(page, /^Tiles/);
  await expect(ed.getByRole("button", { name: "Rain", exact: true })).toHaveAttribute("aria-pressed", "true");
  await ed.getByRole("button", { name: "Rain", exact: true }).click();
  await expect(ed.getByRole("button", { name: "Rain", exact: true })).toHaveAttribute("aria-pressed", "false");
  // The draft's difference is outlined on the picture before anything is applied.
  await expect(page.locator("[data-changed]").first()).toBeVisible();
  await expectNoEllipsis(page);
  await expectNoSideScroll(page);
  await shot(page, "widget-draft");
  await apply(page);
  await expect(page.getByText("WEATHER: Rain off, applied to 1 wall")).toBeVisible();
  await expect(page.locator("[data-flash]").first()).toBeAttached();
  await shot(page, "widget-applied");
  expect((await live(page)).layout.screens.weather!.regions.tiles!.options.show).toEqual(["humidity", "wind", "hilo"]);

  await page.getByRole("button", { name: "Undo" }).click();
  await expect(page.getByText("Undone")).toBeVisible();
  await expect.poll(async () => (await live(page)).layout.screens.weather?.regions.tiles?.options.show ?? null).toBeNull();
});

test("hold the picture, or Shift, to see the version before", async ({ page }) => {
  await signIn(page, "/layouts/living-room/screens/weather");
  await page.getByRole("button", { name: "30 s", exact: true }).click();
  await expect(page.getByText("WEATHER on screen 30 s, applied to 1 wall")).toBeVisible();
  const pic = page.locator("[data-picture]").first();
  await expect(pic).toHaveAttribute("data-showing", "after");
  if (isDesk(page)) {
    await page.keyboard.down("Shift");
    await expect(pic).toHaveAttribute("data-showing", "before");
    await page.keyboard.up("Shift");
  } else {
    const box = (await pic.boundingBox())!;
    await page.mouse.move(box.x + 8, box.y + box.height - 8);
    await page.mouse.down();
    await expect(pic).toHaveAttribute("data-showing", "before");
    await shot(page, "hold-before");
    await page.mouse.up();
  }
  await expect(pic).toHaveAttribute("data-showing", "after");
});

test("toggle, choices, a count and the inherit choice, from the schema", async ({ page }) => {
  await signIn(page, "/layouts/living-room/screens/now");
  await openRegion(page, "slab");
  let ed = editor(page, /^Clock/);
  await ed.getByRole("switch", { name: "Seconds" }).click();
  await ed.getByRole("button", { name: "12 hour", exact: true }).click();
  await apply(page);
  await expect(page.getByText(/^NOW: Seconds off, and 1 more change, applied to 1 wall$/)).toBeVisible();
  expect((await live(page)).layout.screens.now!.regions.slab!.options).toEqual({ seconds: false, hours: "12h" });

  await page.goto("/layouts/living-room/screens/weather");
  await openRegion(page, "tiles");
  ed = editor(page, /^Tiles/);
  await expect(ed.getByRole("button", { name: "Same as layout" }).first()).toHaveAttribute("aria-pressed", "true");
  await ed.getByRole("button", { name: "mph", exact: true }).click();
  await apply(page);
  await expect(page.getByText("WEATHER: Wind mph, applied to 1 wall")).toBeVisible();

  await openRegion(page, "hours");
  ed = editor(page, /^Next hours/);
  await ed.getByRole("button", { name: "36", exact: true }).click();
  await expect(ed.locator("output").first()).toHaveText("36");
  await apply(page);
  await expect(page.getByText("WEATHER: Hours 24 → 36, applied to 1 wall")).toBeVisible();

  // More than four choices: a list in a sheet or a popover, with a check mark.
  await page.goto("/layouts/living-room/screens/sky");
  await openRegion(page, "prayer");
  ed = editor(page, /^Next prayer/);
  await choose(page, /^Method/, "Umm al-Qura");
  await apply(page);
  await expect(page.getByText("SKY: Method Umm al-Qura, applied to 1 wall")).toBeVisible();

  // The five prayers as chips.
  await openRegion(page, "prayers");
  ed = editor(page, /^Prayers/);
  await ed.getByRole("button", { name: "Isha", exact: true }).click();
  await apply(page);
  await expect(page.getByText(/^SKY: Prayers removed isha, applied to 1 wall$/)).toBeVisible();
  expect((await live(page)).layout.screens.sky!.regions.prayers!.options.prayers).toEqual(["fajr", "dhuhr", "asr", "maghrib"]);
});

test("a place from the picker, and cities as chips", async ({ page }) => {
  // Weather and prayers are read for the layout's place (W1): it is set once, on the layout page.
  await signIn(page, "/layouts/living-room");
  await page.getByRole("button", { name: /^Place: Cairo\. Change/ }).click();
  const picker = page.getByRole("dialog", { name: "The layout's place" });
  const search = picker.getByRole("searchbox", { name: "Search a city" });
  await expect(search).toHaveAttribute("enterkeyhint", "search");
  await expect(search).toHaveAttribute("inputmode", "search");
  await search.fill("L");
  await expect(picker.getByText("One more letter.")).toBeVisible();
  await search.fill("Lon");
  const london = picker.getByRole("button", { name: /^London.*United Kingdom/ }).first();
  await expect(london).toContainText("2 h behind");
  await expect(picker.locator("mark").first()).toHaveText("Lon");
  await expectNoEllipsis(page);
  await shot(page, "place-picker");
  await london.click();
  await expect(page.getByText("Home London, applied to 1 wall")).toBeVisible();
  const after = await live(page);
  expect(after.layout.home).toMatchObject({ name: "London", zone: "Europe/London" });
  expect(after.layout.zones).toMatchObject({ home: "Europe/London" });

  // Recents come first next time.
  await page.getByRole("button", { name: /^Place: London/ }).click();
  await expect(page.getByRole("dialog", { name: "The layout's place" }).getByRole("heading", { name: "Recent" })).toBeVisible();
  await closePicker(page);

  // The map's home is the widget's own: picking one leaves the layout's place alone.
  await page.goto("/layouts/living-room/screens/world");
  await openRegion(page, "map");
  const map = editor(page, /^Map/);
  await map.getByRole("button", { name: /^Home: Same as layout, London\. Change/ }).click();
  const home = page.getByRole("dialog", { name: "Home" });
  await home.getByRole("searchbox", { name: "Search a city" }).fill("tok");
  await home.getByRole("button", { name: /^Tokyo/ }).click();
  await expect(map.getByRole("button", { name: /^Home: Tokyo\. Change/ })).toBeVisible();
  await apply(page);
  await expect(page.getByText("WORLD: Home Tokyo, applied to 1 wall")).toBeVisible();
  const mapped = await live(page);
  expect(mapped.layout.home).toMatchObject({ name: "London" });
  expect(mapped.layout.screens.world!.regions.map!.options.home).toMatchObject({ name: "Tokyo", zone: "Asia/Tokyo" });

  // WORLD's clocks follow the layout's zones until a city is added; then they are places.
  await page.goto("/layouts/living-room/screens/world");
  await openRegion(page, "clocks");
  const clocks = editor(page, /^Clocks/);
  await expect(clocks.getByText("Edmonton, Toronto, Los Angeles, New York")).toBeVisible();
  await clocks.getByRole("button", { name: "Add a city" }).click();
  const cities = page.getByRole("dialog", { name: "Cities" });
  await cities.getByRole("searchbox", { name: "Search a city" }).fill("tok");
  await cities.getByRole("button", { name: /^Tokyo/ }).click();
  await closePicker(page);
  await expect(clocks.getByRole("list", { name: "Cities" }).locator("li")).toHaveCount(5);
  await apply(page);
  await expect(page.getByText("WORLD: Cities added Tokyo, applied to 1 wall")).toBeVisible();
  const opts = (await live(page)).layout.screens.world!.regions.clocks!.options.cities as { name: string }[];
  expect(opts.map((c) => c.name)).toEqual(["Edmonton", "Toronto", "Los Angeles", "New York", "Tokyo"]);
});

test("the markets board: groups, add, full, and the layout's own list", async ({ page }) => {
  await signIn(page, "/layouts/living-room/screens/markets");
  await openRegion(page, "board");
  const ed = editor(page, /^Board/);
  await expect(ed.getByText("7 of 8 places used. Hold a chip to move it.")).toBeVisible();
  await ed.getByRole("button", { name: "Add a market" }).click();
  const picker = page.getByRole("dialog", { name: "MARKETS board" });
  await picker.getByRole("button", { name: "Metals", exact: true }).click();
  await expect(picker.getByRole("button", { name: "Add Silver" })).toBeVisible();
  await expect(picker.getByRole("button", { name: "Add Nasdaq" })).toHaveCount(0);
  await picker.getByRole("button", { name: "Add Gold" }).click();
  await expect(picker.getByText("8 of 8 places used. Hold a chip to move it")).toBeVisible();
  await picker.getByRole("button", { name: "Add Silver" }).click();
  await expect(picker.getByText("Board is full")).toBeVisible();
  await shot(page, "symbol-picker");
  await closePicker(page);
  await ed.getByRole("button", { name: "Remove VIX" }).click();
  await apply(page);
  await expect(page.getByText("Markets: added GC=F, and 1 more change, applied to 1 wall")).toBeVisible();
  expect((await live(page)).layout.markets).toEqual(["^GSPC", "^DJI", "^IXIC", "^RUT", "^TNX", "DX-Y.NYB", "GC=F"]);
});

test("checks and machines from the live lists", async ({ page }) => {
  await signIn(page, "/layouts/living-room/screens/homelab");
  await openRegion(page, "checks");
  let ed = editor(page, /^Checks/);
  await expect(ed.getByRole("button", { name: "Every check" })).toHaveAttribute("aria-pressed", "true");
  await ed.getByRole("button", { name: "Pick checks" }).click();
  const list = page.getByRole("dialog", { name: "Checks on HOMELAB" });
  await list.getByRole("searchbox").fill("pho");
  await list.getByRole("button", { name: /^photos/ }).click();
  await closePicker(page);
  await apply(page);
  await expect(page.getByText(/^HOMELAB: Checks added tools_photos/)).toBeVisible();
  expect((await live(page)).layout.screens.homelab!.regions.checks!.options.checks).toEqual(["tools_photos"]);

  await openRegion(page, "machines");
  ed = editor(page, /^Machines/);
  await ed.getByRole("button", { name: "Pick machines" }).click();
  await page.getByRole("dialog", { name: "Machines on HOMELAB" }).getByRole("button", { name: /^pve/ }).click();
  await closePicker(page);
  await ed.getByRole("button", { name: "Disk", exact: true }).click();
  await apply(page);
  await expect(page.getByText(/^HOMELAB: Machines added pve/)).toBeVisible();
  expect((await live(page)).layout.screens.homelab!.regions.machines!.options).toEqual({ machines: ["pve"], bars: ["cpu", "mem"] });
});

test("a new screen from a template: another widget per part, a date format, a symbol, a name, a colour", async ({ page }) => {
  await signIn(page, "/layouts/living-room?new=screen");
  const sheet = page.getByRole("dialog", { name: "New screen" });
  await sheet.getByRole("button", { name: /Big and three/ }).click();
  await sheet.getByLabel("Name").fill("Eid");
  await shot(page, "new-screen");
  await sheet.getByRole("button", { name: "Make it" }).click();
  await expect(page).toHaveURL(/\/layouts\/living-room\/screens\/custom-1$/);
  await expect(page.getByText("New screen Eid, applied to 1 wall")).toBeVisible();
  // Its four parts and the top bar.
  await expect(page.locator("[data-region]")).toHaveCount(5);

  // The first M part holds a date: a date format by its cards, today written out.
  await openRegion(page, "side1");
  let ed = editor(page, /^Date/);
  await ed.getByRole("button", { name: /^\d{4}-\d{2}-\d{2}$/ }).click();
  await apply(page);
  await expect(page.getByText(/^Eid: Format iso, applied to 1 wall$/)).toBeVisible();

  // Put a ticker in the second, pick its market, label it.
  await openRegion(page, "side2");
  ed = editor(page);
  await ed.getByRole("button", { name: "Put another widget here" }).click();
  await ed.getByRole("button", { name: "Ticker", exact: true }).click();
  await ed.getByRole("button", { name: /^Symbol: S&P 500/ }).click();
  const pick = page.getByRole("dialog", { name: "Symbol" });
  await pick.getByRole("searchbox").fill("gold");
  await pick.getByRole("button", { name: "Pick Gold" }).click();
  await expect(ed.getByRole("button", { name: /^Symbol: Gold/ })).toBeVisible();
  await ed.getByLabel("Label").fill("Gold here");
  await apply(page);
  await expect(page.getByText(/^Eid: Ticker in place of Now, applied to 1 wall$/)).toBeVisible();
  expect((await live(page)).layout.screens["custom-1"]!.regions.side2).toEqual({ kind: "ticker", options: { symbol: "GC=F", label: "Gold here" } });

  // A countdown in the third, its tile in a poster colour.
  await openRegion(page, "side3");
  ed = editor(page);
  await ed.getByRole("button", { name: "Put another widget here" }).click();
  await ed.getByRole("button", { name: "Countdown", exact: true }).click();
  await ed.getByRole("button", { name: "Pink", exact: true }).click();
  await apply(page);
  await expect(page.getByText(/^Eid: Countdown in place of Next prayer, applied to 1 wall$/)).toBeVisible();
  expect((await live(page)).layout.screens["custom-1"]!.regions.side3).toEqual({ kind: "countdown", options: { tile: "pink" } });

  // Renamed, then gone.
  await page.getByRole("button", { name: "Screen actions" }).click();
  await page.getByRole("menuitem", { name: "Rename" }).click();
  await page.getByRole("dialog", { name: "Rename screen" }).getByLabel("Name").fill("Feast");
  await page.getByRole("dialog", { name: "Rename screen" }).getByRole("button", { name: "Apply" }).click();
  await expect(page.getByText("Renamed Feast, applied to 1 wall")).toBeVisible();
  await page.getByRole("button", { name: "Screen actions" }).click();
  await page.getByRole("menuitem", { name: "Delete screen" }).click();
  await page.getByRole("dialog", { name: "Delete Feast?" }).getByRole("button", { name: "Delete screen" }).click();
  await expect(page).toHaveURL(/\/layouts\/living-room$/);
  expect((await live(page)).layout.custom).toEqual([]);
});

test("the desktop's keys: arrows between parts, Escape, Cmd Z", async ({ page }) => {
  test.skip(!isDesk(page), "the three panes are a desktop's");
  await signIn(page, "/layouts/living-room/screens/weather");
  // The screen's three parts and the top bar, on every screen.
  await expect(page.locator("[data-region]")).toHaveCount(4);
  await page.keyboard.press("ArrowRight");
  await expect(page).toHaveURL(/region=now/);
  await expect(page.locator("[data-pane]").getByRole("heading", { name: "Now" })).toBeVisible();
  await page.keyboard.press("ArrowRight");
  await expect(page).toHaveURL(/region=tiles/);
  await page.keyboard.press("ArrowDown");
  await expect(page).toHaveURL(/region=hours/);
  await page.keyboard.press("Escape");
  await expect(page).not.toHaveURL(/region=/);
  await page.getByRole("button", { name: "60 s", exact: true }).click();
  await expect(page.getByText("WEATHER on screen 60 s, applied to 1 wall")).toBeVisible();
  await page.keyboard.press("ControlOrMeta+z");
  await expect(page.getByText("Undone")).toBeVisible();
  await expect.poll(async () => ((await live(page)).layout.rotation as { screen: string; dwell: number }[])[4]!.dwell).toBe(14);
});

test("the rotation: Off by dragging, Play at four times", async ({ page }) => {
  await signIn(page, "/layouts/living-room");
  if (isDesk(page)) {
    const money = page.locator('ol[aria-label="Rotation"] li[data-screen="money"]');
    const off = page.getByRole("region", { name: "Off" });
    const a = (await money.boundingBox())!;
    const b = (await off.boundingBox())!;
    await page.mouse.move(a.x + a.width / 2, a.y + a.height / 2);
    await page.mouse.down();
    await page.mouse.move(a.x + a.width / 2, a.y + a.height / 2 + 10, { steps: 4 });
    await page.mouse.move(b.x + 40, b.y + b.height / 2, { steps: 16 });
    await page.mouse.up();
  } else {
    // A phone switches a screen off on its own page.
    await page.getByRole("button", { name: /^MONEY, 7 in the loop/ }).click();
    await page.getByRole("switch", { name: "MONEY in the rotation" }).click();
    await page.goto("/layouts/living-room");
  }
  await expect(page.getByRole("list", { name: "Off" }).locator('li[data-screen="money"]')).toBeVisible();
  await expect(page.getByText("7 screens, 1 min 38 s a loop, on Living room")).toBeVisible();
  await shot(page, "rotation-off");
  expect(((await live(page)).layout.rotation as { screen: string; enabled: boolean }[]).find((s) => s.screen === "money")!.enabled).toBe(false);

  await page.getByRole("button", { name: "Play the rotation" }).click();
  const play = page.getByRole("dialog", { name: "Play, four times as fast" });
  await expect(play.getByText("NOW, 14 s on the wall")).toBeVisible();
  await expect(play.getByText("HOMELAB, 14 s on the wall")).toBeVisible({ timeout: 6_000 });
  await shot(page, "play");
});

test("History: before and after with the change outlined, a compare slider, restore", async ({ page }) => {
  await signIn(page, "/layouts/living-room/screens/weather");
  await openRegion(page, "tiles");
  await editor(page, /^Tiles/).getByRole("button", { name: "Rain", exact: true }).click();
  await apply(page);
  await expect(page.getByText("WEATHER: Rain off, applied to 1 wall")).toBeVisible();

  await page.goto("/history");
  const pair = page.getByRole("button", { name: "Living room: WEATHER: Rain off. Compare" });
  await expect(pair.locator("[data-changed]")).toHaveCount(1);
  await page.getByRole("button", { name: "Living room", exact: true }).click();
  await expect(page).toHaveURL(/layout=living-room/);
  await shot(page, "history-pairs");
  await pair.click();
  const sheet = page.getByRole("dialog", { name: "Living room, rev 2" });
  const slider = sheet.getByRole("slider");
  await expect(slider).toHaveAttribute("aria-valuenow", "50");
  await slider.focus();
  await page.keyboard.press("ArrowLeft");
  await expect(slider).toHaveAttribute("aria-valuenow", "45");
  await expect(sheet.getByText("This is live")).toBeVisible();
  await shot(page, "history-compare");
  await sheet.getByRole("button", { name: "Close" }).last().click();

  await page.getByRole("button", { name: "Living room: Started from the wall's config. Compare" }).locator("..").getByRole("button", { name: "Restore" }).click();
  await page.getByRole("dialog", { name: "Restore rev 1 of Living room?" }).getByRole("button", { name: "Restore" }).click();
  await expect(page.getByText("Applied to 1 wall")).toBeVisible();
  await expect.poll(async () => (await live(page)).layout.screens.weather?.regions.tiles ?? null).toBeNull();
});

test("a phone fits 375 by 667 on every new page, sheets open", async ({ page }) => {
  await signIn(page, "/layouts/living-room/screens/weather?region=tiles");
  for (const r of [
    "/layouts/living-room/screens/weather?region=tiles",
    "/layouts/living-room/screens/now?region=slab",
    "/layouts/living-room/screens/sky?region=prayer",
    "/layouts/living-room?play=1",
    "/walls/living-room",
  ]) {
    await page.goto(r);
    await page.waitForLoadState("networkidle");
    await expectNoEllipsis(page);
    await expectNoSideScroll(page);
    // Every field a person types in is 16 px, so a phone never zooms.
    const small = await page.evaluate(() =>
      [...document.querySelectorAll<HTMLInputElement>("input:not([type=hidden])")].filter((i) => parseFloat(getComputedStyle(i).fontSize) < 16).length,
    );
    expect(small, r).toBe(0);
  }
});

test("the Vesper version, once and quietly: the rail, or the foot of Walls on a phone, and Settings", async ({ page }) => {
  await signIn(page, "/walls");
  const line = page.locator("[data-version]");
  if (isPhone(page)) {
    await expect(page.getByRole("main").locator("[data-version]")).toHaveText("v0.0.0");
    await expect(page.getByRole("navigation", { name: "Main" }).locator("[data-version]")).toHaveCount(0);
  } else {
    await expect(page.locator("aside [data-version]")).toHaveText("v0.0.0");
    await expect(page.getByRole("main").locator("[data-version]")).toBeHidden();
  }
  expect(await line.first().evaluate((el) => getComputedStyle(el).fontSize)).toBe("12px");
  await page.goto("/settings");
  await expect(page.getByText("Vesper v0.0.0", { exact: true })).toBeVisible();
});
