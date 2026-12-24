/** The example hub the panel's tests use (`src/mock/hub.ts`), as a visitor of the demo finds it. */
import example from "../../../fixtures/demo/layout.json";
import type { Layout, LayoutDetail, NewAgentKey } from "../api/types";
import { createHub, type HubOptions, mockFetch } from "../mock/hub";
import { MOCK_PASSWORD } from "../mock/seed";
import { exampleWidgets, ZONE } from "./data";

const HUB_URL = "http://192.168.1.10:7900";
const LAYOUT = "/api/v1/layouts/living-room";
const HOUR = 3_600_000;
const HOME = { name: "Cairo", country: "Egypt", admin: null, lat: 30.0444, lon: 31.2357, zone: ZONE, countryCode: "EG" };

/** The hub as a visitor finds it: two screens, one waiting, and a few hours of history. */
export async function demoHub(draw: HubOptions["draw"], now = () => Date.now()): Promise<typeof fetch> {
  let ago = 5 * HOUR;
  const hub = createHub({
    seed: "demo",
    clock: () => now() - ago,
    draw,
    widgets: () => exampleWidgets(now() - ago),
    version: import.meta.env.VITE_APP_VERSION || "demo",
    hubUrl: HUB_URL,
  });
  const owner = mockFetch(hub, "192.168.1.20");
  const send = async <T>(method: string, url: string, body: unknown, as: typeof fetch = owner, headers = {}): Promise<T> => {
    const r = await as(url, { method, body: JSON.stringify(body), headers: { "content-type": "application/json", ...headers } });
    if (!r.ok) throw new Error(`${method} ${url}: ${await r.text()}`);
    return (r.status === 204 ? null : await r.json()) as T;
  };
  const change = async (edit: (l: Layout) => Partial<Layout>, headers = {}, at = LAYOUT) => {
    const now = (await (await owner(at)).json()) as LayoutDetail;
    await send("PUT", at, { layout: { ...now.layout, ...edit(now.layout) }, baseRev: now.rev }, owner, headers);
  };
  await send("POST", "/api/v1/auth/login", { password: MOCK_PASSWORD });

  const place = (l: Layout) => ({ ...(example as Partial<Layout>), home: HOME, calendar: { ...l.calendar!, rhythm: "sun" as const } });
  await change(place, {}, "/api/v1/layouts/kitchen");
  await change((l) => ({ ...place(l), theme: "day" }));
  ago = 3 * HOUR;
  await change((l) => ({
    custom: [{ id: "custom-1", name: "AGENDA", template: "hero" }],
    pages: { "custom-1": { regions: { hero: { kind: "agenda", options: { days: 3 } } } } },
    rotation: [l.rotation[0]!, { page: "custom-1", enabled: true, dwell: 14, colour: null }, ...l.rotation.slice(1)],
  }));
  ago = HOUR;
  const { key } = await send<NewAgentKey>("POST", "/api/v1/keys", { name: "Desk agent", canChange: true });
  await change(
    (l) => ({ rotation: l.rotation.map((s) => (s.page === "money" ? { ...s, enabled: false } : s.page === "weather" ? { ...s, dwell: 20 } : s)) }),
    { authorization: `Bearer ${key}` },
  );
  ago = 0;
  return owner;
}
