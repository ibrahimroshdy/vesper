/**
 * One screen of a layout (spec B2 "Screen"; the Screen and DeskScreen mockups). The picture is the
 * interface: the hub's render with every region tappable, numbered as the rows below. A region
 * opens its widget (`?region=`): a sheet on a phone and a tablet, the right pane of three from
 * 1024 px (the rotation on the left, the picture in the middle). The screen's own settings (on or
 * off, how long it stays, its colour) apply at once with Undo. Hold the picture, or Shift, to see
 * the version before; after an apply the changed area flashes for 2 s.
 *
 * Keyboard on a desktop: arrows move between parts, Enter goes into the part's options, Escape
 * closes it, Cmd Z or Ctrl Z undoes the last apply.
 */
import { useCallback, useEffect, useRef, useState } from "react";
import { Link, useNavigate, useParams } from "react-router-dom";
import { api, useCatalog, useLayout, useVersions } from "../api";
import type { Catalog, Layout, LayoutDetail, Poster, Rect } from "../api/types";
import { ChevronRight, Plus } from "../components/icons";
import { ScreenPicture } from "../components/screen-picture";
import { BarActions, BarTitle } from "../components/shell-bar";
import { Thumb } from "../components/thumb";
import { type Change, useApply, useUndo } from "../components/use-apply";
import { usePicture } from "../components/use-picture";
import { useSymbolNames } from "../components/use-symbol-names";
import { type Applied, useWidgetDraft, WidgetEditor } from "../components/widget-editor";
import { BAR, BarEditor, barChips, barDef } from "../components/bar-editor";
import { WidgetIcon } from "../components/widget-icons";
import { ButtonLink, PlainButton } from "../components/ui/button";
import { useConfirm } from "../components/ui/confirm";
import { Menu } from "../components/ui/menu";
import { Section } from "../components/ui/page";
import { Sheet } from "../components/ui/sheet";
import { ListSkeleton } from "../components/ui/skeleton";
import { EmptyState, ErrorState } from "../components/ui/states";
import { Stepper } from "../components/ui/stepper";
import { POSTER_WORDS, Swatches } from "../components/ui/swatches";
import { useToast } from "../components/ui/toast";
import { ToggleTrack } from "../components/ui/toggle";
import { TextField } from "../components/ui/field";
import { Button } from "../components/ui/button";
import { standsFor } from "../lib/calendar";
import { editorKey, isTyping, nextRegion } from "../lib/editor-keys";
import { patchSlot } from "../lib/layout-edit";
import { usePosterColour } from "../lib/poster-colour";
import { useIsDesk } from "../lib/useBreakpoint";
import { useCloseOnBack } from "../lib/useCloseOnBack";
import { useUnsaved } from "../lib/useUnsaved";
import { useUrlDetail } from "../lib/useUrlState";
import { cn } from "../lib/utils";
import { removeCustomScreen, renameCustomScreen, resolveScreen, type ResolvedScreen, screenPosters, screenTitle, valueChips } from "../lib/widgets";
import { MAX_SCREEN_NAME } from "../api/types";

const FLASH_MS = 2000;
const DWELL_PRESETS = [10, 14, 20, 30, 60];

export default function ScreenPage() {
  const { slug = "", screen = "" } = useParams();
  const q = useLayout(slug);
  const catalog = useCatalog();
  if (q.isPending || catalog.isPending) return <ListSkeleton rows={4} />;
  if (q.isError) return <ErrorState error={q.error} onRetry={() => void q.refetch()} />;
  if (catalog.isError) return <ErrorState error={catalog.error} onRetry={() => void catalog.refetch()} />;
  return <Editor detail={q.data} catalog={catalog.data} screen={screen} />;
}

