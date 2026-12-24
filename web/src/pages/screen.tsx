/**
 * One screen (spec B2 "Screen"; the Screen and DeskScreens mockups). Its live mirror (tap for full
 * page) with the seconds left on the page it shows; under it the rotation as a filmstrip of
 * real thumbnails, the one on now lit; three big buttons: Identify, Sun (the theme) and its
 * layout. On a desktop the mirror takes two thirds and what comes next sits beside it as a grid,
 * with how to add another screen. Rename, change layout, duplicate and forget sit in the bar's menu.
 * Under them, the screen's display: what it read about it, its mode, its turn, its text size and
 * fitting its edges (`DisplaySection`, D28 and D29). The mirror and the thumbnails are at the
 * page's own shape (D30).
 */
import { useMutation } from "@tanstack/react-query";
import { useEffect, useState } from "react";
import { Link, useNavigate, useParams } from "react-router-dom";
import { api, invalidateLayouts, useCatalog, useLayout, useLayouts, useTurns, useScreen } from "../api";
import type { Catalog, LayoutDetail, ThemeChoice, ScreenSummary } from "../api/types";
import { LivePicture } from "../components/mirror";
import { Ring } from "../components/ring";
import { BarActions, BarTitle } from "../components/shell-bar";
import { Thumb } from "../components/thumb";
import { useApply } from "../components/use-apply";
import { Button, ButtonLink, PlainButton } from "../components/ui/button";
import { useConfirm } from "../components/ui/confirm";
import { TextField } from "../components/ui/field";
import { Menu } from "../components/ui/menu";
import { Page, Section } from "../components/ui/page";
import { Segmented } from "../components/ui/segmented";
import { Select } from "../components/ui/select";
import { Sheet } from "../components/ui/sheet";
import { DisplaySection } from "../components/display-section";
import { ListSkeleton } from "../components/ui/skeleton";
import { ErrorState } from "../components/ui/states";
import { useToast } from "../components/ui/toast";
import { addScreen } from "../lib/add-screen";
import { errorMessage } from "../lib/errors";
import { revLine, revMismatch, when } from "../lib/format";
import { displaySize } from "../lib/display-fit";
import { playing, rotationNow, scheduleAt, upNext } from "../lib/schedule";
import { useIsDesk } from "../lib/useBreakpoint";
import { useNow } from "../lib/useNow";
import { useUrlDetail } from "../lib/useUrlState";
import { cn, plural } from "../lib/utils";
import { pageTitle } from "../lib/widgets";
import { docs, panelOrigin } from "../lib/where";

export const THEMES: { value: ThemeChoice; label: string }[] = [
  { value: "auto", label: "Follow the sun" },
  { value: "day", label: "Day" },
  { value: "night", label: "Night" },
  { value: "deep", label: "Deep" },
];

/** "Online" with its square dot, as the bar and the cards say it. */
export function Status({ online, onBar }: { online: boolean; onBar?: boolean }) {
  return (
    <span className={cn("flex items-center gap-1.5 text-small font-bold", onBar ? "text-white" : online ? "text-ink" : "text-mute")}>
      <span aria-hidden className={cn("h-2.5 w-2.5 shrink-0", online ? "bg-green" : "bg-mute")} />
      {online ? "Online" : "Offline"}
    </span>
  );
}

export default function ScreenPage() {
  const { slug = "" } = useParams();
  const screen = useScreen(slug);
  const layout = useLayout(screen.data?.layout.slug ?? "");
  const catalog = useCatalog();
  if (screen.isPending) return <ListSkeleton />;
  if (screen.isError) return <ErrorState error={screen.error} onRetry={() => void screen.refetch()} />;
  return <ScreenView w={screen.data} layout={layout.data} catalog={catalog.data} />;
}

