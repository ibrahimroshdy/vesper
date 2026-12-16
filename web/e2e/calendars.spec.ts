/**
 * Calendars in Settings (decisions D48 to D50), against the mock hub: the config file's are read
 * only; one is added by its link, two by signing in; a panel calendar is renamed, its account's
 * password changed, and removed. Nothing is cut short or scrolls sideways at any size.
 */
import { expect, type Page, test } from "@playwright/test";
import { expectNoEllipsis, expectNoSideScroll, menu, reset, shot, signIn } from "./helpers";

const section = (page: Page) => page.locator("section", { has: page.getByRole("heading", { name: "Calendars" }) });
const sheet = (page: Page) => page.getByRole("dialog");

/** Whether the panel still holds `text` in a component's state, or a field shows it. */
async function held(page: Page, text: string): Promise<boolean> {
  return page.evaluate((text) => {
    type Fiber = { memoizedState: unknown; child: Fiber | null; sibling: Fiber | null };
    const root = Array.from(document.querySelectorAll("body, body *")).find((el) =>
      Object.keys(el).some((k) => k.startsWith("__reactContainer$")),
    ) as unknown as Record<string, { stateNode: { current: Fiber } }> | undefined;
    const key = root && Object.keys(root).find((k) => k.startsWith("__reactContainer$"));
    if (!root || !key) throw new Error("no React root on the page");
    const seen = new Set<unknown>();
    const has = (v: unknown, depth: number): boolean => {
      if (typeof v === "string") return v.includes(text);
      if (!v || typeof v !== "object" || depth > 4 || seen.has(v) || v instanceof Node) return false;
      seen.add(v);
      return Object.values(v).some((x) => has(x, depth + 1));
    };
    // A component's hooks are a list: each one's own value, then the next.
    const inHooks = (state: unknown): boolean => {
      let hook = state as { memoizedState?: unknown; next?: unknown } | null;
      for (let i = 0; hook && typeof hook === "object" && i < 200; i++) {
        if (has(hook.memoizedState, 0)) return true;
        hook = (hook.next ?? null) as typeof hook;
      }
      return false;
    };
    const todo: (Fiber | null)[] = [root[key]!.stateNode.current];
    while (todo.length) {
      const f = todo.pop();
      if (!f) continue;
      if (inHooks(f.memoizedState)) return true;
      todo.push(f.child, f.sibling);
    }
    return Array.from(document.querySelectorAll("input")).some((i) => i.value.includes(text));
  }, text);
}

test.beforeEach(async ({ page }) => {
  await reset(page);
  await signIn(page, "/settings");
});

test("a calendar by its link: read first, the reason shown, then in the list", async ({ page }) => {
  const list = section(page);
  await expect(list.getByText("From the config file, calendar.example.com")).toHaveCount(3);
  await expect(list.getByRole("button", { name: /actions$/ })).toHaveCount(0);
  await list.getByRole("button", { name: "Add calendar" }).click();
  await sheet(page).getByRole("button", { name: "Add calendar" }).click();
  await expect(sheet(page).getByText("Paste the calendar's link")).toBeVisible();
  await sheet(page).getByLabel("Link", { exact: true }).fill("https://calendar.example.com/page");
  await sheet(page).getByLabel("Name", { exact: true }).fill("Club");
  await sheet(page).getByRole("button", { name: "Add calendar" }).click();
  await expect(sheet(page).getByText("That link does not give a calendar.")).toBeVisible();
  await expectNoEllipsis(page);
  await shot(page, "calendars-link");
  await sheet(page).getByLabel("Link", { exact: true }).fill("webcal://calendar.example.com/club.ics?token=sekrit");
  await sheet(page).getByRole("button", { name: "Add calendar" }).click();
  await expect(page.getByText("Added Club: 12 events, 3 coming up")).toBeVisible();
  await expect(list.getByText("Link, calendar.example.com")).toBeVisible();
  await expect(page.locator("body")).not.toContainText("sekrit");
  await expectNoSideScroll(page);
});

