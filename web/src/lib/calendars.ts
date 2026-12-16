/**
 * Calendars in words and the add flows' rules (D48 to D50): what a feed's row says, what the
 * add sheet checks before it asks the hub, and the bodies it sends. The hub checks everything
 * again; this only says it early.
 */
import { HubError } from "../api/client";
import {
  CALENDAR_NAME_MAX,
  CALENDAR_PASSWORD_MAX,
  CALENDAR_URL_MAX,
  CALENDAR_USERNAME_MAX,
  type AddAccountBody,
  type AddLinkBody,
  type CalendarFeed,
  type CalendarList,
  type CalendarProvider,
  type CalendarReadStatus,
  type CalendarSignIn,
  type FoundCalendar,
  MARKER_COLOURS,
  type MarkerColour,
} from "../api/types";
import { errorMessage } from "./errors";
import { when } from "./format";
import { plural } from "./utils";

/** Where a feed comes from, in a few words: the config file, a link's host, an account. */
export function sourceWords(f: CalendarFeed): string {
  if (f.source === "config") return `From the config file, ${f.host || "a link"}`;
  if (f.kind === "link") return `Link, ${f.host}`;
  const a = f.account;
  if (!a) return f.host;
  return a.provider === "icloud" ? `iCloud, ${a.username}` : `${a.server}, ${a.username}`;
}

/** What a feed's reads say: when it last read, what it holds, what it left out. */
export function readWords(s: CalendarReadStatus | null, now = Date.now()): string {
  if (!s || !s.updatedAt) return "Not read yet";
  const parts = [`Read ${when(s.updatedAt, now)}`, `${plural(s.events, "event")}, ${s.upcoming} coming up`];
  if (s.skipped > 0) parts.push(`${s.skipped} left out, not readable`);
  if (s.firstOnly > 0) parts.push(`${s.firstOnly} repeating, first date only`);
  return parts.join(". ");
}

/** The feed's trouble, if any, in one line: the hub's own words. */
export function troubleWords(s: CalendarReadStatus | null): string | null {
  if (!s) return null;
  if (s.error) return s.updatedAt ? `Stale: ${say(s.error)}` : say(s.error);
  return s.stale ? "Stale" : null;
}

/** Only the panel's own feeds are changed here; the config's are changed in the file. */
export const editable = (f: CalendarFeed): f is CalendarFeed & { id: number } => f.source === "panel" && f.id !== null;

/** How many more fit, the config's and the panel's together. */
export const roomLeft = (l: Pick<CalendarList, "feeds" | "max">) => Math.max(0, l.max - l.feeds.length);

/** The first marker colour no feed has yet, else blue. */
export function freeColour(used: MarkerColour[]): MarkerColour {
  return MARKER_COLOURS.find((c) => !used.includes(c)) ?? "blue";
}

/** A hub sentence, its first letter a capital unless it starts with a host. */
export function say(s: string): string {
  const first = s.split(" ")[0] ?? "";
  if (!/^[a-z]/.test(s) || first.includes(".")) return s;
  return s[0]!.toUpperCase() + s.slice(1);
}

/** An error for the screen: the hub's words, or the panel's one line. */
export const errorWords = (e: unknown) => say(errorMessage(e));

/** Whether two names are one to the hub: capitals make no difference, A to Z only. */
export const sameName = (a: string, b: string) => {
  const fold = (s: string) => s.trim().replace(/[A-Z]/g, (c) => c.toLowerCase());
  return fold(a) === fold(b);
};

/** Why a name cannot be used yet, or null. `taken` are the other feeds' names. */
export function nameProblem(name: string, taken: string[]): string | null {
  const n = name.trim();
  if (!n) return "Give it a name";
  if ([...n].length > CALENDAR_NAME_MAX) return `At most ${CALENDAR_NAME_MAX} characters; this is ${[...n].length}`;
  if (taken.some((t) => sameName(t, n))) return `Another calendar is called ${n}`;
  return null;
}