function Editor({ detail, catalog, screen }: { detail: LayoutDetail; catalog: Catalog; screen: string }) {
  const slug = detail.slug;
  const l = detail.layout;
  const desk = useIsDesk();
  const [region, setRegion] = useUrlDetail("region");
  const [naming, setNaming] = useUrlDetail("rename");
  const [flash, setFlash] = useState<Rect[]>([]);
  const [lastUndo, setLastUndo] = useState<Change | null>(null);
  const apply = useApply(slug);
  const toast = useToast();
  const confirm = useConfirm();
  const navigate = useNavigate();
  const colour = usePosterColour(catalog);
  const symbolName = useSymbolNames();
  const s = resolveScreen(l, catalog, screen);
  const slot = l.rotation.find((x) => x.screen === screen);
  const { draft, setDraft, dirty, drop } = useWidgetDraft(detail, catalog, screen, region);
  // The desktop's right pane asks like a sheet does; on a phone the sheet itself asks.
  const edited = desk && dirty;
  const mayLeave = useUnsaved(edited);

  // The picture as it is now, and the version before it (for the hold).
  const now = usePicture(["preview", slug, screen, JSON.stringify(l)], () => api.preview(slug, l, { screen }));
  const history = useVersions({ layout: slug });
  const prev = history.data?.items.find((v) => v.rev === detail.rev - 1);
  const before = usePicture(["version", prev?.id ?? 0, screen], () => api.versionPreview(prev!.id, { screen }), !!prev);
  // On a desktop the centre shows the draft while a part is being edited.
  const draftPic = usePicture(
    ["draft", slug, screen, detail.rev, JSON.stringify(draft)],
    () => api.previewChanged(slug, draft, { screen, before: detail.rev }),
    desk && !!region && dirty,
  );

  const flashOff = useRef<ReturnType<typeof setTimeout> | null>(null);
  const showFlash = useCallback((rects: Rect[]) => {
    setFlash(rects);
    if (flashOff.current) clearTimeout(flashOff.current);
    flashOff.current = setTimeout(() => setFlash([]), FLASH_MS);
  }, []);
  useEffect(() => () => void (flashOff.current && clearTimeout(flashOff.current)), []);

  /** After any apply: the changed area flashes, and Cmd Z knows where to go back to. */
  const applied = useCallback(
    async (a: Applied) => {
      setLastUndo({ before: a.before, made: a.rev });
      try {
        const r = await api.previewChanged(slug, a.layout, { screen, before: a.before });
        showFlash(r.changed);
      } catch {
        /* the picture still updates; only the flash is missing */
      }
    },
    [slug, screen, showFlash],
  );

  const direct = async (next: Layout, words: string) => {
    const r = await apply(detail, next, words);
    if (r.ok) void applied({ rev: r.rev, before: r.before, layout: next });
    else if (r.key !== undefined) toast.show(r.message, "error");
  };

  const undoChange = useUndo();
  const undo = useCallback(async () => {
    if (lastUndo === null) return toast.show("Nothing to undo here yet");
    if (await undoChange(slug, lastUndo)) setLastUndo(null);
  }, [lastUndo, slug, toast, undoChange]);

  /** Another part, or none, asking first when an edit would be lost. */
  const goRegion = useCallback(
    async (id: string) => {
      if (id !== region && (await mayLeave())) setRegion(id);
    },
    [mayLeave, region, setRegion],
  );
  useCloseOnBack(edited, () => void goRegion(""), true, true);

  // The desktop's keys.
  useEffect(() => {
    if (!desk || !s) return;
    const on = (e: KeyboardEvent) => {
      if (document.querySelector("[role=dialog]")) return;
      const a = editorKey({ key: e.key, metaKey: e.metaKey, ctrlKey: e.ctrlKey, shiftKey: e.shiftKey, typing: isTyping(e.target) });
      if (!a) return;
      if (a.kind === "move") {
        e.preventDefault();
        const next = nextRegion(
          s.regions.map((r) => r.region),
          region || null,
          a.dir,
        );
        if (next) void goRegion(next);
      } else if (a.kind === "open") {
        if (!region) {
          const first = s.regions[0]?.region.id;
          if (first) void goRegion(first);
        }
        // Into the part's options.
        requestAnimationFrame(() => document.querySelector<HTMLElement>("[data-pane] [data-option] button, [data-pane] [data-option] input")?.focus());
      } else if (a.kind === "close") {
        if (region && !isTyping(e.target)) void goRegion("");
      } else if (a.kind === "undo") {
        e.preventDefault();
        void undo();
      }
    };
    window.addEventListener("keydown", on);
    return () => window.removeEventListener("keydown", on);
  }, [desk, s, region, goRegion, undo]);

  if (!s || !slot)
    return (
      <EmptyState action={<ButtonLink to={`/layouts/${encodeURIComponent(slug)}`}>Back to the rotation</ButtonLink>}>
        {detail.name} has no screen called {screen}.
      </EmptyState>
    );

  const posters = screenPosters(catalog, s);
  const ctx = { layout: l, catalog, screen, symbolName };
  const topBar = barDef(catalog);
  const hotspots = [
    // The top bar is on every screen; its options are the layout's.
    ...(topBar ? [{ id: BAR, number: "Bar", rect: { x: 0, y: 0, w: 1280, h: 72 }, label: "Top bar, on every screen" }] : []),
    ...s.regions.map((r) => ({
      id: r.region.id,
      number: r.number,
      rect: r.region,
      label: `Part ${r.number}, ${r.def?.name ?? r.spec.kind}`,
    })),
  ];
  const showDraft = desk && !!region && dirty && draftPic.url;

  const picture = (
    <ScreenPicture
      src={showDraft ? draftPic.url : now.url}
      before={showDraft ? now.url : prev ? before.url : null}
      alt={`${s.name} as the wall draws it`}
      hotspots={hotspots}
      selected={region || null}
      onPick={(id) => void goRegion(id)}
      dashed={showDraft ? draftPic.changed : []}
      flash={flash}
      shift={desk}
      footer={
        <div className="flex flex-wrap justify-between gap-x-4 text-small font-bold text-white">
          <span>{desk ? "Click a part to edit it" : "Tap a part to change it"}</span>
          <span>{desk ? "Hold Shift to see before" : "Hold to see before"}</span>
        </div>
      }
    />
  );

  const remove = async () => {
    if (!(await confirm({ title: `Delete ${s.name}?`, body: "Its widgets go with it. History keeps the versions that had it.", confirmLabel: "Delete screen", tone: "danger" })))
      return;
    const r = await apply(detail, removeCustomScreen(l, screen), `${s.name} deleted`);
    if (r.ok) navigate(`/layouts/${encodeURIComponent(slug)}`, { replace: true });
  };

  const bar = (
    <BarActions>
      <PlainButton
        role="switch"
        aria-checked={slot.enabled}
        aria-label={`${s.name} in the rotation`}
        onClick={() => void direct(patchSlot(l, screen, { enabled: !slot.enabled }), `${s.name} ${slot.enabled ? "off" : "on"}`)}
        className="flex h-11 items-center gap-2 px-2 text-small font-bold text-white"
      >
        {slot.enabled ? "On" : "Off"}
        <ToggleTrack on={slot.enabled} />
      </PlainButton>
      <Menu
        label="Screen actions"
        onBar
        items={[
          ...(s.custom ? [{ id: "rename", label: "Rename", onSelect: () => setNaming("1") }] : []),
          { id: "history", label: "History", to: `/history?layout=${encodeURIComponent(slug)}` },
          ...(s.custom ? [{ id: "delete", label: "Delete screen", danger: true, onSelect: () => void remove() }] : []),
        ]}
      />
    </BarActions>
  );

  const settings = (
    <ScreenSettings
      s={s}
      dwell={slot.dwell}
      colourValue={slot.colour ?? null}
      posters={posters}
      colour={colour}
      catalog={catalog}
      onDwell={(n) => void direct(patchSlot(l, screen, { dwell: n }), `${s.name} on screen ${n} s`)}
      onColour={(p) => void direct(patchSlot(l, screen, { colour: p }), p ? `${s.name} wears ${POSTER_WORDS[p].toLowerCase()}` : `${s.name} in its own colour`)}
    />
  );

  const editor = region === BAR ? (
    <BarEditor
      detail={detail}
      catalog={catalog}
      screen={screen}
      draft={draft}
      setDraft={setDraft}
      dirty={dirty}
      pane={desk}
      onCancel={() => setRegion("")}
      onApplied={(a) => {
        void applied(a);
        drop();
        setRegion("");
      }}
    />
  ) : region ? (
    <WidgetEditor
      detail={detail}
      catalog={catalog}
      screen={screen}
      region={region}
      draft={draft}
      setDraft={setDraft}
      dirty={dirty}
      pane={desk}
      onCancel={() => setRegion("")}
      onApplied={(a) => {
        void applied(a);
        drop();
        setRegion("");
      }}
    />
  ) : null;

  const nameSheet = (
    <RenameScreen
      open={!!naming}
      current={s.name}
      onClose={() => setNaming("")}
      onSave={async (name) => {
        const r = await apply(detail, renameCustomScreen(l, screen, name), `Renamed ${name}`);
        if (r.ok) setNaming("");
        return r.ok ? null : r.message;
      }}
    />
  );

  if (desk)
    return (
      <div className="-mx-8 -mb-12 -mt-6 flex h-[calc(100dvh-64px)] min-h-0">
        <BarTitle>{`${detail.name}: ${s.name}`}</BarTitle>
        {bar}
        <RotationPane detail={detail} catalog={catalog} current={screen} />
        <div className="flex min-w-0 flex-1 flex-col gap-5 overflow-y-auto p-6">
          <div className="bg-black p-4">{picture}</div>
          {settings}
          <p className="text-small font-bold text-mute">Arrow keys move between parts, Enter opens one, Escape closes it, Cmd Z or Ctrl Z undoes.</p>
        </div>
        <aside data-pane="" aria-label={region ? "Options" : "Parts"} className="flex w-[300px] shrink-0 flex-col border-l-2 border-ink bg-paper xl:w-[360px]">
          {editor ?? (
            <div className="grid content-start gap-3 overflow-y-auto p-5">
              <h2 className="text-title font-black">Parts</h2>
              <RegionRows s={s} ctx={ctx} selected={null} onOpen={(id) => void goRegion(id)} />
            </div>
          )}
        </aside>
        {nameSheet}
      </div>
    );

  return (
    <div className="grid gap-5">
      <BarTitle>{s.name}</BarTitle>
      {bar}
      <div className="sticky top-[calc(var(--m-safe-top)+var(--m-header-h)+12px)] z-bar -mx-4 -mt-5 bg-black px-4 pb-3 pt-3 md:top-0 md:mx-0 md:mt-0">
        {picture}
      </div>
      <RegionRows s={s} ctx={ctx} selected={region || null} onOpen={(id) => setRegion(id)} />
      {settings}
      {editor}
      {nameSheet}
    </div>
  );
}