test("iCloud: a refused password, then tick, rename, add, and the account goes with its last", async ({ page }) => {
  const list = section(page);
  await list.getByRole("button", { name: "Add calendar" }).click();
  await sheet(page).getByRole("button", { name: "Sign in" }).click();
  await expect(sheet(page).getByRole("link", { name: "Apple's help" })).toHaveAttribute("href", "https://support.apple.com/en-us/102654");
  await sheet(page).getByLabel("Apple ID").fill("someone@example.com");
  await sheet(page).getByLabel("App-specific password").fill("wrong");
  await sheet(page).getByRole("button", { name: "Find calendars" }).click();
  await expect(sheet(page).getByText("Apple did not accept the Apple ID or app-specific password")).toBeVisible();
  await sheet(page).getByLabel("App-specific password").fill("mock-app-pass-word");
  await sheet(page).getByRole("button", { name: "Find calendars" }).click();
  const ticks = sheet(page).getByRole("switch");
  await expect(ticks).toHaveCount(3);
  for (const t of await ticks.all()) await expect(t).toHaveAttribute("aria-checked", "false");
  await ticks.nth(0).click();
  await ticks.nth(1).click();
  await expect(sheet(page).getByText("At most 16 characters; this is 18")).toBeVisible();
  await expect(sheet(page).getByRole("button", { name: "Add 2 calendars" })).toBeDisabled();
  await sheet(page).getByLabel("Name on the walls").nth(1).fill("Shared");
  await expectNoEllipsis(page);
  await shot(page, "calendars-sign-in");
  await sheet(page).getByRole("button", { name: "Add 2 calendars" }).click();
  await expect(page.getByText("Added 2 calendars")).toBeVisible();
  await expect(list.getByText("iCloud, someone@example.com")).toHaveCount(2);

  await menu(page, "Home actions", "Name or colour");
  await sheet(page).getByLabel("Name", { exact: true }).fill("Choir");
  await sheet(page).getByRole("button", { name: "Save" }).click();
  await expect(list.getByRole("button", { name: "Choir actions" })).toBeVisible();

  await menu(page, "Choir actions", "Sign in again");
  await sheet(page).getByLabel("App-specific password").fill("mock-app-pass-word");
  await sheet(page).getByRole("button", { name: "Save password" }).click();
  await expect(page.getByText("Signed in again")).toBeVisible();

  await menu(page, "Choir actions", "Remove");
  await sheet(page).getByRole("button", { name: "Remove" }).click();
  await expect(page.getByText("Removed Choir", { exact: true })).toBeVisible();
  await menu(page, "Shared actions", "Remove");
  await expect(sheet(page).getByText(/the saved password is deleted too/)).toBeVisible();
  await sheet(page).getByRole("button", { name: "Remove" }).click();
  await expect(page.getByText("Removed Shared and the account's password")).toBeVisible();
  await expectNoEllipsis(page);
  await expectNoSideScroll(page);
});

test("a link or a password is gone from the page once its sheet closes", async ({ page }) => {
  const list = section(page);
  const link = "https://calendar.example.com/club.ics?token=sekrit-link";
  const throwAway = async () => {
    await page.keyboard.press("Escape");
    await page.getByRole("button", { name: "Throw away" }).click();
    await expect(page.getByRole("dialog")).toHaveCount(0);
  };

  // Typed, then thrown away.
  await list.getByRole("button", { name: "Add calendar" }).click();
  await sheet(page).getByLabel("Link", { exact: true }).fill(link);
  expect(await held(page, "sekrit-link"), "the check sees what is held").toBe(true);
  await throwAway();
  expect(await held(page, "sekrit-link")).toBe(false);

  await list.getByRole("button", { name: "Add calendar" }).click();
  await sheet(page).getByRole("button", { name: "Sign in" }).click();
  const password = sheet(page).getByLabel("App-specific password");
  // Never the panel's own saved password, nor an offer to save this one as it.
  await expect(password).toHaveAttribute("autocomplete", "new-password");
  await password.fill("sekrit-word");
  expect(await held(page, "sekrit-word")).toBe(true);
  await throwAway();
  expect(await held(page, "sekrit-word")).toBe(false);

  // Saved: a link, an account, a new link, a new password.
  await list.getByRole("button", { name: "Add calendar" }).click();
  await sheet(page).getByLabel("Link", { exact: true }).fill(link);
  await sheet(page).getByLabel("Name", { exact: true }).fill("Club");
  await sheet(page).getByRole("button", { name: "Add calendar" }).click();
  await expect(page.getByText("Added Club: 12 events, 3 coming up")).toBeVisible();
  await expect(page.getByRole("dialog")).toHaveCount(0);
  expect(await held(page, "sekrit-link")).toBe(false);

  await menu(page, "Club actions", "Name, colour or link");
  await sheet(page).getByLabel("New link").fill(link);
  await sheet(page).getByRole("button", { name: "Save" }).click();
  await expect(page.getByText("Saved Club")).toBeVisible();
  await expect(page.getByRole("dialog")).toHaveCount(0);
  expect(await held(page, "sekrit-link")).toBe(false);

  await list.getByRole("button", { name: "Add calendar" }).click();
  await sheet(page).getByRole("button", { name: "Sign in" }).click();
  await sheet(page).getByLabel("Apple ID").fill("someone@example.com");
  await sheet(page).getByLabel("App-specific password").fill("mock-app-pass-word");
  await sheet(page).getByRole("button", { name: "Find calendars" }).click();
  await sheet(page).getByRole("switch").nth(0).click();
  await sheet(page).getByRole("button", { name: "Add 1 calendar" }).click();
  await expect(list.getByText("iCloud, someone@example.com")).toHaveCount(1);
  await expect(page.getByRole("dialog")).toHaveCount(0);
  expect(await held(page, "mock-app-pass-word")).toBe(false);

  await menu(page, "Home actions", "Sign in again");
  await expect(sheet(page).getByLabel("App-specific password")).toHaveAttribute("autocomplete", "new-password");
  await sheet(page).getByLabel("App-specific password").fill("mock-app-pass-word");
  await sheet(page).getByRole("button", { name: "Save password" }).click();
  await expect(page.getByText("Signed in again")).toBeVisible();
  await expect(page.getByRole("dialog")).toHaveCount(0);
  expect(await held(page, "mock-app-pass-word")).toBe(false);
});
