/**
 * Settings' Calendars (decisions D38, D48 to D50): every calendar feed the hub reads, the config
 * file's (read only, changed in the file) and the panel's, with its last read, its counts and
 * whether it is stale. "Add calendar" pastes a link or signs in to iCloud or another CalDAV
 * server; a panel feed is renamed, recoloured, given a new link or password, or removed here.
 * Links and passwords stay on the hub: a link shows as its host, an account as its username.
 */
import { useRef, useState } from "react";
import { api, keys, queryClient, useCalendars, useCatalog } from "../api";
import type { CalendarFeed, CalendarList, Catalog, FoundCalendar, MarkerColour } from "../api/types";
import { CALENDAR_NAME_MAX } from "../api/types";
import {
  accountBody,
  addedAccountWords,
  addedLinkWords,
  editable,
  errorWords,
  fieldError,
  linkBody,
  linkProblem,
  nameProblem,
  type Picked,
  pickProblems,
  picksFrom,
  readWords,
  renamePick,
  roomLeft,
  type SignInForm,
  signInBody,
  signInProblems,
  sourceWords,
  tick,
  troubleWords,
} from "../lib/calendars";
import { usePanelNight } from "../lib/poster-colour";
import { plural } from "../lib/utils";
import { Plus } from "./icons";
import { Button } from "./ui/button";
import { useConfirm } from "./ui/confirm";
import { TextField } from "./ui/field";
import { List, Row } from "./ui/list";
import { Menu } from "./ui/menu";
import { Segmented } from "./ui/segmented";
import { Sheet } from "./ui/sheet";
import { ListSkeleton } from "./ui/skeleton";
import { EmptyState, ErrorState } from "./ui/states";
import { MARKER_WORDS, MarkerSwatches } from "./ui/swatches";
import { useToast } from "./ui/toast";
import { Toggle } from "./ui/toggle";

export function markerHex(cat: Catalog | undefined, c: MarkerColour, night: boolean): string {
  const hit = cat?.markerColours?.find((x) => x.id === c);
  return hit ? (night ? hit.night : hit.day) : "transparent";
}

/** After a change: the list, and the widgets' data the panel shows elsewhere. */
function refresh() {
  void queryClient.invalidateQueries({ queryKey: keys.calendars });
  void queryClient.invalidateQueries({ queryKey: ["widgets"] });
}

function useMarkerHex() {
  const catalog = useCatalog();
  const night = usePanelNight();
  return (c: MarkerColour) => markerHex(catalog.data, c, night);
}

/** A marker on black, as the screen draws it. */
function Marker({ colour }: { colour: MarkerColour }) {
  const hex = useMarkerHex();
  return (
    <span aria-hidden className="flex h-8 w-8 shrink-0 items-center justify-center bg-black">
      <span className="h-4 w-4" style={{ background: hex(colour) }} />
    </span>
  );
}