/* ---------- parts ---------- */

function RegionRows({
  s,
  ctx,
  selected,
  onOpen,
}: {
  s: ResolvedScreen;
  ctx: Parameters<typeof valueChips>[2];
  selected: string | null;
  onOpen: (id: string) => void;
}) {
  const bar = barDef(ctx.catalog);
  const barOn = selected === BAR;
  return (
    <ol aria-label="Parts" className="border-t-2 border-ink">
      {bar && (
        <li className={cn("border-b-2 border-ink", barOn && "bg-yellow")}>
          <PlainButton
            data-row={BAR}
            onClick={() => onOpen(BAR)}
            aria-label={`Top bar, on every screen: ${barChips(ctx.layout, bar).join(", ")}. Change`}
            className="flex min-h-[64px] w-full items-center gap-3 py-2 hover:bg-ink/5"
          >
            <span className="flex h-7 shrink-0 items-center justify-center bg-black px-1.5 text-small font-black text-accent">Bar</span>
            <span className="grid min-w-0 flex-1 gap-1">
              <span className="flex items-center gap-2 text-body font-black">
                <WidgetIcon id={bar.icon} className="h-4 w-4 shrink-0" />
                Top bar
              </span>
              <span className="flex flex-wrap gap-1.5">
                {barChips(ctx.layout, bar).map((c, i) => (
                  <span key={i} className="border border-ink bg-paper px-1.5 py-px text-small font-bold text-ink">
                    {c}
                  </span>
                ))}
              </span>
            </span>
            <ChevronRight className="h-5 w-5 shrink-0" />
          </PlainButton>
        </li>
      )}
      {s.regions.map((r) => {
        const on = selected === r.region.id;
        const other = standsFor(ctx.layout, ctx.catalog, s.id, r.spec.kind);
        const chips = other ? [other] : r.def ? valueChips(r.def, r.spec, ctx) : [];
        return (
          <li key={r.region.id} className={cn("border-b-2 border-ink", on && "bg-yellow")}>
            <PlainButton
              data-row={r.region.id}
              onClick={() => onOpen(r.region.id)}
              aria-label={`Part ${r.number}, ${r.def?.name ?? r.spec.kind}: ${chips.join(", ")}. Change`}
              className="flex min-h-[64px] w-full items-center gap-3 py-2 hover:bg-ink/5"
            >
              <span className={cn("flex h-7 w-7 shrink-0 items-center justify-center text-small font-black", on ? "bg-black text-accent" : "bg-black text-accent")}>{r.number}</span>
              <span className="grid min-w-0 flex-1 gap-1">
                <span className="flex items-center gap-2 text-body font-black">
                  <WidgetIcon id={r.def?.icon} className="h-4 w-4 shrink-0" />
                  {r.def?.name ?? r.spec.kind}
                </span>
                {chips.length > 0 && (
                  <span className="flex flex-wrap gap-1.5">
                    {chips.map((c, i) => (
                      <span key={i} className="border border-ink bg-paper px-1.5 py-px text-small font-bold text-ink">
                        {c}
                      </span>
                    ))}
                  </span>
                )}
              </span>
              <ChevronRight className="h-5 w-5 shrink-0" />
            </PlainButton>
          </li>
        );
      })}
    </ol>
  );
}

