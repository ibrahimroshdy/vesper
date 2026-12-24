/**
 * Settings' About (the version, the licence, where the screen's readings come from) and the place
 * picker's credit to its geocoder.
 */
import { expect, test } from "@playwright/test";
import { expectNoEllipsis, expectNoSideScroll, reset, shot, signIn } from "./helpers";

test("Settings says the licence and where the screen's readings come from", async ({ page }) => {
  await reset(page, "demo");
  await signIn(page, "/settings");
  const about = page.getByRole("region", { name: "About" });
  await expect(about.getByText("Vesper v0.0.0", { exact: true })).toBeVisible();
  await expect(about.getByText("Free software under AGPL-3.0-only, with no warranty.")).toBeVisible();
  await expect(about.getByRole("link", { name: "The licence" })).toHaveAttribute("href", "/licence.txt");
  await expect(about.getByRole("link", { name: "Notices and third-party licences" })).toHaveAttribute("href", "/notices.txt");
  const sources = about.getByRole("list", { name: "Data sources" });
  for (const name of ["Open-Meteo", "Aladhan", "Nager.Date", "Yahoo Finance", "Natural Earth", "The IANA tz database"])
    await expect(sources.getByText(name, { exact: true })).toBeVisible();
  await expect(sources.getByText(/based on GeoNames/)).toBeVisible();
  // The two links are the hub's own text files, never the panel.
  expect(await (await page.request.get("/licence.txt")).text()).toContain("GNU AFFERO GENERAL PUBLIC LICENSE");
  expect(await (await page.request.get("/notices.txt")).text()).toContain("Vesper: third-party notices");
  await about.scrollIntoViewIfNeeded();
  await expectNoEllipsis(page);
  await expectNoSideScroll(page);
  await shot(page, "about");
});

test("the place picker credits Open-Meteo and GeoNames under its results", async ({ page }) => {
  await reset(page, "demo");
  await signIn(page, "/layouts/living-room");
  await page.getByRole("button", { name: /^Place: Cairo\. Change/ }).click();
  const picker = page.getByRole("dialog", { name: "The layout's place" });
  await expect(picker.getByText(/^Places from/)).toHaveCount(0);
  await picker.getByRole("searchbox", { name: "Search a city" }).fill("Lon");
  await expect(picker.getByRole("button", { name: /^London.*United Kingdom/ }).first()).toBeVisible();
  await expect(picker.getByText("Places from Open-Meteo, location data based on GeoNames.")).toBeVisible();
  await expect(picker.getByRole("link", { name: "Open-Meteo" })).toHaveAttribute("href", "https://open-meteo.com/");
  await expectNoSideScroll(page);
  await shot(page, "place-picker-credit");
});
