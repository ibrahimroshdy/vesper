import { describe, expect, it } from "vitest";
import { createClient, HubError } from "../api/client";
import type { CalendarFeed, CalendarReadStatus } from "../api/types";
import { createHub, mockFetch } from "../mock/hub";
import { MOCK_CALDAV_PASSWORD, MOCK_PASSWORD } from "../mock/seed";
import {
  accountBody,
  addedAccountWords,
  addedLinkWords,
  editable,
  errorWords,
  fieldError,
  freeColour,
  linkBody,
  linkProblem,
  nameProblem,
  pickProblems,
  picksFrom,
  readWords,
  renamePick,
  roomLeft,
  say,
  signInBody,
  type SignInForm,
  signInProblems,
  sourceWords,
  tick,
  troubleWords,
} from "./calendars";
import { when } from "./format";

const now = Date.parse("2026-10-22T08:00:00Z");

async function signedIn() {
  const api = createClient(mockFetch(createHub({ clock: () => now })));
  await api.login(MOCK_PASSWORD);
  return api;
}

const status = (over: Partial<CalendarReadStatus> = {}): CalendarReadStatus => ({
  updatedAt: new Date(now - 120_000).toISOString(),
  events: 12,
  upcoming: 3,
  skipped: 0,
  firstOnly: 0,
  stale: false,
  error: null,
  ...over,
});

const feed = (over: Partial<CalendarFeed> = {}): CalendarFeed => ({
  id: 4,
  source: "panel",
  kind: "link",
  name: "School",
  colour: "green",
  host: "calendar.example.com",
  account: null,
  status: status(),
  ...over,
});

const ICLOUD: SignInForm = { provider: "icloud", server: "", username: "someone@example.com", password: MOCK_CALDAV_PASSWORD };

describe("a calendar's row in words", () => {
  it("says where it comes from: the config file, a link's host, an account", () => {
    expect(sourceWords(feed({ id: null, source: "config" }))).toBe("From the config file, calendar.example.com");
    expect(sourceWords(feed())).toBe("Link, calendar.example.com");
    const account = { id: 1, provider: "icloud" as const, username: "someone@example.com", server: "caldav.icloud.com" };
    expect(sourceWords(feed({ kind: "caldav", account }))).toBe("iCloud, someone@example.com");
    expect(sourceWords(feed({ kind: "caldav", account: { ...account, provider: "caldav", server: "caldav.example.com" } }))).toBe(
      "caldav.example.com, someone@example.com",
    );
  });
  it("says what its last read found and left out, and its trouble in the hub's words", () => {
    const at = when(status().updatedAt!, now);
    expect(readWords(status(), now)).toBe(`Read ${at}. 12 events, 3 coming up`);
    expect(readWords(status({ skipped: 2, firstOnly: 1 }), now)).toBe(
      `Read ${at}. 12 events, 3 coming up. 2 left out, not readable. 1 repeating, first date only`,
    );
    expect(readWords(null, now)).toBe("Not read yet");
    expect(troubleWords(null)).toBeNull();
    expect(troubleWords(status())).toBeNull();
    expect(troubleWords(status({ stale: true, error: "calendar feed responded 503" }))).toBe("Stale: Calendar feed responded 503");
    expect(troubleWords(status({ updatedAt: null, stale: true, error: "Can't read the saved link: add it again" }))).toBe(
      "Can't read the saved link: add it again",
    );
  });
  it("the hub's sentences start with a capital, a host does not", () => {
    expect(say("the server did not accept the username or password")).toBe("The server did not accept the username or password");
    expect(say("caldav.example.com answered 500")).toBe("caldav.example.com answered 500");
    expect(say("Apple did not accept the Apple ID or app-specific password")).toBe(
      "Apple did not accept the Apple ID or app-specific password",
    );
  });
});