/* ---------- on screen, colour ---------- */

function ScreenSettings({
  s,
  dwell,
  colourValue,
  posters,
  colour,
  catalog,
  onDwell,
  onColour,
}: {
  s: ResolvedScreen;
  dwell: number;
  colourValue: Poster | null;
  posters: Poster[];
  colour: (p: Poster) => string;
  catalog: Catalog;
  onDwell: (n: number) => void;
  onColour: (p: Poster | null) => void;
}) {
  const d = catalog.dwell ?? { min: 8, max: 60, default: 14 };
  return (
    <div className="grid gap-5 lg:grid-cols-[auto_1fr] lg:items-start lg:gap-8">
      <Section title="On screen">
        <Stepper label="On screen" value={dwell} min={d.min} max={d.max} presets={DWELL_PRESETS.filter((p) => p >= d.min && p <= d.max)} unit="s" onChange={onDwell} />
      </Section>
      <Section title="Colour">
        {posters.length ? (
          <Swatches label={`${s.name} colour`} value={colourValue} options={posters} colour={colour} onChange={onColour} />
        ) : (
          <p className="text-body">
            {s.id === "homelab" ? "HOMELAB wears its status colour: green, amber or red." : `No colour reads under every part of ${s.name}; it keeps its own.`}
          </p>
        )}
      </Section>
    </div>
  );
}