/** Why a pasted link cannot be read, or null. */
export function linkProblem(url: string): string | null {
  const u = url.trim();
  if (!u) return "Paste the calendar's link";
  if (u.length > CALENDAR_URL_MAX) return "That link is too long";
  if (!/^(https?|webcals?):\/\/[^\s/?#]+/i.test(u)) return "Paste the calendar's link: it starts with https:// or webcal://";
  return null;
}

/** The sign-in form as the owner fills it. */
export interface SignInForm {
  provider: CalendarProvider;
  server: string;
  username: string;
  password: string;
}

/** Each field's problem before anything is sent, by the hub's key. */
export function signInProblems(f: SignInForm): Partial<Record<"server" | "username" | "password", string>> {
  const out: Partial<Record<"server" | "username" | "password", string>> = {};
  if (f.provider === "caldav") {
    const s = f.server.trim();
    if (!s) out.server = "Enter the server's address, like https://caldav.example.com";
    else if (!/^https?:\/\/[^\s/?#]+/i.test(s)) out.server = "The address starts with https://";
    else if (s.length > CALENDAR_URL_MAX) out.server = "That address is too long";
  }
  const u = f.username.trim();
  if (!u) out.username = f.provider === "icloud" ? "Enter your Apple ID" : "Enter your username";
  else if ([...u].length > CALENDAR_USERNAME_MAX) out.username = `At most ${CALENDAR_USERNAME_MAX} characters`;
  const p = f.password.trim();
  if (!p) out.password = f.provider === "icloud" ? "Enter an app-specific password" : "Enter your password";
  else if ([...p].length > CALENDAR_PASSWORD_MAX) out.password = `At most ${CALENDAR_PASSWORD_MAX} characters`;
  return out;
}

export function signInBody(f: SignInForm): CalendarSignIn {
  return {
    provider: f.provider,
    ...(f.provider === "caldav" ? { server: f.server.trim() } : {}),
    username: f.username.trim(),
    password: f.password.trim(),
  };
}

export function linkBody(url: string, name: string, colour: MarkerColour | null): AddLinkBody {
  return { url: url.trim(), name: name.trim(), ...(colour ? { colour } : {}) };
}

/** A found calendar as the checklist keeps it: ticked or not, under the name it will have. */
export interface Picked {
  id: string;
  ticked: boolean;
  name: string;
  colour: MarkerColour | null;
}

/** The checklist from what the hub found: none ticked; the name and colour the server gave. */
export const picksFrom = (found: FoundCalendar[]): Picked[] =>
  found.map((c) => ({ id: c.id, ticked: false, name: c.name, colour: c.colour }));

/** Tick or untick one. */
export const tick = (picks: Picked[], id: string, on: boolean): Picked[] =>
  picks.map((p) => (p.id === id ? { ...p, ticked: on } : p));

/** Rename one before it is added (a server's name may be longer than a feed's). */
export const renamePick = (picks: Picked[], id: string, name: string): Picked[] =>
  picks.map((p) => (p.id === id ? { ...p, name } : p));

/** Each ticked calendar's name problem, by id: against the hub's feeds and the other ticked ones. */
export function pickProblems(picks: Picked[], taken: string[]): Record<string, string> {
  const out: Record<string, string> = {};
  const ticked = picks.filter((p) => p.ticked);
  for (const p of ticked) {
    const others = ticked.filter((o) => o.id !== p.id).map((o) => o.name.trim());
    const why = nameProblem(p.name, [...taken, ...others]);
    if (why) out[p.id] = why;
  }
  return out;
}

export function accountBody(f: SignInForm, picks: Picked[]): AddAccountBody {
  return {
    ...signInBody(f),
    calendars: picks
      .filter((p) => p.ticked)
      .map((p) => ({ id: p.id, name: p.name.trim(), ...(p.colour ? { colour: p.colour } : {}) })),
  };
}

/** What the toast says after a link is added. */
export function addedLinkWords(f: CalendarFeed): string {
  const t = f.test;
  return t ? `Added ${f.name}: ${plural(t.events, "event")}, ${t.upcoming} coming up` : `Added ${f.name}`;
}

/** What the toast says after an account's calendars are added. */
export function addedAccountWords(feeds: CalendarFeed[]): string {
  if (feeds.length === 1) return `Added ${feeds[0]!.name}`;
  return `Added ${plural(feeds.length, "calendar")}`;
}

/**
 * A hub refusal on a form, split: the field it names (when the form shows that field) and its
 * words, else a line for the top of the form.
 */
export function fieldError<K extends string>(
  e: unknown,
  fields: readonly K[],
): { field: K | null; text: string } {
  const text = errorWords(e);
  if (e instanceof HubError && e.key) {
    const k = e.key.replace(/\[\d+\].*$/, "") as K;
    if ((fields as readonly string[]).includes(e.key)) return { field: e.key as K, text };
    if ((fields as readonly string[]).includes(k)) return { field: k, text };
  }
  return { field: null, text };
}
