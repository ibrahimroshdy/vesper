import { defineConfig } from "@playwright/test";

/**
 * The panel against the mock hub (VITE_MOCK=1), at 375 (a 375 by 667 phone, the smallest the
 * spec names), 768, 1280 and 1440 px, each in both palettes. One worker: the mock hub is one
 * in-memory hub, reset before each test. `shots-390-light` runs only the screenshot walk
 * (e2e/shots.spec.ts), which also runs at 1440 in the day palette.
 * The run against a real hub (a temp DATA_DIR) is the hub's own job once its API exists.
 */
const port = process.env.E2E_PORT ?? "7911";

const sizes = {
  phone: { width: 375, height: 667, isMobile: true, hasTouch: true },
  tablet: { width: 768, height: 1024, isMobile: false, hasTouch: true },
  desktop: { width: 1280, height: 800, isMobile: false, hasTouch: false },
  wide: { width: 1440, height: 900, isMobile: false, hasTouch: false },
} as const;

export default defineConfig({
  testDir: "./e2e",
  workers: 1,
  fullyParallel: false,
  retries: 0,
  timeout: 90_000,
  reporter: process.env.CI ? [["list"], ["html", { open: "never" }]] : "list",
  use: {
    baseURL: `http://127.0.0.1:${port}`,
    browserName: "chromium",
    trace: "retain-on-failure",
    timezoneId: "Africa/Cairo",
  },
  webServer: {
    command: `npx vite --host 127.0.0.1 --port ${port}`,
    env: { VITE_MOCK: "1", VITE_MOCK_SEED: "plain", PORT: port },
    url: `http://127.0.0.1:${port}/`,
    timeout: 60_000,
    reuseExistingServer: !process.env.CI,
  },
  projects: [
    ...Object.entries(sizes).flatMap(([name, s]) =>
      (["light", "dark"] as const).map((colorScheme) => ({
        name: `${name}-${s.width}-${colorScheme}`,
        use: {
          viewport: { width: s.width, height: s.height },
          isMobile: s.isMobile,
          hasTouch: s.hasTouch,
          colorScheme,
        },
      })),
    ),
    {
      name: "shots-390-light",
      testMatch: /shots\.spec\.ts/,
      use: { viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true, colorScheme: "light" as const },
    },
  ],
});