export function CalendarFeeds() {
  const list = useCalendars();
  const confirm = useConfirm();
  const toast = useToast();
  const [adding, setAdding] = useState(false);
  const [editing, setEditing] = useState<number | null>(null);
  const [signing, setSigning] = useState<number | null>(null);
  if (list.isPending) return <ListSkeleton rows={2} />;
  if (list.isError) return <ErrorState error={list.error} onRetry={() => void list.refetch()} />;
  const l = list.data;
  const left = roomLeft(l);

  const remove = async (f: CalendarFeed & { id: number }) => {
    const last = !!f.account && l.feeds.filter((x) => x.account?.id === f.account!.id).length === 1;
    const ok = await confirm({
      title: `Remove ${f.name}?`,
      body: last
        ? "Its events leave the screens at their next update. It is the account's last calendar, so the saved password is deleted too."
        : "Its events leave the screens at their next update.",
      confirmLabel: "Remove",
      tone: "danger",
    });
    if (!ok) return;
    try {
      const r = await api.removeCalendar(f.id);
      toast.show(r.accountRemoved ? `Removed ${f.name} and the account's password` : `Removed ${f.name}`);
      refresh();
    } catch (e) {
      toast.show(errorWords(e), "error");
    }
  };

  return (
    <div className="grid gap-2.5">
      {l.feeds.length === 0 ? (
        <EmptyState>No calendars yet. Paste a calendar's link, or sign in to iCloud or another calendar server.</EmptyState>
      ) : (
        <List label="Calendars">
          {l.feeds.map((f) => {
            const trouble = troubleWords(f.status);
            return (
              <Row
                key={f.id ?? `config-${f.name}`}
                leading={<Marker colour={f.colour} />}
                title={f.name}
                subtitle={
                  <>
                    <span className="block">{sourceWords(f)}</span>
                    <span className="block">{readWords(f.status)}</span>
                    {trouble && <span className="block font-bold text-hot">{trouble}</span>}
                  </>
                }
                trailing={
                  editable(f) ? (
                    <Menu
                      label={`${f.name} actions`}
                      items={[
                        {
                          id: "edit",
                          label: f.kind === "link" ? "Name, colour or link" : "Name or colour",
                          onSelect: () => setEditing(f.id),
                        },
                        ...(f.account ? [{ id: "sign-in", label: "Sign in again", onSelect: () => setSigning(f.account!.id) }] : []),
                        { id: "remove", label: "Remove", danger: true, onSelect: () => void remove(f) },
                      ]}
                    />
                  ) : undefined
                }
              />
            );
          })}
        </List>
      )}
      <div className="flex flex-wrap items-center gap-3">
        <Button icon={<Plus />} disabled={left === 0} onClick={() => setAdding(true)}>
          Add calendar
        </Button>
        {left === 0 && <span className="text-small text-mute">{l.max} calendars, the most a hub reads. Remove one to add another.</span>}
      </div>
      <p className="text-small text-mute">
        Events show in AHEAD, the Countdown and the Agenda. Links and passwords stay on the hub. A calendar from the config file is
        changed in the file.
      </p>
      <AddCalendarSheet open={adding} list={l} onClose={() => setAdding(false)} />
      <EditCalendarSheet feed={l.feeds.find((f) => f.id !== null && f.id === editing) ?? null} list={l} onClose={() => setEditing(null)} />
      <SignInAgainSheet
        account={l.feeds.find((f) => f.account?.id === signing)?.account ?? null}
        help={l.icloudHelp}
        onClose={() => setSigning(null)}
      />
    </div>
  );
}

/**
 * Start a sheet's fields afresh when `key` changes: while rendering, so the sheet never draws
 * once with the last calendar's fields (an effect would).
 */
function useFresh(key: unknown, reset: () => void) {
  const [seen, setSeen] = useState(key);
  if (seen !== key) {
    setSeen(key);
    reset();
  }
}

/** `value`, or the last one there was: what a sheet shows while it closes. */
function useLast<T>(value: T | null): T | null {
  const last = useRef(value);
  if (value !== null) last.current = value;
  return value ?? last.current;
}

type Way = "link" | "signin";
const NO_SIGN_IN: SignInForm = { provider: "icloud", server: "", username: "", password: "" };

