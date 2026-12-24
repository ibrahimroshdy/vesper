/**
 * Every call the panel makes to the hub, in one place. Paths, bodies and status codes are
 * the plan's contract (api/types.ts). A failure is a `HubError` with the hub's own words and,
 * for an invalid layout, the dotted key of the field it is about.
 */
import { CHANGED_HEADER, parseChanged } from "../lib/changed";
import { exportFileName } from "../lib/export-name";
import type {
  AgentKey,
  NewAgentKey,
  AddAccountBody,
  AddLinkBody,
  CalendarFeed,
  CalendarList,
  CalendarSignIn,
  Catalog,
  DiscoverAnswer,
  EditCalendarBody,
  ChangedAnswer,
  CountryHit,
  Place,
  Rect,
  SymbolGroup,
  SymbolHit,
  ClaimBody,
  EnrolAnswer,
  EnrolBody,
  Heartbeat,
  Layout,
  LayoutDetail,
  LayoutListItem,
  MessageInfo,
  NewLayoutBody,
  NewTemplateBody,
  PatchScreenBody,
  Page,
  RestoreAnswer,
  SaveAnswer,
  SaveLayoutBody,
  SendMessageBody,
  SessionInfo,
  SnapshotItem,
  TemplateItem,
  VersionDetail,
  VersionItem,
  VersionKind,
  WidgetData,
  ScreensPage,
  ScreenState,
  ScreenStatus,
  ScreenSummary,
} from "./types";