function ScreenView({ w, layout: ld, catalog }: { w: ScreenSummary; layout: LayoutDetail | undefined; catalog: Catalog | undefined }) {
  const slug = w.slug;
  const desk = useIsDesk();
  const nowMs = useNow(1000);
  const apply = useApply(w.layout.slug);
  const toast = useToast();
  const confirm = useConfirm();
  const navigate = useNavigate();
  const [rename, setRename] = useUrlDetail("rename");
  const [themeOpen, setThemeOpen] = useUrlDetail("theme");
  const [pickOpen, setPickOpen] = useUrlDetail("layout");
  const mismatch = revMismatch(w);
  const size = displaySize(w);
  const shared = ld ? ld.screens.length : 0;
  const turns = useTurns(slug && w.layout.slug);
  const rotation = playing(ld?.layout.rotation ?? [], turns.data);
  // The rotation's own clock: it stands still while messages are up (W24).
  const rot = rotationNow(w.hold, nowMs / 1000);
  const first = scheduleAt(rotation, rot);
  // An offline screen shows nothing now: its pages are listed, none of them lit or counted down.
  const at = w.online ? first : null;
  const name = (id: string) => (ld ? pageTitle(ld.layout, catalog, id) : id.toUpperCase());
  const next = upNext(rotation, rot, desk ? 4 : 7);
  const strip = first ? [first.page, ...next] : [];

  const duplicate = useMutation({
    mutationFn: async () => {
      const made = await api.createLayout({ name: w.name, from: { layout: w.layout.slug } });
      return api.patchScreen(slug, { layout: made.slug });
    },
    onSuccess: (x) => {
      void invalidateLayouts();
      toast.show(`${x.name} has its own layout now: ${x.layout.name}`);
    },
    onError: (e) => toast.show(errorMessage(e), "error"),
  });

  const identify = () => {
    if (!w.online) return toast.show(`${w.name} is offline, so it cannot show its name.`, "error");
    void api
      .identify(slug)
      .then(() => toast.show(`${w.name} shows its name for 10 seconds`))
      .catch((e) => toast.show(errorMessage(e), "error"));
  };

  const forget = async () => {
    const ok = await confirm({
      title: `Forget ${w.name}?`,
      body: "Its key stops working. The screen goes back to showing a claim code, and you can claim it again.",
      confirmLabel: "Forget screen",
      tone: "danger",
    });
    if (!ok) return;
    try {
      await api.forgetScreen(slug);
      void invalidateLayouts();
      toast.show(`${w.name} is forgotten`);
      navigate("/screens", { replace: true });
    } catch (e) {
      toast.show(errorMessage(e), "error");
    }
  };

  const mirror = (
    <Link to={`/screens/${encodeURIComponent(slug)}/mirror`} aria-label={`${w.name} full screen`} className="press relative block">
      <LivePicture fetcher={() => api.mirror(slug)} alt={w.online ? `What ${w.name} shows now` : `What ${w.name} would show, if it were online`} width={size.width} height={size.height} deps={[slug]} />
      <span className={cn("absolute left-2 top-2 px-2 py-1 text-label", w.online ? "bg-yellow text-ink" : "bg-black text-white outline outline-2 outline-white")}>
        {w.online ? "Live" : "Offline"}
      </span>
      {at && (
        <span className="absolute bottom-2 right-2 flex items-center gap-2 bg-black px-2.5 py-1.5 text-small font-bold text-white">
          <Ring left={at.left} of={at.dwell} />
          {name(at.page)}, {at.left} s
        </span>
      )}
    </Link>
  );

  const facts = (
    <div className="flex flex-wrap justify-between gap-x-4 gap-y-1 text-small font-bold text-mute">
      <span>{w.version ?? "Version not reported yet"}</span>
      <span>
        {size.width} x {size.height}
      </span>
      <span>{w.address ?? "Address not known yet"}</span>
    </div>
  );

  const buttons = (
    <div className="grid grid-cols-3 gap-2">
      <BigButton label="Identify" onClick={identify} glyph={<path d="M3 5h18v12H3zM8 21h8M12 17v4" />} />
      <BigButton
        label="Sun"
        onClick={() => setThemeOpen("1")}
        glyph={<path d="M12 8a4 4 0 1 1 0 8 4 4 0 0 1 0-8ZM12 2v3M12 19v3M2 12h3M19 12h3M5 5l2 2M17 17l2 2M5 19l2-2M17 7l2-2" />}
      />
      <Link
        to={`/layouts/${encodeURIComponent(w.layout.slug)}`}
        className={cn(
          "press flex min-h-[76px] flex-col items-center justify-center gap-1.5 border-2 border-ink px-2 text-center text-small font-bold",
          desk ? "bg-yellow text-ink" : "bg-paper text-ink hover:bg-ink/5",
        )}
      >
        <svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="square" aria-hidden>
          <path d="M3 3h8v8H3zM13 3h8v8h-8zM3 13h8v8H3zM13 13h8v8h-8z" />
        </svg>
        {desk ? `Edit ${w.layout.name}` : w.layout.name}
      </Link>
    </div>
  );

  const heard = (
    <section aria-label="Heartbeat" className="flex items-center gap-3 bg-black px-4 py-3.5 text-white">
      <svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="rgb(var(--accent))" strokeWidth="2" strokeLinecap="square" aria-hidden>
        <path d="M3 12h4l3-8 4 16 3-8h4" />
      </svg>
      <span className="grid min-w-0 flex-1">
        <span className="text-body font-bold">
          {!w.lastSeenAt
            ? "Not heard from yet"
            : w.online
              ? `Heard from ${secondsAgo(w.lastSeenAt, nowMs)}${w.page ? `, on ${name(w.page)}` : ""}`
              : `Offline since ${when(w.lastSeenAt, nowMs)}${w.page ? `, last on ${name(w.page)}` : ""}`}
        </span>
        <span className="text-small text-white">{revLine(w)}</span>
      </span>
    </section>
  );

  const bar = (
    <>
      <BarTitle>{w.name}</BarTitle>
      <BarActions>
        <span className="pr-1">
          <Status online={w.online} onBar />
        </span>
        <Menu
          label="Screen actions"
          onBar
          items={[
            { id: "rename", label: "Rename", onSelect: () => setRename("1") },
            { id: "layout", label: "Change layout", onSelect: () => setPickOpen("1") },
            ...(shared > 1 ? [{ id: "duplicate", label: "Duplicate its layout", onSelect: () => duplicate.mutate() }] : []),
            { id: "forget", label: "Forget screen", danger: true, onSelect: () => void forget() },
          ]}
        />
      </BarActions>
    </>
  );

  const sheets = (
    <>
      <RenameSheet open={!!rename} onClose={() => setRename("")} current={w.name} slug={slug} />
      <Sheet open={!!themeOpen} onClose={() => setThemeOpen("")} closeOnBack={false} title="Sun">
        {ld ? (
          <div className="grid gap-3">
            <Segmented label="Theme" stretch value={ld.layout.theme} onChange={(t) => void apply(ld, { ...ld.layout, theme: t })} options={THEMES} />
            <p className="text-small text-mute">
              Part of the layout {w.layout.name}
              {shared > 1 ? `, so it changes ${plural(shared, "screen")}.` : "."}
            </p>
          </div>
        ) : (
          <ListSkeleton rows={1} />
        )}
      </Sheet>
      <LayoutSheet open={!!pickOpen} onClose={() => setPickOpen("")} w={w} />
    </>
  );

  const film = ld && strip.length > 0 && (
    <Section
      title="Rotation"
      id="rotation"
      action={
        <Link
          to={`/layouts/${encodeURIComponent(w.layout.slug)}`}
          className="press -my-3 inline-flex min-h-[44px] min-w-[44px] items-center justify-end text-small font-bold underline underline-offset-4"
        >
          Edit
        </Link>
      }
    >
      <ol aria-label="Rotation" className="-mx-4 flex gap-2 overflow-x-auto px-4 pb-1 pt-1 [scrollbar-width:none] md:mx-0 md:px-0">
        {strip.map((id, k) => (
          <li key={id} aria-current={at && k === 0 ? "true" : undefined} data-page={id} className={cn("w-28 shrink-0", at && k === 0 && "outline outline-[3px] outline-accent")}>
            <Link to={`/layouts/${encodeURIComponent(w.layout.slug)}/pages/${encodeURIComponent(id)}`} className="press grid">
              <Thumb slug={w.layout.slug} layout={ld.layout} page={id} alt="" screen={w} />
              <span className={cn("px-1 py-0.5 text-label", at && k === 0 ? "bg-yellow text-ink" : "text-ink")}>
                {at && k === 0 ? `${name(id)}, on now` : at && k === 1 ? `${name(id)}, next` : name(id)}
              </span>
            </Link>
          </li>
        ))}
      </ol>
    </Section>
  );

  if (desk)
    return (
      <Page wide>
        {bar}
        <div className="grid grid-cols-[minmax(0,2fr)_minmax(280px,1fr)] items-start gap-6">
          <section aria-label={w.name} className="grid gap-4">
            <div className="bg-black p-4">{mirror}</div>
            <div className="grid gap-1">
              <h2 className="text-display font-black">{w.name}</h2>
              <div className="flex flex-wrap gap-x-4 gap-y-1 text-small font-bold text-mute">
                <Status online={w.online} />
                {at && (
                  <span>
                    {name(at.page)}, {at.left} s left
                  </span>
                )}
                <span>{w.version ?? "Version not reported yet"}</span>
                <span>
                  {size.width} x {size.height}
                </span>
                <span>{w.address ?? "Address not known yet"}</span>
              </div>
              {mismatch && <p className="text-body font-bold text-hot">{mismatch}</p>}
            </div>
            {buttons}
            {heard}
            <DisplaySection w={w} />
          </section>
          <aside aria-label={at ? "Up next" : "Its pages"} className="grid gap-3">
            <h2 className="text-label">{at ? "Up next" : "Its pages"}</h2>
            {ld && (
              <ol className="grid grid-cols-2 gap-2.5">
                {(at ? next : strip.slice(0, 4)).map((id) => (
                  <li key={id}>
                    <Link to={`/layouts/${encodeURIComponent(w.layout.slug)}/pages/${encodeURIComponent(id)}`} className="press grid gap-1">
                      <Thumb slug={w.layout.slug} layout={ld.layout} page={id} alt="" screen={w} />
                      <span className="text-small font-black">{name(id)}</span>
                    </Link>
                  </li>
                ))}
              </ol>
            )}
            <AddAScreen />
          </aside>
        </div>
        {sheets}
      </Page>
    );

  return (
    <Page wide>
      {bar}
      <div className="grid gap-2.5">
        {mirror}
        {facts}
        {mismatch && <p className="text-body font-bold text-hot">{mismatch}</p>}
      </div>
      {film}
      {buttons}
      {heard}
      <DisplaySection w={w} />
      {sheets}
    </Page>
  );
}