/** Paste a link, or sign in, find the account's calendars and tick the ones to add. */
function AddCalendarSheet({ open, list, onClose }: { open: boolean; list: CalendarList; onClose: () => void }) {
  const toast = useToast();
  const hex = useMarkerHex();
  const [way, setWay] = useState<Way>("link");
  const [busy, setBusy] = useState(false);
  const [top, setTop] = useState<string | null>(null);
  const [url, setUrl] = useState("");
  const [name, setName] = useState("");
  const [colour, setColour] = useState<MarkerColour | null>(null);
  const [linkErr, setLinkErr] = useState<{ url?: string; name?: string; colour?: string }>({});
  const [form, setForm] = useState<SignInForm>(NO_SIGN_IN);
  const [signErr, setSignErr] = useState<Partial<Record<"server" | "username" | "password", string>>>({});
  const [found, setFound] = useState<FoundCalendar[] | null>(null);
  const [picks, setPicks] = useState<Picked[]>([]);

  useFresh(open, () => {
    // Closed or saved: the link and the password go now, not at the next opening.
    setUrl("");
    setForm((f) => ({ ...f, password: "" }));
    if (!open) return;
    setWay("link");
    setBusy(false);
    setTop(null);
    setName("");
    setColour(null);
    setLinkErr({});
    setForm(NO_SIGN_IN);
    setSignErr({});
    setFound(null);
    setPicks([]);
  });

  const taken = list.feeds.map((f) => f.name);
  const left = roomLeft(list);
  const ticked = picks.filter((p) => p.ticked);
  const problems = pickProblems(picks, taken);

  /** A changed account is another sign-in: what was found is gone. */
  const change = (patch: Partial<SignInForm>) => {
    setForm((f) => ({ ...f, ...patch }));
    setFound(null);
    setPicks([]);
    setSignErr({});
    setTop(null);
  };

  const addLink = async () => {
    const bad = { url: linkProblem(url) ?? undefined, name: nameProblem(name, taken) ?? undefined };
    setLinkErr(bad);
    setTop(null);
    if (bad.url || bad.name) return;
    setBusy(true);
    try {
      const f = await api.addCalendarLink(linkBody(url, name, colour));
      toast.show(addedLinkWords(f));
      refresh();
      onClose();
    } catch (e) {
      const { field, text } = fieldError(e, ["url", "name", "colour"] as const);
      if (field) setLinkErr({ [field]: text });
      else setTop(text);
    } finally {
      setBusy(false);
    }
  };

  const discover = async () => {
    const bad = signInProblems(form);
    setSignErr(bad);
    setTop(null);
    if (Object.keys(bad).length) return;
    setBusy(true);
    try {
      const r = await api.discoverCalendars(signInBody(form));
      setFound(r.calendars);
      setPicks(picksFrom(r.calendars));
      if (!r.calendars.length) setTop("That account has no calendars with events.");
    } catch (e) {
      const { field, text } = fieldError(e, ["server", "username", "password"] as const);
      if (field) setSignErr({ [field]: text });
      else setTop(text);
    } finally {
      setBusy(false);
    }
  };

  const addAccount = async () => {
    setTop(null);
    if (!ticked.length || Object.keys(problems).length) return;
    if (ticked.length > left) {
      setTop(
        left === 0
          ? "The hub is full. Remove a calendar first."
          : `Only ${plural(left, "more calendar")} fit${left === 1 ? "s" : ""}. Untick ${plural(ticked.length - left, "calendar")}.`,
      );
      return;
    }
    setBusy(true);
    try {
      const r = await api.addCalendarAccount(accountBody(form, picks));
      toast.show(addedAccountWords(r.feeds));
      refresh();
      onClose();
    } catch (e) {
      const { field, text } = fieldError(e, ["server", "username", "password"] as const);
      if (field) {
        setSignErr({ [field]: text });
        setFound(null);
        setPicks([]);
      } else setTop(text);
    } finally {
      setBusy(false);
    }
  };

  const icloud = form.provider === "icloud";
  const listed = !!found && found.length > 0;
  const submit = way === "link" ? addLink : listed ? addAccount : discover;
  const footer =
    way === "link" ? (
      <Button type="submit" className="w-full" disabled={busy}>
        {busy ? "Reading the link" : "Add calendar"}
      </Button>
    ) : listed ? (
      <Button type="submit" className="w-full" disabled={busy || !ticked.length || Object.keys(problems).length > 0}>
        {busy ? "Adding" : ticked.length ? `Add ${plural(ticked.length, "calendar")}` : "Tick the calendars to add"}
      </Button>
    ) : (
      <Button type="submit" className="w-full" disabled={busy}>
        {busy ? "Signing in" : "Find calendars"}
      </Button>
    );

  return (
    <Sheet
      open={open}
      onClose={onClose}
      title="Add calendar"
      dirty={!!(url || name || form.username || form.password || form.server)}
      onSubmit={() => void submit()}
      footer={footer}
    >
      <div className="grid gap-4">
        <Segmented<Way>
          label="How to add it"
          stretch
          value={way}
          onChange={(w) => {
            setWay(w);
            setTop(null);
          }}
          options={[
            { value: "link", label: "Paste a link" },
            { value: "signin", label: "Sign in" },
          ]}
        />
        {top && <p className="text-small font-bold text-hot">{top}</p>}
        {way === "link" ? (
          <>
            <TextField
              label="Link"
              value={url}
              onChange={(e) => setUrl(e.target.value)}
              error={linkErr.url}
              hint="The calendar's ICS or webcal link, from its sharing settings. The hub reads it now to check it."
              inputMode="url"
              autoCapitalize="off"
              autoCorrect="off"
              spellCheck={false}
              placeholder="https://"
            />
            <TextField
              label="Name"
              value={name}
              onChange={(e) => setName(e.target.value)}
              error={linkErr.name}
              hint={`What the screens call it, up to ${CALENDAR_NAME_MAX} characters.`}
            />
            <div className="grid gap-1.5">
              <p className="text-small font-bold text-ink">Colour</p>
              <MarkerSwatches label="Colour" value={colour} onChange={setColour} colour={hex} auto="First free" />
              {linkErr.colour && <p className="text-small font-bold text-hot">{linkErr.colour}</p>}
            </div>
          </>
        ) : (
          <>
            <Segmented<SignInForm["provider"]>
              label="Server"
              stretch
              value={form.provider}
              onChange={(provider) => change({ provider })}
              options={[
                { value: "icloud", label: "iCloud" },
                { value: "caldav", label: "Other server" },
              ]}
            />
            {!icloud && (
              <TextField
                label="Server address"
                value={form.server}
                onChange={(e) => change({ server: e.target.value })}
                error={signErr.server}
                hint="Its CalDAV address, starting https://. Plain http:// only for a server at a private IP address."
                inputMode="url"
                autoCapitalize="off"
                autoCorrect="off"
                spellCheck={false}
                placeholder="https://caldav.example.com"
              />
            )}
            <TextField
              label={icloud ? "Apple ID" : "Username"}
              value={form.username}
              onChange={(e) => change({ username: e.target.value })}
              error={signErr.username}
              autoCapitalize="off"
              autoCorrect="off"
              spellCheck={false}
              autoComplete="off"
            />
            <TextField
              label={icloud ? "App-specific password" : "Password"}
              type="password"
              value={form.password}
              onChange={(e) => change({ password: e.target.value })}
              error={signErr.password}
              autoComplete="new-password"
              hint={
                icloud ? (
                  <>
                    Not your Apple Account password. Make an app-specific password for Vesper at account.apple.com, under Sign-In and
                    Security.{" "}
                    <a className="font-bold underline underline-offset-4" href={list.icloudHelp} target="_blank" rel="noreferrer">
                      Apple's help
                    </a>
                  </>
                ) : (
                  "Sent to that server only. Kept on the hub, encrypted."
                )
              }
            />
            {found && found.length > 0 && (
              <div className="grid gap-2" role="group" aria-label="Calendars on this account">
                <p className="text-small font-bold text-ink">Calendars on this account</p>
                {found.map((c) => {
                  const p = picks.find((x) => x.id === c.id);
                  if (!p) return null;
                  return (
                    <div key={c.id} className="grid gap-2 border-2 border-ink p-3">
                      <div className="flex items-center gap-3">
                        <Marker colour={c.colour ?? "blue"} />
                        <Toggle
                          className="flex-1"
                          label={c.name}
                          hint={c.added ? "Already on the hub" : c.colour ? MARKER_WORDS[c.colour] : "First free colour"}
                          on={p.ticked}
                          disabled={c.added}
                          onChange={(on) => setPicks((ps) => tick(ps, c.id, on))}
                        />
                      </div>
                      {p.ticked && (
                        <TextField
                          label="Name on the screens"
                          value={p.name}
                          onChange={(e) => setPicks((ps) => renamePick(ps, c.id, e.target.value))}
                          error={problems[c.id]}
                        />
                      )}
                    </div>
                  );
                })}
              </div>
            )}
          </>
        )}
      </div>
    </Sheet>
  );
}

