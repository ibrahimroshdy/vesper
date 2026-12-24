import { expect, test } from "@playwright/test";
import { expectNoSideScroll, PASSWORD, reset, shot } from "./helpers";

test("a new hub asks for its first password, once", async ({ page }) => {
  await reset(page, "plain", true);
  await page.goto("/");
  await expect(page.getByText("Choose a password for this hub.")).toBeVisible();
  const field = page.getByLabel("Password", { exact: true });
  await field.fill("too short");
  await page.getByRole("button", { name: "Set password" }).click();
  await expect(page.getByText("Use at least 12 characters")).toBeVisible();
  await field.fill("correct horse battery");
  await expectNoSideScroll(page);
  await shot(page, "first-password");
  await page.getByRole("button", { name: "Set password" }).click();
  await expect(page).toHaveURL(/\/screens$/);

  // The next browser signs in with it.
  await page.context().clearCookies();
  await page.goto("/");
  await expect(page.getByText("Sign in to change your screens.")).toBeVisible();
  await field.fill("correct horse battery");
  await page.getByRole("button", { name: "Sign in" }).click();
  await expect(page).toHaveURL(/\/screens$/);
});

test("somebody else chose it first: the form signs in instead", async ({ page }) => {
  await reset(page, "plain", true);
  await page.goto("/");
  await expect(page.getByRole("button", { name: "Set password" })).toBeVisible();
  await reset(page);
  await page.getByLabel("Password", { exact: true }).fill(PASSWORD + PASSWORD);
  await page.getByRole("button", { name: "Set password" }).click();
  await expect(page.getByText("This hub has a password already")).toBeVisible();
  await expect(page.getByRole("button", { name: "Sign in" })).toBeVisible();
});