/** The hub's words as a sentence on the page: its API writes them without the capital. */
const sentence = (s: string) => (/^[a-z]+('[a-z]+)?[ ,:]/.test(s) ? s[0]!.toUpperCase() + s.slice(1) : s);

export class HubError extends Error {
  constructor(
    readonly status: number,
    message: string,
    readonly key?: string,
  ) {
    super(message);
    this.name = "HubError";
  }
}

export type ScreenStateAnswer =
  | { kind: "pending"; code: string }
  | { kind: "claimed"; state: ScreenState }
  | { kind: "forgotten" };

export type FrameAnswer = { changed: true; blob: Blob; etag: string | null } | { changed: false };

/**
 * What `POST /api/v1/import` answers (vesper-server `ImportReport`): the totals, and the same
 * split into created and updated. One whose content was already the same is not counted.
 */
export interface ImportAnswer {
  layouts: number;
  snapshots: number;
  templates: number;
  layoutsCreated: number;
  layoutsUpdated: number;
  snapshotsAdded: number;
  templatesCreated: number;
  templatesUpdated: number;
}

type Query = Record<string, string | number | undefined | null>;

function qs(q: Query = {}): string {
  const p = new URLSearchParams();
  for (const [k, v] of Object.entries(q))
    if (v !== undefined && v !== null && v !== "") p.set(k, String(v));
  const s = p.toString();
  return s ? `?${s}` : "";
}

const seg = (s: string | number) => encodeURIComponent(String(s));

export interface ClientOptions {
  /** A 401 on an owner route: the session is gone. */
  onSignedOut?: () => void;
}

export function createClient(fetchImpl: typeof fetch = fetch, opts: ClientOptions = {}) {
  async function send(
    method: string,
    path: string,
    init: { body?: unknown; raw?: string; type?: string; bearer?: string; quiet401?: boolean } = {},
  ): Promise<Response> {
    const headers: Record<string, string> = {};
    let body: string | undefined;
    if (init.raw !== undefined) {
      body = init.raw;
      headers["content-type"] = init.type ?? "text/plain";
    } else if (init.body !== undefined) {
      body = JSON.stringify(init.body);
      headers["content-type"] = "application/json";
    }
    if (init.bearer) headers.authorization = `Bearer ${init.bearer}`;
    const res = await fetchImpl(path, {
      method,
      headers,
      body,
      credentials: "same-origin",
      cache: "no-store",
    });
    if (res.status === 401 && !init.quiet401 && !init.bearer) opts.onSignedOut?.();
    return res;
  }

  async function fail(res: Response): Promise<never> {
    let message = `The hub answered ${res.status}`;
    let key: string | undefined;
    try {
      const j = (await res.json()) as { error?: string; key?: string };
      if (j.error) message = sentence(j.error);
      key = j.key;
    } catch {
      /* not JSON: keep the plain sentence */
    }
    throw new HubError(res.status, message, key);
  }

  async function json<T>(method: string, path: string, body?: unknown, quiet401 = false): Promise<T> {
    const res = await send(method, path, { body, quiet401 });
    if (!res.ok) return fail(res);
    return (await res.json()) as T;
  }

  async function none(method: string, path: string, body?: unknown, quiet401 = false) {
    const res = await send(method, path, { body, quiet401 });
    if (!res.ok) return fail(res);
  }

  async function image(method: string, path: string, body?: unknown): Promise<Blob> {
    const res = await send(method, path, { body });
    if (!res.ok) return fail(res);
    return res.blob();
  }

  return {
    /* ---------- sign-in ---------- */
    login: (password: string) => none("POST", "/api/v1/auth/login", { password }, true),
    logout: () => none("POST", "/api/v1/auth/logout", undefined, true),
    /** Whether the hub has a password yet; a hub before 0.7 does not say, and has one. */
    async hasPassword(): Promise<boolean> {
      const res = await send("GET", "/api/v1/auth/password", { quiet401: true });
      return !res.ok || ((await res.json()) as { set: boolean }).set;
    },
    /** The first password of a new hub; it signs this browser in. */
    firstPassword: (password: string) => none("POST", "/api/v1/auth/password", { password }, true),
    /** True when signed in; false on 401. */
    async me(): Promise<boolean> {
      const res = await send("GET", "/api/v1/auth/me", { quiet401: true });
      if (res.status === 401) return false;
      if (!res.ok) return fail(res);
      return true;
    },
    sessions: () => json<SessionInfo[]>("GET", "/api/v1/auth/sessions"),
    revokeSession: (id: number) => none("DELETE", `/api/v1/auth/sessions/${seg(id)}`),

    /* ---------- the keys agents sign in with ---------- */
    agentKeys: () => json<AgentKey[]>("GET", "/api/v1/keys"),
    addAgentKey: (body: { name: string; canChange: boolean }) => json<NewAgentKey>("POST", "/api/v1/keys", body),
    removeAgentKey: (id: number) => none("DELETE", `/api/v1/keys/${seg(id)}`),

    /** The hub's version and commit (`GET /api/v1/health`, no session needed). */
    health: () => json<{ ok: boolean; version: string; sha: string }>("GET", "/api/v1/health", undefined, true),

    /* ---------- screens ---------- */
    screens: (q: { q?: string; status?: ScreenStatus | ""; page?: number }) =>
      json<ScreensPage>("GET", `/api/v1/screens${qs(q)}`),
    claim: (body: ClaimBody) => json<ScreenSummary>("POST", "/api/v1/screens/claim", body),
    screen: (slug: string) => json<ScreenSummary>("GET", `/api/v1/screens/${seg(slug)}`),
    patchScreen: (slug: string, body: PatchScreenBody) => json<ScreenSummary>("PATCH", `/api/v1/screens/${seg(slug)}`, body),
    /** Show the calibration card on the screen for five minutes (again: five more). */
    calibrate: (slug: string) => json<ScreenSummary>("POST", `/api/v1/screens/${seg(slug)}/calibrate`),
    /** Back to the rotation. */
    stopCalibrate: (slug: string) => json<ScreenSummary>("DELETE", `/api/v1/screens/${seg(slug)}/calibrate`),
    forgetScreen: (slug: string) => none("DELETE", `/api/v1/screens/${seg(slug)}`),
    identify: (slug: string) => none("POST", `/api/v1/screens/${seg(slug)}/identify`),
    mirror: (slug: string, page?: string) =>
      image("GET", `/api/v1/screens/${seg(slug)}/mirror.png${qs({ page })}`),

    /* ---------- calendars (D48 to D50) ---------- */
    /** Every feed: the config's (read only) and the panel's. */
    calendars: () => json<CalendarList>("GET", "/api/v1/calendars"),
    /** Paste a link: the hub reads it once and saves it only if it is a calendar. */
    addCalendarLink: (body: AddLinkBody) => json<CalendarFeed>("POST", "/api/v1/calendars/link", body),
    /** Sign in and list the account's calendars; nothing is saved. */
    discoverCalendars: (body: CalendarSignIn) => json<DiscoverAnswer>("POST", "/api/v1/calendars/discover", body),
    /** Add the ticked calendars of an account, each a feed. */
    addCalendarAccount: (body: AddAccountBody) =>
      json<{ feeds: CalendarFeed[] }>("POST", "/api/v1/calendars/accounts", body),
    /** Rename, recolour or (a link feed) replace the link. */
    editCalendar: (id: number, body: EditCalendarBody) =>
      json<CalendarFeed>("PATCH", `/api/v1/calendars/${seg(id)}`, body),
    /** A new password for an account, checked before it is saved. */
    signInAgain: (account: number, password: string) =>
      none("POST", `/api/v1/calendars/accounts/${seg(account)}/sign-in`, { password }),
    /** Remove a panel feed; an account goes with its last calendar. */
    removeCalendar: (id: number) => json<{ accountRemoved: boolean }>("DELETE", `/api/v1/calendars/${seg(id)}`),

    /* ---------- messages ---------- */
    /** The messages up now, newest first. */
    messages: () => json<MessageInfo[]>("GET", "/api/v1/messages"),
    sendMessage: (body: SendMessageBody) => json<MessageInfo>("POST", "/api/v1/messages", body),
    /** End one message now. */
    endMessage: (id: number) => none("DELETE", `/api/v1/messages/${seg(id)}`),
    /** End every message now; how many there were. */
    endMessages: () => json<{ ended: number }>("DELETE", "/api/v1/messages"),

    /* ---------- layouts ---------- */
    layouts: (q: { q?: string; page?: number }) =>
      json<Page<LayoutListItem>>("GET", `/api/v1/layouts${qs(q)}`),
    createLayout: (body: NewLayoutBody) => json<LayoutDetail>("POST", "/api/v1/layouts", body),
    layout: (slug: string) => json<LayoutDetail>("GET", `/api/v1/layouts/${seg(slug)}`),
    /** The pages that come round on a screen with this layout now, in order. */
    turns: (slug: string) => json<{ turns: string[] }>("GET", `/api/v1/layouts/${seg(slug)}/turns`),
    saveLayout: (slug: string, body: SaveLayoutBody) =>
      json<SaveAnswer>("PUT", `/api/v1/layouts/${seg(slug)}`, body),
    renameLayout: (slug: string, name: string) =>
      json<LayoutDetail>("PATCH", `/api/v1/layouts/${seg(slug)}`, { name }),
    deleteLayout: (slug: string) => none("DELETE", `/api/v1/layouts/${seg(slug)}`),
    preview: (slug: string, layout: Layout, q: { page?: string; at?: string; screen?: string } = {}) =>
      image("POST", `/api/v1/layouts/${seg(slug)}/preview.png${qs(q)}`, layout),
    /**
     * C6: the draft's picture and the areas that differ from the layout's version `before`
     * (`X-Vesper-Changed`, design units). No header reads as nothing changed.
     */
    async previewChanged(
      slug: string,
      layout: Layout,
      q: { page?: string; before: number; at?: string },
    ): Promise<{ blob: Blob; changed: Rect[] }> {
      const res = await send("POST", `/api/v1/layouts/${seg(slug)}/preview.png${qs(q)}`, { body: layout });
      if (!res.ok) return fail(res);
      return { blob: await res.blob(), changed: parseChanged(res.headers.get(CHANGED_HEADER)) };
    },

    /* ---------- versions, snapshots, templates ---------- */
    versions: (q: { layout?: string; q?: string; kind?: VersionKind | ""; page?: number }) =>
      json<Page<VersionItem>>("GET", `/api/v1/versions${qs(q)}`),
    version: (id: number) => json<VersionDetail>("GET", `/api/v1/versions/${seg(id)}`),
    versionPreview: (id: number, q: { page?: string } = {}) =>
      image("GET", `/api/v1/versions/${seg(id)}/preview.png${qs(q)}`),
    /** C6: what changed against the version before it (see ChangedAnswer for the open parts). */
    versionChanged: (id: number, page?: string) =>
      json<ChangedAnswer>("GET", `/api/v1/versions/${seg(id)}/changed${qs({ page })}`),
    restore: (id: number) => json<RestoreAnswer>("POST", `/api/v1/versions/${seg(id)}/restore`),
    snapshot: (id: number, name: string) =>
      json<SnapshotItem>("POST", `/api/v1/versions/${seg(id)}/snapshot`, { name }),
    snapshots: () => json<SnapshotItem[]>("GET", "/api/v1/snapshots"),
    renameSnapshot: (id: number, name: string) =>
      json<SnapshotItem>("PATCH", `/api/v1/snapshots/${seg(id)}`, { name }),
    deleteSnapshot: (id: number) => none("DELETE", `/api/v1/snapshots/${seg(id)}`),
    templates: () => json<TemplateItem[]>("GET", "/api/v1/templates"),
    createTemplate: (body: NewTemplateBody) =>
      json<TemplateItem>("POST", "/api/v1/templates", body),
    applyTemplate: (id: number, layout: string) =>
      json<SaveAnswer>("POST", `/api/v1/templates/${seg(id)}/apply`, { layout }),
    renameTemplate: (id: number, name: string) =>
      json<TemplateItem>("PATCH", `/api/v1/templates/${seg(id)}`, { name }),
    deleteTemplate: (id: number) => none("DELETE", `/api/v1/templates/${seg(id)}`),
    templatePreview: (id: number, q: { page?: string } = {}) =>
      image("GET", `/api/v1/templates/${seg(id)}/preview.png${qs(q)}`),

    /* ---------- search (C6) ---------- */
    /** From two letters, at most 10; shorter answers `[]` (Not fixed by the plan: an empty list, not an error). */
    searchPlace: (q: string) => json<Place[]>("GET", `/api/v1/search/place${qs({ q })}`),
    /** Countries by name or code, with whether the hub has their public holidays. */
    searchCountry: (q: string) => json<CountryHit[]>("GET", `/api/v1/search/country${qs({ q })}`),
    /** Empty words: the whole curated catalogue, or the group's (Not fixed by the plan). */
    searchSymbol: (q: string, group?: SymbolGroup) =>
      json<SymbolHit[]>("GET", `/api/v1/search/symbol${qs({ q, group })}`),
    /**
     * The screen's data route, which the hub keeps serving (the legacy Pi path, C5): the checks
     * and machines pickers list from it while the hub has no search for them.
     */
    widgets: () => json<WidgetData[]>("GET", "/api/v1/widgets", undefined, true),

    /* ---------- the rest ---------- */
    catalog: () => json<Catalog>("GET", "/api/v1/catalog"),
    async exportYaml(): Promise<string> {
      const res = await send("GET", "/api/v1/export");
      if (!res.ok) return fail(res);
      return res.text();
    },
    /** The export with the file name the hub gives it (`vesper-export-DATE.yaml`). */
    async exportFile(): Promise<{ text: string; name: string }> {
      const res = await send("GET", "/api/v1/export");
      if (!res.ok) return fail(res);
      return { text: await res.text(), name: exportFileName(res.headers.get("content-disposition"), new Date()) };
    },
    async importYaml(text: string): Promise<ImportAnswer> {
      const res = await send("POST", "/api/v1/import", { raw: text, type: "application/yaml" });
      if (!res.ok) return fail(res);
      return (await res.json()) as ImportAnswer;
    },

    /* ---------- screen side: the contract the hub's /display page and the kiosk speak ---------- */
    async enrol(key: string, body: EnrolBody): Promise<EnrolAnswer> {
      const res = await send("POST", "/api/v1/enrol", { body, bearer: key });
      if (!res.ok) return fail(res);
      return (await res.json()) as EnrolAnswer;
    },
    async screenState(key: string): Promise<ScreenStateAnswer> {
      const res = await send("GET", "/api/v1/screen", { bearer: key });
      if (res.status === 401) return { kind: "forgotten" };
      if (res.status === 403) {
        const j = (await res.json()) as { code: string };
        return { kind: "pending", code: j.code };
      }
      if (!res.ok) return fail(res);
      return { kind: "claimed", state: (await res.json()) as ScreenState };
    },
    async heartbeat(key: string, body: Heartbeat): Promise<void> {
      const res = await send("POST", "/api/v1/screen/heartbeat", { body, bearer: key });
      if (!res.ok) return fail(res);
    },
    async frame(key: string, etag: string | null): Promise<FrameAnswer> {
      const headers: Record<string, string> = { authorization: `Bearer ${key}` };
      if (etag) headers["if-none-match"] = etag;
      const res = await fetchImpl("/api/v1/screen/frame", { headers, cache: "no-store" });
      if (res.status === 304) return { changed: false };
      if (!res.ok) return fail(res);
      return { changed: true, blob: await res.blob(), etag: res.headers.get("etag") };
    },
  };
}