/** Rename, recolour, or (a link) paste a new link, read before it is saved. */
function EditCalendarSheet({ feed, list, onClose }: { feed: CalendarFeed | null; list: CalendarList; onClose: () => void }) {
  const toast = useToast();
  const hex = useMarkerHex();
  const [name, setName] = useState("");
  const [colour, setColour] = useState<MarkerColour | null>(null);
  const [url, setUrl] = useState("");
  const [err, setErr] = useState<{ name?: string; url?: string; colour?: string; top?: string }>({});
  const [busy, setBusy] = useState(false);
  const id = feed?.id ?? null;
  const shown = useLast(feed);
  // Only when another calendar is opened: the list refreshing does not undo typing.
  useFresh(id, () => {
    setUrl("");
    if (id === null) return;
    setName(feed?.name ?? "");
    setColour(feed?.colour ?? null);
    setErr({});
    setBusy(false);
  });
  const taken = list.feeds.filter((f) => f.id !== id).map((f) => f.name);
  const changed = !!feed && (name.trim() !== feed.name || colour !== feed.colour || !!url.trim());
  const save = async () => {
    if (!feed || id === null) return;
    const bad = { name: nameProblem(name, taken) ?? undefined, url: url.trim() ? (linkProblem(url) ?? undefined) : undefined };
    setErr(bad);
    if (bad.name || bad.url) return;
    setBusy(true);
    try {
      await api.editCalendar(id, {
        ...(name.trim() !== feed.name ? { name: name.trim() } : {}),
        ...(colour && colour !== feed.colour ? { colour } : {}),
        ...(url.trim() ? { url: url.trim() } : {}),
      });
      toast.show(`Saved ${name.trim()}`);
      refresh();
      onClose();
    } catch (e) {
      const { field, text } = fieldError(e, ["name", "url", "colour"] as const);
      setErr(field ? { [field]: text } : { top: text });
    } finally {
      setBusy(false);
    }
  };
  return (
    <Sheet
      open={!!feed}
      onClose={onClose}
      title={`Change ${shown?.name ?? "calendar"}`}
      dirty={changed}
      onSubmit={() => void save()}
      footer={
        <Button type="submit" className="w-full" disabled={busy || !changed}>
          {busy && url.trim() ? "Reading the link" : "Save"}
        </Button>
      }
    >
      <div className="grid gap-4">
        {err.top && <p className="text-small font-bold text-hot">{err.top}</p>}
        <TextField
          label="Name"
          value={name}
          onChange={(e) => setName(e.target.value)}
          error={err.name}
          hint="An Agenda that shows only some calendars picks them by name: pick this one again there after a rename."
        />
        <div className="grid gap-1.5">
          <p className="text-small font-bold text-ink">Colour</p>
          <MarkerSwatches label="Colour" value={colour} onChange={(c) => c && setColour(c)} colour={hex} />
          {err.colour && <p className="text-small font-bold text-hot">{err.colour}</p>}
        </div>
        {shown?.kind === "link" && (
          <TextField
            label="New link"
            value={url}
            onChange={(e) => setUrl(e.target.value)}
            error={err.url}
            hint={`Now a link to ${shown.host}. Paste another to replace it: the hub reads it first.`}
            inputMode="url"
            autoCapitalize="off"
            autoCorrect="off"
            spellCheck={false}
            placeholder="https://"
          />
        )}
      </div>
    </Sheet>
  );
}

