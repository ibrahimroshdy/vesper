// The panel's pictures for the docs, against a real hub (tools/docs-shots.sh starts it).
// HUB is its address, OUT the folder for the PNGs, VESPER_SHOTS_PASSWORD the throwaway password.
// Playwright and its Chromium come from web/node_modules (the panel's own e2e install).
// Each page at 390 (a phone) and 1440 (a desktop) in the day palette, two in the night palette.
import { mkdirSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const { chromium } = await import(pathToFileURL(join(root, 'web/node_modules/@playwright/test/index.mjs')).href);

const HUB = process.env.HUB;
const OUT = process.env.OUT;
const PASSWORD = process.env.VESPER_SHOTS_PASSWORD;
if (!HUB || !OUT || !PASSWORD) throw new Error('HUB, OUT and VESPER_SHOTS_PASSWORD are needed');
mkdirSync(OUT, { recursive: true });

const PHONE = { viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true, deviceScaleFactor: 1 };
const DESK = { viewport: { width: 1440, height: 900 }, isMobile: false, hasTouch: false, deviceScaleFactor: 1 };

const browser = await chromium.launch();
const failed = [];

async function context(device, colorScheme, tag) {
  const ctx = await browser.newContext({ ...device, colorScheme, timezoneId: process.env.VESPER_SHOTS_ZONE ?? 'Europe/London', locale: 'en-GB', baseURL: HUB });
  const page = await ctx.newPage();
  const snap = async (name) => {
    await page.waitForTimeout(2500);
    await page.screenshot({ path: join(OUT, `${name}-${tag}.png`) });
  };
  const step = async (name, fn) => {
    try {
      await fn();
      await snap(name);
    } catch (e) {
      failed.push(`${name}-${tag}: ${String(e).split('\n')[0]}`);
    }
  };
  return { ctx, page, snap, step };
}

async function signIn(page) {
  await page.goto('/login');
  await page.getByLabel('Password', { exact: true }).fill(PASSWORD);
  await page.getByRole('button', { name: 'Sign in' }).click();
  await page.waitForURL(/\/screens$/);
}

async function waitingCode(page) {
  const r = await page.request.get('/api/v1/screens');
  const j = await r.json();
  return j.pending.find((p) => p.suggestedName === 'Kitchen')?.code;
}

for (const [device, tag] of [
  [PHONE, '390'],
  [DESK, '1440'],
]) {
  const { ctx, page, step } = await context(device, 'light', tag);
  await step('login', async () => {
    await page.goto('/login');
  });
  await signIn(page);
  const code = await waitingCode(page);
  await step('screens', async () => {
    await page.goto('/screens');
  });
  await step('claim', async () => {
    await page.goto(`/screens?claim=${code}`);
    const sheet = page.getByRole('dialog', { name: 'Claim a screen' });
    await sheet.getByLabel('Name').fill('Kitchen');
  });
  await step('screen', async () => {
    await page.goto('/screens/living-room');
  });
  await step('layouts', async () => {
    await page.goto('/layouts');
  });
  await step('rotation', async () => {
    await page.goto('/layouts/living-room');
  });
  await step('page', async () => {
    await page.goto('/layouts/living-room/pages/weather');
  });
  await step('widget', async () => {
    await page.goto('/layouts/living-room/pages/weather?region=tiles');
  });
  await step('applied', async () => {
    const pane = tag === '1440' ? page.locator('[data-pane]') : page.getByRole('dialog').last();
    await pane.getByRole('button', { name: 'Rain', exact: true }).click();
    await pane.getByRole('button', { name: /^Apply/ }).click();
    await page.getByText(/applied to 1 screen/).waitFor({ timeout: 10_000 });
  });
  await step('picker-place', async () => {
    await page.goto('/layouts/living-room');
    await page.getByRole('button', { name: /^Place: / }).click();
    const dialog = page.getByRole('dialog', { name: "The layout's place" });
    await dialog.getByRole('searchbox').fill('Lon');
    await dialog.getByRole('button', { name: /^London/ }).first().waitFor({ timeout: 15_000 });
  });
  await step('picker-symbol', async () => {
    await page.goto('/layouts/living-room/pages/markets?region=hero');
    const pane = tag === '1440' ? page.locator('[data-pane]') : page.getByRole('dialog').last();
    await pane.getByRole('button', { name: 'Add a market' }).click();
    await page.getByRole('button', { name: /^Add / }).first().waitFor({ timeout: 15_000 });
  });
  await step('history', async () => {
    await page.goto('/history');
  });
  await step('history-compare', async () => {
    await page.goto('/history');
    await page.getByRole('button', { name: /Compare$/ }).first().click();
    await page.getByRole('slider').waitFor();
  });
  await step('templates', async () => {
    await page.goto('/templates');
  });
  await step('settings', async () => {
    await page.goto('/settings');
  });
  await step('calendar-add', async () => {
    await page.goto('/settings');
    await page.locator('section', { has: page.getByRole('heading', { name: 'Calendars' }) }).getByRole('button', { name: 'Add calendar' }).click();
    const sheet = page.getByRole('dialog');
    await sheet.getByRole('button', { name: 'Sign in' }).click();
    await sheet.getByLabel('Apple ID').fill('someone@example.com');
  });
  await step('agent-add', async () => {
    await page.goto('/settings');
    await page.getByRole('button', { name: 'Add agent' }).click();
    await page.getByRole('dialog').getByLabel('Name').fill('Desk agent');
  });
  await step('messages', async () => {
    await page.goto('/messages');
    await page.getByRole('textbox', { name: 'Message' }).fill('Dinner is ready');
    await page.getByRole('textbox', { name: /^Title/ }).fill('Kitchen');
  });
  await ctx.close();
}

// The night palette: the panel follows the device's light or dark setting.
{
  const { ctx, page, step } = await context(DESK, 'dark', '1440-night');
  await signIn(page);
  await step('screen', async () => {
    await page.goto('/screens/living-room');
  });
  await step('page', async () => {
    await page.goto('/layouts/living-room/pages/now');
  });
  await ctx.close();
}
{
  const { ctx, page, step } = await context(PHONE, 'dark', '390-night');
  await signIn(page);
  await step('screens', async () => {
    await page.goto('/screens');
  });
  await ctx.close();
}

await browser.close();
if (failed.length) {
  console.error(`docs-shots: ${failed.length} picture(s) not taken:\n  ${failed.join('\n  ')}`);
  process.exitCode = 1;
}
