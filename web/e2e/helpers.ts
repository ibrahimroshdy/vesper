import { expect, type Page, test } from "@playwright/test";

export const PASSWORD = "vesper-dev"; // the mock hub's test password (src/mock/seed.ts)

/** `fresh`: a new hub, before its first password. */
export async function reset(page: Page, seed: "plain" | "demo" = "plain", fresh = false) {
  const r = await page.request.post("/api/__mock/reset", { data: { seed, ...(fresh ? { password: null } : {}) } });
  expect(r.status()).toBe(204);
}

export async function signIn(page: Page, next = "/screens") {
  await page.goto(`/login?next=${encodeURIComponent(next)}`);
  await page.getByLabel("Password", { exact: true }).fill(PASSWORD);
  await page.getByRole("button", { name: "Sign in" }).click();
  await expect(page).toHaveURL(new RegExp(`${next.replace(/[?]/g, "\\?")}$`));
}

/** A phone project: below 768 px. */
export const isPhone = (page: Page) => (page.viewportSize()?.width ?? 1280) < 768;

/** No element trims its text with an ellipsis, and no "…" anywhere in the page's words. */
export async function expectNoEllipsis(page: Page) {
  const cut = await page.evaluate(() => {
    const out: string[] = [];
    for (const el of Array.from(document.querySelectorAll<HTMLElement>("body *"))) {
      const cs = getComputedStyle(el);
      if (cs.textOverflow === "ellipsis" && el.scrollWidth > el.clientWidth + 1)
        out.push(`${el.tagName} ${el.textContent?.slice(0, 40)}`);
      if (cs.webkitLineClamp && cs.webkitLineClamp !== "none") out.push(`line-clamp on ${el.tagName}`);
    }
    if (document.body.innerText.includes("…")) out.push("an ellipsis character in the text");
    if (document.body.innerText.includes("\u00b7")) out.push("a middle dot in the text");
    return out;
  });
  expect(cut, "text cut short").toEqual([]);
}

/** Nothing scrolls sideways: not the page, not the one scroller. */
export async function expectNoSideScroll(page: Page) {
  const wide = await page.evaluate(() => {
    const root = document.documentElement;
    const main = document.getElementById("scroll-root");
    return {
      page: root.scrollWidth - root.clientWidth,
      main: main ? main.scrollWidth - main.clientWidth : 0,
    };
  });
  expect(wide.page, "page scrolls sideways").toBeLessThanOrEqual(0);
  expect(wide.main, "main scrolls sideways").toBeLessThanOrEqual(0);
}

const shotsDir = process.env.SHOTS_DIR ?? "test-results/shots";
export async function shot(page: Page, name: string) {
  await page.screenshot({ path: `${shotsDir}/${test.info().project.name}/${name}.png`, fullPage: false });
}

/** Open the bar's or a row's "More" menu and pick an item. */
export async function menu(page: Page, label: string, item: string) {
  await page.getByRole("button", { name: label }).click();
  await page.getByRole("menuitem", { name: item }).click();
}

/** Pick an option in one of the panel's own Selects. */
export async function choose(page: Page, label: RegExp | string, option: string) {
  await page.getByRole("button", { name: label }).click();
  await page.getByRole("option", { name: option, exact: true }).click();
}

/** A browser wide enough for the three-pane editor (from 1024 px). */
export const isDesk = (page: Page) => (page.viewportSize()?.width ?? 1280) >= 1024;

/** Where a region's options are: the right pane on a desktop, else the widget sheet. */
export function editor(page: Page, name?: RegExp) {
  return isDesk(page) ? page.locator("[data-pane]") : page.getByRole("dialog", name ? { name } : undefined).last();
}

/** Open a part of the picture by its region id. */
export async function openRegion(page: Page, id: string) {
  await page.locator(`[data-region="${id}"]`).click();
  await expect(page).toHaveURL(new RegExp(`region=${id}`));
}

/** The layout as the hub has it now. */
export async function live(page: Page, slug = "living-room") {
  return (await (await page.request.get(`/api/v1/layouts/${slug}`)).json()) as {
    rev: number;
    layout: Record<string, unknown> & { pages: Record<string, { regions: Record<string, { kind: string; options: Record<string, unknown> }> }> };
  };
}

/** Close a picker: Done on a phone's sheet, Escape on a desktop's popover. */
export async function closePicker(page: Page) {
  const done = page.getByRole("button", { name: "Done", exact: true });
  if (await done.isVisible().catch(() => false)) await done.click();
  else await page.keyboard.press("Escape");
}