describe("what the add sheet checks before it asks the hub", () => {
  it("a link starts with https or webcal", () => {
    expect(linkProblem("")).toBe("Paste the calendar's link");
    expect(linkProblem("calendar.example.com/a.ics")).toMatch(/starts with https/);
    expect(linkProblem("webcal://calendar.example.com/a.ics")).toBeNull();
    expect(linkProblem(" https://calendar.example.com/a.ics ")).toBeNull();
    expect(linkProblem(`https://calendar.example.com/${"a".repeat(2048)}`)).toBe("That link is too long");
  });
  it("a name is 1 to 16 characters, unlike any other calendar's, capitals A to Z aside, as the hub has it", () => {
    expect(nameProblem("  ", [])).toBe("Give it a name");
    expect(nameProblem("Seventeen letters", [])).toBe("At most 16 characters; this is 17");
    expect(nameProblem("family", ["Family"])).toBe("Another calendar is called family");
    expect(nameProblem("Family", ["School"])).toBeNull();
    expect(nameProblem("\u00c9cole", ["\u00e9cole"])).toBeNull();
  });
  it("sign-in fields, in words that fit the provider", () => {
    expect(signInProblems({ provider: "icloud", server: "", username: "", password: "" })).toEqual({
      username: "Enter your Apple ID",
      password: "Enter an app-specific password",
    });
    expect(signInProblems({ provider: "caldav", server: "caldav.example.com", username: "u", password: "p" })).toEqual({
      server: "The address starts with https://",
    });
    expect(signInProblems({ provider: "caldav", server: "https://caldav.example.com", username: "u", password: "p" })).toEqual({});
    // iCloud's server is the hub's own: never sent.
    expect(signInBody(ICLOUD)).toEqual({ provider: "icloud", username: "someone@example.com", password: MOCK_CALDAV_PASSWORD });
  });
  it("the first colour no calendar has", () => {
    expect(freeColour(["blue", "orange"])).toBe("green");
    expect(roomLeft({ feeds: Array.from({ length: 6 }, () => feed()), max: 8 })).toBe(2);
  });
});

describe("pasting a link", () => {
  it("the hub reads it, saves it, and the list shows its host only", async () => {
    const api = await signedIn();
    const before = await api.calendars();
    expect(before.feeds.map((f) => [f.name, f.source])).toEqual([
      ["Family", "config"],
      ["School", "config"],
      ["Work", "config"],
    ]);
    const f = await api.addCalendarLink(linkBody(" webcal://calendar.example.com/club.ics?token=sekrit ", "Club", null));
    expect(addedLinkWords(f)).toBe("Added Club: 12 events, 3 coming up");
    const after = await api.calendars();
    const club = after.feeds.find((x) => x.name === "Club")!;
    expect(editable(club)).toBe(true);
    expect(club.host).toBe("calendar.example.com");
    // The config's three have blue, green and orange: pink is the first free.
    expect(club.colour).toBe("pink");
    expect(JSON.stringify(after)).not.toContain("sekrit");
  });
  it("a link that is not a calendar, or a taken name, says so at its field", async () => {
    const api = await signedIn();
    const e = await api.addCalendarLink(linkBody("https://calendar.example.com/page", "Club", null)).catch((x: unknown) => x);
    expect(fieldError(e, ["url", "name", "colour"] as const)).toEqual({
      field: "url",
      text: "That link does not give a calendar. Copy the calendar's ICS or webcal link",
    });
    const taken = await api.addCalendarLink(linkBody("https://calendar.example.com/a.ics", "school", null)).catch((x: unknown) => x);
    expect(fieldError(taken, ["url", "name", "colour"] as const)).toEqual({ field: "name", text: "Another calendar is called school" });
  });
  it("a new link replaces the old one; a rename keeps it", async () => {
    const api = await signedIn();
    const f = await api.addCalendarLink(linkBody("https://calendar.example.com/a.ics", "Club", "teal"));
    const moved = await api.editCalendar(f.id!, { name: "Choir", url: "https://music.example.org/b.ics" });
    expect([moved.name, moved.host, moved.colour]).toEqual(["Choir", "music.example.org", "teal"]);
    const e = await api.editCalendar(f.id!, { url: "https://calendar.example.com/missing.ics" }).catch((x: unknown) => x);
    expect(errorWords(e)).toBe("Can't read that link: calendar feed responded 404");
  });
});

