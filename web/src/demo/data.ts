/**
 * The demo's data: the example set the documentation's pictures are drawn from
 * (`fixtures/demo/widgets.json`) moved to now, and two made-up calendars. Every source says
 * "Example data": nothing here was read from anywhere.
 */
import example from "../../../fixtures/demo/widgets.json";
import type { WidgetData } from "../api/types";

export const ZONE = "Africa/Cairo";
const SOURCE = "Example data";
/** Read again this often, as a hub does. */
const EVERY = 30_000;

type Event = [day: number, at: string | null, end: string | null, title: string];
const CALENDARS: { name: string; colour: string; events: Event[] }[] = [
  {
    name: "Family",
    colour: "blue",
    events: [
      [0, "18:30", "19:30", "Swimming lesson"],
      [1, "16:00", "16:45", "Dentist"],
      [1, "19:30", "21:30", "Dinner with friends"],
      [2, null, null, "School trip"],
      [4, "10:00", "11:30", "Farmers market"],
    ],
  },
  {
    name: "Work",
    colour: "orange",
    events: [
      [0, "17:00", "17:30", "Weekly review"],
      [1, "10:00", "11:00", "Planning"],
      [2, "14:00", "14:45", "Demo"],
      [3, "11:30", "12:00", "One to one"],
    ],
  },
];

/** `ms` in the demo's zone, as "2026-10-22T12:30". */
const local = (ms: number) =>
  new Intl.DateTimeFormat("sv-SE", { timeZone: ZONE, dateStyle: "short", timeStyle: "short" }).format(ms).replace(" ", "T");

/** Is this market open at `ms`? New York and Cairo by their weekdays and hours, the rest always: it is an example. */
function trading(market: string, ms: number): boolean {
  if (market !== "US" && market !== "EGX") return true;
  const [zone, days, from, to] =
    market === "EGX" ? ["Africa/Cairo", "Sun Mon Tue Wed Thu", "10:00", "14:30"] : ["America/New_York", "Mon Tue Wed Thu Fri", "09:30", "16:00"];
  const part = (o: Intl.DateTimeFormatOptions) => new Intl.DateTimeFormat("en-GB", { timeZone: zone, ...o }).format(ms);
  const at = part({ hour: "2-digit", minute: "2-digit" });
  return days!.includes(part({ weekday: "short" })) && at >= from! && at < to!;
}

interface Hour {
  time: string;
  temperatureC: number;
  weatherCode: number;
}

function weather(payload: { hourly: Hour[] } & Record<string, unknown>, now: number) {
  // The example's day, from the hour it is: each hour of the next 24 takes that hour's reading.
  const hourly = [...Array(24)].map((_, i) => {
    const time = `${local(now + i * 3_600_000).slice(0, 13)}:00`;
    const like = payload.hourly.find((h) => h.time.slice(11, 13) === time.slice(11, 13))!;
    return { ...like, time };
  });
  const hour = Number(hourly[0]!.time.slice(11, 13));
  const { temperatureC, weatherCode } = hourly[0]!;
  return { ...payload, hourly, temperatureC, apparentC: temperatureC, weatherCode, isDay: hour >= 7 && hour < 18 };
}

function calendar(now: number) {
  const date = (day: number) => local(now + day * 86_400_000).slice(0, 10);
  const items = CALENDARS.flatMap((c) =>
    c.events.map(([day, at, end, summary], i) => ({
      uid: `${c.name.toLowerCase()}-${i}@example.com`,
      summary,
      startDate: date(day),
      startTime: at,
      ...(end ? { endTime: end } : {}),
      allDay: at === null,
      recurring: false,
      feed: c.name,
      colour: c.colour,
    })),
  ).sort((a, b) => `${a.startDate}${a.startTime ?? ""}`.localeCompare(`${b.startDate}${b.startTime ?? ""}`));
  const feeds = CALENDARS.map((c) => ({
    name: c.name,
    colour: c.colour,
    updatedAt: new Date(now).toISOString(),
    stale: false,
    events: c.events.length,
    upcoming: c.events.length,
    skipped: 0,
    firstOnly: 0,
  }));
  return { zone: ZONE, today: date(0), horizonDays: 7, items, feeds };
}

/** Every widget as `/api/v1/widgets` would answer now. */
export function exampleWidgets(ms = Date.now()): WidgetData[] {
  const now = Math.floor(ms / EVERY) * EVERY;
  const read = { updatedAt: new Date(now).toISOString(), source: SOURCE };
  const moved = (example as { id: string; payload: Record<string, unknown> }[]).map((w) => {
    let payload = w.payload;
    if ("provenance" in payload) payload = { ...payload, provenance: SOURCE };
    if (w.id === "weather") payload = weather(payload as Parameters<typeof weather>[0], now);
    if (w.id === "markets")
      payload = {
        ...payload,
        quotes: (payload.quotes as { market: string }[]).map((q) => ({
          ...q,
          isClosed: !trading(q.market, now),
          asOf: now / 1000 - 60,
        })),
      };
    return { ...w, ...read, payload };
  });
  const cal = { id: "calendar", ok: true, stale: false, ...read, source: CALENDARS.map((c) => c.name).join(", "), payload: calendar(now) };
  return [...moved, cal] as unknown as WidgetData[];
}
