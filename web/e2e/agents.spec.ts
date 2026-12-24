/** Settings' Agents: a key made, shown once with the hub's MCP address, listed and removed. */
import { expect, test } from "@playwright/test";
import { expectNoEllipsis, expectNoSideScroll, reset, shot, signIn } from "./helpers";

test("an agent gets a key that is shown once, and loses it when it is removed", async ({ page }) => {
  await reset(page, "plain");
  await signIn(page, "/settings");
  const agents = page.getByRole("region", { name: "Agents" });
  await expect(agents.getByText(/^No agents yet/)).toBeVisible();
  await agents.getByRole("button", { name: "Add agent" }).click();
  const add = page.getByRole("dialog", { name: "Add an agent" });
  await add.getByRole("button", { name: "Make its key" }).click();
  await expect(add.getByText("Give it a name, such as Desk agent.")).toBeVisible();
  await add.getByLabel("Name").fill("Desk agent");
  await add.getByRole("button", { name: "Only look" }).click();
  await expect(add.getByText(/changes nothing/)).toBeVisible();
  await shot(page, "agent-add");
  await add.getByRole("button", { name: "Make its key" }).click();

  const made = page.getByRole("dialog", { name: "Desk agent is added" });
  await expect(made.getByText(/^vsp_\w{43}$/)).toBeVisible();
  await expect(made.getByText(/^http:\/\/[^ ]+\/mcp$/)).toBeVisible();
  await expect(made.getByText(/"Authorization": "Bearer vsp_/)).toBeVisible();
  await expectNoEllipsis(page);
  await expectNoSideScroll(page);
  await shot(page, "agent-key");
  await made.getByRole("button", { name: "Done" }).click();

  await expect(agents.getByText("Only looks, not used yet")).toBeVisible();
  await expect(page.getByText(/^vsp_/)).toHaveCount(0);
  await agents.scrollIntoViewIfNeeded();
  await shot(page, "agents");
  await agents.getByRole("button", { name: "Remove Desk agent" }).click();
  await page.getByRole("dialog", { name: "Remove Desk agent?" }).getByRole("button", { name: "Remove" }).click();
  await expect(agents.getByText(/^No agents yet/)).toBeVisible();
});