describe("signing in to an account", () => {
  it("find, tick, add: each ticked calendar a feed, the account kept once", async () => {
    const api = await signedIn();
    const found = await api.discoverCalendars(signInBody(ICLOUD));
    expect(found.account).toEqual({ provider: "icloud", username: "someone@example.com", server: "caldav.icloud.com" });
    let picks = picksFrom(found.calendars);
    expect(picks.every((p) => !p.ticked)).toBe(true);
    picks = tick(tick(picks, picks[0]!.id, true), picks[1]!.id, true);
    // The server's second name is too long for a wall: the sheet asks for a shorter one.
    const taken = (await api.calendars()).feeds.map((f) => f.name);
    expect(pickProblems(picks, taken)).toEqual({ [picks[1]!.id]: "At most 16 characters; this is 18" });
    picks = renamePick(picks, picks[1]!.id, "Shared");
    expect(pickProblems(picks, taken)).toEqual({});
    const r = await api.addCalendarAccount(accountBody(ICLOUD, picks));
    expect(addedAccountWords(r.feeds)).toBe("Added 2 calendars");
    expect(r.feeds.map((f) => [f.name, f.kind, f.account?.provider])).toEqual([
      ["Home", "caldav", "icloud"],
      ["Shared", "caldav", "icloud"],
    ]);
    const again = await api.discoverCalendars(signInBody(ICLOUD));
    expect(again.calendars.map((c) => c.added)).toEqual([true, true, false]);
    // The last one takes the account.
    expect(await api.removeCalendar(r.feeds[0]!.id!)).toEqual({ accountRemoved: false });
    expect(await api.removeCalendar(r.feeds[1]!.id!)).toEqual({ accountRemoved: true });
  });
  it("a wrong password is said at the password, in the provider's words", async () => {
    const api = await signedIn();
    const e = await api.discoverCalendars({ ...signInBody(ICLOUD), password: "nope" }).catch((x: unknown) => x);
    expect(fieldError(e, ["server", "username", "password"] as const)).toEqual({
      field: "password",
      text: "Apple did not accept the Apple ID or app-specific password",
    });
    const other = await api
      .discoverCalendars({ provider: "caldav", server: "https://caldav.example.com", username: "u", password: "nope" })
      .catch((x: unknown) => x);
    expect(fieldError(other, ["server", "username", "password"] as const).text).toBe(
      "The server did not accept the username or password",
    );
    const r = await api.addCalendarAccount(
      accountBody({ ...ICLOUD, provider: "caldav", server: "https://caldav.example.com" }, tick(picksFrom([{ id: "a1b2c3d4e5f6a7b8c9d0e1f2", name: "Home", colour: "blue", host: "", added: false }]), "a1b2c3d4e5f6a7b8c9d0e1f2", true)),
    );
    const id = r.feeds[0]!.account!.id;
    const bad = await api.signInAgain(id, "nope").catch((x: unknown) => x);
    expect(bad).toBeInstanceOf(HubError);
    await expect(api.signInAgain(id, MOCK_CALDAV_PASSWORD)).resolves.toBeUndefined();
  });
});

describe("the config file's calendars", () => {
  it("are read only: no id to change, and the hub refuses one", async () => {
    const api = await signedIn();
    const { feeds } = await api.calendars();
    expect(feeds.filter(editable)).toEqual([]);
    const e = await api.removeCalendar(0).catch((x: unknown) => x);
    expect(errorWords(e)).toBe("No such calendar. A calendar from the config file is changed in the file");
  });
  it("count toward the eight", async () => {
    const api = await signedIn();
    for (let i = 0; i < 5; i++) await api.addCalendarLink(linkBody(`https://calendar.example.com/${i}.ics`, `Club ${i}`, null));
    expect(roomLeft(await api.calendars())).toBe(0);
    const e = await api.addCalendarLink(linkBody("https://calendar.example.com/9.ics", "Ninth", null)).catch((x: unknown) => x);
    expect(fieldError(e, ["url", "name", "colour"] as const)).toEqual({
      field: null,
      text: "The hub reads 8 calendars at most. Remove one first.",
    });
  });
});
