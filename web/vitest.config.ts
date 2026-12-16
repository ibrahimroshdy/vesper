import { defineConfig } from "vitest/config";

// Logic tests in node (no DOM): when a component holds logic worth
// testing, the logic moves to lib/ and the component calls it. Kit components are
// checked by rendering them to static markup with react-dom/server.
export default defineConfig({
  test: {
    environment: "node",
    include: ["src/**/*.test.{ts,tsx}"],
    env: { TZ: "Africa/Cairo" },
    testTimeout: 60_000,
  },
});
