/**
 * The mock hub's starting data. Invented for development and tests; the real hub seeds
 * from `Layout::default()` and the YAML config.
 */
import { type Layout, SCREENS } from "../api/types";

/** The mock hub's owner password. A test value, used only against the mock. */
export const MOCK_PASSWORD = "vesper-dev";
/** The password the mock's CalDAV server takes, for any username (an iCloud app-specific password's shape). */
export const MOCK_CALDAV_PASSWORD = "mock-app-pass-word";

/** Today's wall as the plan describes `Layout::default()`, as far as the panel can know it. */
export function defaultLayout(): Layout {
  return {
    rotation: SCREENS.map((screen) => ({ screen, enabled: true, dwell: 14, colour: null })),
    theme: "auto",
    formats: { date: "weekday-day-month", clock: "24h", temperature: "c" },
    // vesper-types DEFAULT_STRIP_ZONES and DEFAULT_MARKETS (b04eed2).
    zones: { home: "Africa/Cairo", strip: ["America/Edmonton", "America/Toronto", "America/Los_Angeles", "America/New_York"] },
    markets: ["^GSPC", "^DJI", "^IXIC", "^RUT", "^VIX", "^TNX", "DX-Y.NYB"],
    money: ["^CASE30", "EGP=X", "GC=F", "SI=F", "BZ=F", "CL=F"],
    // v2 (C1): every field has a default; a v1 layout reads as this.
    units: { wind: "kmh", rain: "mm" },
    home: null,
    screens: {},
    custom: [],
  };
}