/** A new password for an account, checked with the server before it is saved. */
function SignInAgainSheet({ account, help, onClose }: { account: CalendarFeed["account"]; help: string; onClose: () => void }) {
  const toast = useToast();
  const [password, setPassword] = useState("");
  const [err, setErr] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const id = account?.id ?? null;
  const shown = useLast(account);
  useFresh(id, () => {
    setPassword("");
    if (id === null) return;
    setErr(null);
    setBusy(false);
  });
  const icloud = shown?.provider === "icloud";
  const save = async () => {
    if (id === null) return;
    if (!password.trim()) {
      setErr(icloud ? "Enter an app-specific password" : "Enter your password");
      return;
    }
    setBusy(true);
    setErr(null);
    try {
      await api.signInAgain(id, password.trim());
      toast.show("Signed in again");
      refresh();
      onClose();
    } catch (e) {
      setErr(errorWords(e));
    } finally {
      setBusy(false);
    }
  };
  return (
    <Sheet
      open={!!account}
      onClose={onClose}
      title="Sign in again"
      dirty={!!password}
      onSubmit={() => void save()}
      footer={
        <Button type="submit" className="w-full" disabled={busy}>
          {busy ? "Signing in" : "Save password"}
        </Button>
      }
    >
      <div className="grid gap-4">
        {shown && (
          <p className="text-body text-ink">
            {icloud ? "iCloud" : shown.server}, {shown.username}
          </p>
        )}
        <TextField
          label={icloud ? "App-specific password" : "Password"}
          type="password"
          value={password}
          onChange={(e) => setPassword(e.target.value)}
          error={err}
          autoComplete="new-password"
          hint={
            icloud ? (
              <>
                A new app-specific password from account.apple.com.{" "}
                <a className="font-bold underline underline-offset-4" href={help} target="_blank" rel="noreferrer">
                  Apple's help
                </a>
              </>
            ) : (
              "Checked with the server before it is saved."
            )
          }
        />
      </div>
    </Sheet>
  );
}