/* ---------- the desktop's left pane ---------- */

function RotationPane({ detail, catalog, current }: { detail: LayoutDetail; catalog: Catalog; current: string }) {
  const l = detail.layout;
  return (
    <aside aria-label="Rotation" className="hidden w-[170px] shrink-0 flex-col gap-2.5 overflow-y-auto border-r-2 border-ink p-4 lg:flex xl:w-[232px]">
      <h2 className="text-label">Rotation</h2>
      <ol className="grid gap-1.5">
        {l.rotation.map((slot) => {
          const on = slot.screen === current;
          const name = screenTitle(l, catalog, slot.screen);
          return (
            <li key={slot.screen}>
              <Link
                to={`/layouts/${encodeURIComponent(detail.slug)}/screens/${encodeURIComponent(slot.screen)}`}
                aria-current={on ? "page" : undefined}
                className={cn("press -mx-2 flex items-center gap-2.5 p-1.5", on ? "bg-yellow text-ink" : "hover:bg-ink/5")}
              >
                <Thumb slug={detail.slug} layout={l} screen={slot.screen} alt="" off={!slot.enabled} className={cn("w-20 shrink-0 xl:w-24", on && "outline outline-2 outline-ink")} />
                <span className="grid min-w-0 text-small font-black">
                  <span className={cn(!slot.enabled && !on && "text-mute")}>{name}</span>
                  <span className="font-bold">{slot.enabled ? `${slot.dwell} s` : "Off"}</span>
                </span>
              </Link>
            </li>
          );
        })}
      </ol>
      <ButtonLink to={`/layouts/${encodeURIComponent(detail.slug)}?new=screen`} variant="secondary" small className="border-dashed">
        <Plus className="h-4 w-4" /> New screen
      </ButtonLink>
    </aside>
  );
}

/* ---------- rename a custom screen ---------- */

function RenameScreen({ open, current, onClose, onSave }: { open: boolean; current: string; onClose: () => void; onSave: (name: string) => Promise<string | null> }) {
  const [name, setName] = useState(current);
  const [err, setErr] = useState<string | null>(null);
  useEffect(() => {
    if (open) {
      setName(current);
      setErr(null);
    }
  }, [open, current]);
  const tooLong = [...name].length > MAX_SCREEN_NAME;
  return (
    <Sheet
      open={open}
      onClose={onClose}
      closeOnBack={false}
      title="Rename screen"
      dirty={name !== current}
      onSubmit={() => void onSave(name.trim()).then(setErr)}
      footer={
        <Button type="submit" className="w-full" disabled={!name.trim() || tooLong || name === current}>
          Apply
        </Button>
      }
    >
      <TextField
        label="Name"
        value={name}
        maxLength={MAX_SCREEN_NAME}
        autoCapitalize="words"
        enterKeyHint="done"
        onChange={(e) => setName(e.target.value)}
        hint={`Its tab on the wall, up to ${MAX_SCREEN_NAME} letters`}
        error={tooLong ? "Too long" : err}
      />
    </Sheet>
  );
}