function secondsAgo(iso: string, now: number): string {
  const s = Math.max(0, Math.round((now - Date.parse(iso)) / 1000));
  return s < 90 ? `${s} s ago` : when(iso, now);
}

function BigButton({ label, onClick, glyph }: { label: string; onClick: () => void; glyph: React.ReactNode }) {
  return (
    <PlainButton
      onClick={onClick}
      className="flex min-h-[76px] flex-col items-center justify-center gap-1.5 border-2 border-ink bg-paper px-3 text-center text-small font-bold text-ink hover:bg-ink/5"
    >
      <svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="square" aria-hidden>
        {glyph}
      </svg>
      {label}
    </PlainButton>
  );
}

/** How to add a screen: the install command when the hub knows its screen address, else how to set it; and the browser screen's whole link. */
export function AddAScreen() {
  const catalog = useCatalog();
  const a = addScreen(panelOrigin(), catalog.data?.hub?.hubUrl);
  const code = "block select-all break-all border-2 border-white p-2.5 text-small text-white";
  return (
    <section aria-labelledby="add-a-screen" className="grid gap-2 bg-black p-4 text-white">
      <h2 id="add-a-screen" className="text-label text-accent">
        Add a screen
      </h2>
      {a.kind === "ready" ? (
        <>
          <p className="text-body font-bold">On the new screen's device, run:</p>
          <code className={code}>{a.install}</code>
          <p className="text-small text-white">Then scan the code it shows.</p>
        </>
      ) : (
        <>
          <p className="text-body font-bold">This hub does not know the address screens reach it at, so a screen cannot be installed yet.</p>
          <p className="text-small text-white">
            Set <code className="font-bold">VESPER_HUB_URL</code> on the hub to its address on your network, like{" "}
            <code className="font-bold">http://192.168.1.10:7900</code>, and restart it. The install command shows here then.{" "}
            <a href={docs("hub/environment/")} className="font-bold underline underline-offset-4">
              Environment
            </a>
          </p>
        </>
      )}
      <p className="text-small text-white">A screen with a browser needs no install. Open this on it:</p>
      <code className={code}>{a.display}</code>
    </section>
  );
}

function LayoutSheet({ open, onClose, w }: { open: boolean; onClose: () => void; w: ScreenSummary }) {
  const layouts = useLayouts();
  const toast = useToast();
  const pick = useMutation({
    mutationFn: (l: string) => api.patchScreen(w.slug, { layout: l }),
    onSuccess: (x) => {
      void invalidateLayouts();
      toast.show(x.online ? `${x.name} shows ${x.layout.name} in a moment` : `${x.name} shows ${x.layout.name} when it is back online`);
      onClose();
    },
    onError: (e) => toast.show(errorMessage(e), "error"),
  });
  return (
    <Sheet open={open} onClose={onClose} closeOnBack={false} title="Change layout">
      <div className="grid gap-3">
        <Select
          label="Layout this screen shows"
          value={w.layout.slug}
          onChange={(l) => l !== w.layout.slug && pick.mutate(l)}
          options={(layouts.data ?? []).map((l) => ({ id: l.slug, label: l.name, hint: plural(l.screens.length, "screen") }))}
        />
        <ButtonLink to={`/layouts/${encodeURIComponent(w.layout.slug)}`} viewTransition>
          Edit {w.layout.name}
        </ButtonLink>
      </div>
    </Sheet>
  );
}

function RenameSheet({ open, onClose, current, slug }: { open: boolean; onClose: () => void; current: string; slug: string }) {
  const [name, setName] = useState(current);
  const [err, setErr] = useState<string | null>(null);
  const toast = useToast();
  useEffect(() => {
    if (open) {
      setName(current);
      setErr(null);
    }
  }, [open, current]);
  const save = useMutation({
    mutationFn: () => api.patchScreen(slug, { name: name.trim() }),
    onSuccess: (w) => {
      void invalidateLayouts();
      toast.show(`Renamed to ${w.name}`);
      onClose();
    },
    onError: (e) => setErr(errorMessage(e)),
  });
  return (
    <Sheet
      open={open}
      onClose={onClose}
      closeOnBack={false}
      title="Rename screen"
      dirty={name !== current}
      onSubmit={() => save.mutate()}
      footer={
        <Button type="submit" className="w-full" disabled={!name.trim() || name === current || save.isPending}>
          Apply
        </Button>
      }
    >
      <TextField label="Name" value={name} autoCapitalize="words" enterKeyHint="done" onChange={(e) => setName(e.target.value)} error={err} />
    </Sheet>
  );
}
