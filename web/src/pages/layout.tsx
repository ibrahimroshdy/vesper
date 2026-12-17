/**
 * A layout's rotation (spec B2 "Layout"; the Rotation mockup): every screen's real thumbnail with
 * its place in the loop and its dwell. Hold one to move it (a finger 300 ms, a mouse 6 px, the
 * keyboard Space and arrows); drag it into Off to switch it off, out of Off to switch it on. Tap
 * one for its Screen page. Play runs the loop at four times speed with the wall's slide. New
 * screen starts one from a template. Under the loop, what the whole layout shares: theme,
 * formats, units and home. Every change applies at once with Undo (D9).
 */
import {
  closestCenter,
  type CollisionDetection,
  DndContext,
  type DragEndEvent,
  KeyboardSensor,
  TouchSensor,
  useDraggable,
  useDroppable,
  useSensor,
  useSensors,
  pointerWithin,
} from "@dnd-kit/core";
import { useMutation } from "@tanstack/react-query";
import { useEffect, useRef, useState } from "react";
import { Link, Navigate, useNavigate, useParams, useSearchParams } from "react-router-dom";
import { api, invalidateLayouts, useCatalog, useLayout, useTemplates, useTurns } from "../api";
import { HubError } from "../api/client";
import type { Catalog, Layout, LayoutDetail, Place } from "../api/types";
import { MAX_SCREEN_NAME } from "../api/types";
import { Plus } from "../components/icons";
import { PlacePicker } from "../components/options/place-picker";
import { MapDot } from "../components/options/option-control";
import { BarActions, BarTitle } from "../components/shell-bar";
import { Thumb } from "../components/thumb";
import { YourCalendar } from "../components/your-calendar";
import { DateAndTime } from "../components/date-and-time";
import { appliedWords, useApply, useUndo } from "../components/use-apply";
import { Button, PlainButton } from "../components/ui/button";
import { useConfirm } from "../components/ui/confirm";
import { TextField } from "../components/ui/field";
import { Menu } from "../components/ui/menu";
import { Page, Section } from "../components/ui/page";
import { Segmented } from "../components/ui/segmented";
import { Select } from "../components/ui/select";
import { Sheet } from "../components/ui/sheet";
import { ListSkeleton } from "../components/ui/skeleton";
import { MouseOnly, readingOrder } from "../components/ui/sortable-chips";
import { ErrorState } from "../components/ui/states";
import { useToast } from "../components/ui/toast";
import { dragBusy, dragEnded, dragStarted } from "../lib/drag";
import { summary } from "../lib/diff";
import { errorMessage } from "../lib/errors";
import { moveSlot, patchSlot } from "../lib/layout-edit";
import { localTime, placeLine, placePrompt } from "../lib/places";
import { loopWords, playing as plays } from "../lib/schedule";
import { useUrlDetail } from "../lib/useUrlState";
import { cn, plural } from "../lib/utils";
import { addCustomScreen, screenTitle, withHome } from "../lib/widgets";
import { THEMES } from "./wall";

const OFF = "__off";

/**
 * Where a held tile lands: what the finger or the pointer is over, the smallest such target first
 * (an Off tile before the Off tray around it); with the keyboard, the nearest centre.
 */
const landing: CollisionDetection = (args) => {
  const under = pointerWithin(args);
  if (under.length === 0) return closestCenter(args);
  const area = (id: string | number) => {
    const r = args.droppableRects.get(id);
    return r ? r.width * r.height : Number.POSITIVE_INFINITY;
  };
  return [...under].sort((a, b) => area(a.id) - area(b.id));
};

export default function LayoutPage() {
  const { slug = "" } = useParams();
  const [params] = useSearchParams();
  const q = useLayout(slug);
  const catalog = useCatalog();
  // The v1 link to a screen's sheet goes to its page now.
  const old = params.get("screen");
  if (old) return <Navigate to={`/layouts/${encodeURIComponent(slug)}/screens/${encodeURIComponent(old)}`} replace />;
  if (q.isPending || catalog.isPending) return <ListSkeleton rows={6} />;
  if (q.isError) return <ErrorState error={q.error} onRetry={() => void q.refetch()} />;
  if (catalog.isError) return <ErrorState error={catalog.error} onRetry={() => void catalog.refetch()} />;
  return <Rotation detail={q.data} catalog={catalog.data} />;
}

function Rotation({ detail: d, catalog }: { detail: LayoutDetail; catalog: Catalog }) {
  const slug = d.slug;
  const l = d.layout;
  const turns = useTurns(slug);
  const loop = plays(l.rotation, turns.data);
  const apply = useApply(slug);
  const [sheet, setSheet] = useUrlDetail("do");
  const [creating, setCreating] = useUrlDetail("new");
  const [playing, setPlaying] = useUrlDetail("play");
  const [lit, setLit] = useState<string | null>(null);
  const toast = useToast();
  const confirm = useConfirm();
  const navigate = useNavigate();

  const direct = async (next: Layout) => {
    const r = await apply(d, next, summary(l, next, catalog));
    if (!r.ok && r.key !== undefined) toast.show(r.message, "error");
  };

  const remove = async () => {
    const ok = await confirm({
      title: `Delete ${d.name}?`,
      body: "Its history and snapshots go with it. A layout a wall uses cannot be deleted.",
      confirmLabel: "Delete layout",
      tone: "danger",
    });
    if (!ok) return;
    try {
      await api.deleteLayout(slug);
      void invalidateLayouts();
      toast.show(`${d.name} is deleted`);
      navigate("/layouts", { replace: true });
    } catch (e) {
      toast.show(errorMessage(e), "error");
    }
  };

  return (
    <Page wide>
      <BarTitle>{d.name}</BarTitle>
      <BarActions>
        <Button small onClick={() => setPlaying("1")} aria-label="Play the rotation">
          <svg width="14" height="14" viewBox="0 0 24 24" fill="currentColor" aria-hidden>
            <path d="M6 4l14 8-14 8z" />
          </svg>
          Play
        </Button>
        <Menu
          label="Layout actions"
          onBar
          items={[
            { id: "rename", label: "Rename", onSelect: () => setSheet("rename") },
            { id: "snapshot", label: "Save snapshot", onSelect: () => setSheet("snapshot") },
            { id: "template", label: "Save as template", onSelect: () => setSheet("template") },
            { id: "apply", label: "Apply a template", onSelect: () => setSheet("apply") },
            { id: "history", label: "History", to: `/history?layout=${encodeURIComponent(slug)}` },
            { id: "delete", label: "Delete layout", danger: true, onSelect: () => void remove() },
          ]}
        />
      </BarActions>

      <div className="flex flex-wrap items-baseline justify-between gap-x-4 gap-y-1">
        <p className="text-small font-bold text-mute">
          {loopWords(loop)}
          {d.walls.length ? `, on ${d.walls.join(", ")}` : ", on no wall yet"}
        </p>
        <p className="text-small font-bold text-mute">Hold to move</p>
      </div>

      <Board
        detail={d}
        catalog={catalog}
        lit={lit}
        skipped={turns.data ? l.rotation.filter((s) => s.enabled && !loop.some((p) => p.screen === s.screen)).map((s) => s.screen) : []}
        onChange={(next, screen) => {
          setLit(screen);
          void direct(next);
        }}
        onNew={() => setCreating("screen")}
      />

      <WholeLayout detail={d} catalog={catalog} onChange={(next) => void direct(next)} />

      <p className="text-small">
        <Link to="/templates" className="press inline-flex min-h-[44px] items-center font-bold underline underline-offset-4">
          Templates
        </Link>{" "}
        hold layouts to start from.
      </p>

      <NewScreenSheet open={creating === "screen"} onClose={() => setCreating("")} detail={d} catalog={catalog} />
      <PlaySheet open={!!playing} onClose={() => setPlaying("")} detail={d} catalog={catalog} />
      <RenameSheet open={sheet === "rename"} onClose={() => setSheet("")} detail={d} />
      <NameSheet
        open={sheet === "snapshot"}
        onClose={() => setSheet("")}
        title="Save snapshot"
        hint="A named copy of this layout as it is now, to come back to."
        placeholder="Before the markets rework"
        run={async (name) => {
          const v = await api.versions({ layout: slug });
          const live = v.items.find((x) => x.rev === d.rev);
          if (!live) throw new HubError(404, "The live version is not in the history yet. Try again.");
          await api.snapshot(live.id, name);
          void invalidateLayouts();
          toast.show(`Snapshot ${name} saved`);
        }}
      />
      <NameSheet
        open={sheet === "template"}
        onClose={() => setSheet("")}
        title="Save as template"
        hint="A copy to start new layouts from. Later edits here do not change it."
        placeholder="Calm evenings"
        run={async (name) => {
          await api.createTemplate({ name, from: { layout: slug } });
          void invalidateLayouts();
          toast.show(`Template ${name} saved`);
        }}
      />
      <ApplyTemplateSheet open={sheet === "apply"} onClose={() => setSheet("")} detail={d} />
    </Page>
  );
}

/* ---------- the board: on, then off ---------- */

function Board({
  detail: d,
  catalog,
  lit,
  skipped,
  onChange,
  onNew,
}: {
  detail: LayoutDetail;
  catalog: Catalog;
  lit: string | null;
  /** On, with nothing to show yet: walls skip them until there is. */
  skipped: string[];
  onChange: (next: Layout, screen: string) => void;
  onNew: () => void;
}) {
  const l = d.layout;
  const sensors = useSensors(
    useSensor(MouseOnly, { activationConstraint: { distance: 6 } }),
    useSensor(TouchSensor, { activationConstraint: { delay: 300, tolerance: 8 } }),
    useSensor(KeyboardSensor, { coordinateGetter: readingOrder }),
  );
  const on = l.rotation.filter((s) => s.enabled);
  const off = l.rotation.filter((s) => !s.enabled);
  const name = (id: string) => (id === OFF ? "Off" : screenTitle(l, catalog, id));
  const index = (id: string) => l.rotation.findIndex((s) => s.screen === id);

  const onEnd = (e: DragEndEvent) => {
    dragEnded();
    const from = String(e.active.id);
    const to = e.over ? String(e.over.id) : null;
    if (!to || to === from) return;
    const wasOn = l.rotation.find((s) => s.screen === from)?.enabled;
    if (to === OFF) {
      if (wasOn) onChange(patchSlot(l, from, { enabled: false }), from);
      return;
    }
    // Onto a tile in the loop: on, at its place. Onto a tile in Off: off, beside it.
    const toOn = !!l.rotation.find((s) => s.screen === to)?.enabled;
    let next = moveSlot(l, index(from), index(to));
    if (wasOn !== toOn) next = patchSlot(next, from, { enabled: toOn });
    onChange(next, from);
  };

  return (
    <DndContext
      sensors={sensors}
      collisionDetection={landing}
      onDragStart={(e) => {
        dragStarted();
        if ((e.activatorEvent as TouchEvent).touches) navigator.vibrate?.(12);
      }}
      onDragEnd={onEnd}
      onDragCancel={() => dragEnded()}
      accessibility={{
        announcements: {
          onDragStart: ({ active }) => `Picked up ${name(String(active.id))}.`,
          onDragOver: ({ active, over }) => (over ? `${name(String(active.id))} is over ${name(String(over.id))}.` : ""),
          onDragEnd: ({ active, over }) => (over ? `${name(String(active.id))} dropped at ${name(String(over.id))}.` : "Put back."),
          onDragCancel: ({ active }) => `${name(String(active.id))} put back.`,
        },
        screenReaderInstructions: {
          draggable: "Press Space to lift. Arrow keys move it, into Off to switch it off. Space drops, Escape puts it back.",
        },
      }}
    >
      <ol aria-label="Rotation" className="grid grid-cols-2 gap-x-2.5 gap-y-3 md:grid-cols-3 xl:grid-cols-4">
        {on.map((s, i) => (
          <Tile key={s.screen} slug={d.slug} layout={l} screen={s.screen} name={name(s.screen)} n={i + 1} dwell={s.dwell} lit={lit === s.screen} skipped={skipped.includes(s.screen)} />
        ))}
      </ol>
      <OffTray>
        {off.map((s) => (
          <Tile key={s.screen} slug={d.slug} layout={l} screen={s.screen} name={name(s.screen)} dwell={s.dwell} off small />
        ))}
        <li className="w-[calc(50%-5px)] md:w-40">
          <PlainButton
            onClick={onNew}
            className="flex w-full flex-col items-center justify-center gap-0.5 border-2 border-dashed border-ink bg-paper text-small font-black text-ink hover:bg-ink/5"
            style={{ aspectRatio: "1280 / 800" }}
          >
            <Plus />
            New screen
          </PlainButton>
        </li>
      </OffTray>
    </DndContext>
  );
}

function OffTray({ children }: { children: React.ReactNode }) {
  const drop = useDroppable({ id: OFF });
  return (
    <section
      ref={drop.setNodeRef}
      aria-labelledby="off-title"
      className={cn("grid gap-2 border-t-2 border-ink pt-2.5", drop.isOver && "outline outline-4 -outline-offset-4 outline-accent")}
    >
      <h2 id="off-title" className="text-label text-mute">
        Off
      </h2>
      <ol aria-label="Off" className="flex flex-wrap items-start gap-2.5">
        {children}
      </ol>
    </section>
  );
}

function Tile({
  slug,
  layout,
  screen,
  name,
  n,
  dwell,
  lit,
  off,
  small,
  skipped,
}: {
  slug: string;
  layout: Layout;
  screen: string;
  name: string;
  n?: number;
  dwell: number;
  lit?: boolean;
  off?: boolean;
  small?: boolean;
  skipped?: boolean;
}) {
  const drag = useDraggable({ id: screen });
  const drop = useDroppable({ id: screen });
  const t = drag.transform;
  // The click that ends a drag lands on the tile it carried; it must not open the screen.
  const endedAt = useRef(0);
  const was = useRef(false);
  useEffect(() => {
    if (was.current && !drag.isDragging) endedAt.current = Date.now();
    was.current = drag.isDragging;
  }, [drag.isDragging]);
  const navigate = useNavigate();
  const open = () => navigate(`/layouts/${encodeURIComponent(slug)}/screens/${encodeURIComponent(screen)}`, { viewTransition: true });
  return (
    <li
      ref={drop.setNodeRef}
      data-screen={screen}
      className={cn(
        "relative min-w-0",
        small && "w-[calc(50%-5px)] md:w-40",
        lit && "outline outline-[3px] outline-offset-2 outline-accent",
        drop.isOver && !drag.isDragging && "outline outline-4 outline-offset-2 outline-ink",
        drag.isDragging && "z-bar",
      )}
      style={t ? { transform: `translate3d(${Math.round(t.x)}px, ${Math.round(t.y)}px, 0)` } : undefined}
    >
      <PlainButton
        ref={drag.setNodeRef}
        {...drag.listeners}
        {...drag.attributes}
        aria-label={`${name}, ${off ? "off" : `${n} in the loop, ${dwell} seconds`}${skipped ? ", nothing to show yet, so walls skip it" : ""}. Open it, or hold to move`}
        aria-roledescription="sortable"
        aria-pressed={undefined}
        className="grid w-full touch-manipulation gap-1"
        onClick={() => {
          // The click that ends a drag lands on the tile it carried; it does not open the screen.
          if (drag.isDragging || dragBusy() || Date.now() - endedAt.current < 500) return;
          open();
        }}
      >
        <span className="relative block">
          <Thumb slug={slug} layout={layout} screen={screen} alt="" off={off} />
          {n !== undefined && (
            <span className={cn("absolute left-0 top-0 px-1.5 py-0.5 text-label", lit ? "bg-yellow text-ink" : "bg-black text-white")}>{n}</span>
          )}
        </span>
        <span className="flex justify-between gap-2 text-small font-black">
          <span className={cn("min-w-0", off && "text-mute")}>{name}</span>
          {!off && <span className="font-bold">{dwell} s</span>}
        </span>
        {skipped && <span className="text-small text-mute">Nothing to show yet, so walls skip it</span>}
      </PlainButton>
    </li>
  );
}

/* ---------- what the whole layout shares ---------- */

function WholeLayout({ detail: d, catalog, onChange }: { detail: LayoutDetail; catalog: Catalog; onChange: (l: Layout) => void }) {
  const l = d.layout;
  const [picking, setPicking] = useState(false);
  const anchor = useRef<HTMLButtonElement>(null);
  const home: Place | null = l.home ?? null;
  const prompt = placePrompt(home);
  return (
    <div className="grid gap-6 border-t-2 border-ink pt-4 md:grid-cols-2 md:gap-x-10">
      <Section title="Theme" id="theme">
        <Segmented label="Theme" stretch value={l.theme} onChange={(t) => onChange({ ...l, theme: t })} options={THEMES} />
      </Section>
      <Section title="Place" id="place">
        {prompt && (
          <p role="status" className="bg-yellow px-3 py-2 text-body font-bold text-ink">
            {prompt}
          </p>
        )}
        <PlainButton
          ref={anchor}
          aria-haspopup="dialog"
          aria-label={`Place: ${home?.name ?? l.zones.home.split("/").pop()!.replace(/_/g, " ")}. Change`}
          onClick={() => setPicking(true)}
          className="flex min-h-[56px] w-full items-center gap-3 border-2 border-ink bg-paper px-2 py-2 hover:bg-ink/5"
        >
          <MapDot place={home} />
          <span className="grid min-w-0 flex-1">
            <span className="text-body font-black">{home?.name ?? l.zones.home.split("/").pop()!.replace(/_/g, " ")}</span>
            <span className="text-small text-mute">
              {home ? `${placeLine(home)}, ${localTime(home.zone)} there now` : `${localTime(l.zones.home)} there now`}. Its clock, sun, weather and prayers
            </span>
          </span>
        </PlainButton>
        <PlacePicker
          open={picking}
          onClose={() => setPicking(false)}
          anchor={anchor}
          title="The layout's place"
          home={l.zones.home}
          chosen={home ? [home] : []}
          onPick={(p) => {
            setPicking(false);
            if (p) onChange(withHome(l, p));
          }}
        />
      </Section>
      <Section title="Temperature" id="temperature">
        <Segmented
          label="Temperature"
          stretch
          value={l.formats.temperature}
          onChange={(v) => onChange({ ...l, formats: { ...l.formats, temperature: v } })}
          options={[
            { value: "c", label: "°C" },
            { value: "f", label: "°F" },
          ]}
        />
      </Section>
      <Section title="Wind" id="wind">
        <Segmented
          label="Wind"
          stretch
          value={l.units.wind}
          onChange={(v) => onChange({ ...l, units: { ...l.units, wind: v } })}
          options={[
            { value: "kmh", label: "km/h" },
            { value: "mph", label: "mph" },
          ]}
        />
      </Section>
      <Section title="Rain" id="rain">
        <Segmented
          label="Rain"
          stretch
          value={l.units.rain}
          onChange={(v) => onChange({ ...l, units: { ...l.units, rain: v } })}
          options={[
            { value: "mm", label: "mm" },
            { value: "in", label: "in" },
          ]}
        />
      </Section>
      <DateAndTime layout={l} catalog={catalog} onChange={onChange} />
      <YourCalendar layout={l} catalog={catalog} onChange={onChange} />
    </div>
  );
}

/* ---------- a new screen ---------- */

function TemplateShape({ catalog, id }: { catalog: Catalog; id: string }) {
  const t = catalog.templates.find((x) => x.id === id);
  return (
    <svg viewBox="0 0 1280 800" aria-hidden className="block w-full bg-black">
      <rect x="0" y="0" width="1280" height="72" fill="rgb(var(--black))" />
      {t?.regions.map((r) => (
        <rect key={r.id} x={r.x} y={r.y} width={r.w} height={r.h} fill="rgb(var(--paper))" stroke="rgb(var(--accent))" strokeWidth="10" />
      ))}
    </svg>
  );
}

const NEW_TEMPLATES = ["hero", "hero-3", "grid-2x2"];

function NewScreenSheet({ open, onClose, detail: d, catalog }: { open: boolean; onClose: () => void; detail: LayoutDetail; catalog: Catalog }) {
  const [template, setTemplate] = useState("hero-3");
  const [name, setName] = useState("");
  const [err, setErr] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const apply = useApply(d.slug);
  const navigate = useNavigate();
  useEffect(() => {
    if (open) {
      setName("");
      setErr(null);
    }
  }, [open]);
  const shown = catalog.templates.filter((t) => NEW_TEMPLATES.includes(t.id) || !catalog.screens.some((s) => s.template === t.id));
  const tooLong = [...name].length > MAX_SCREEN_NAME;
  const create = async () => {
    setBusy(true);
    try {
      const { layout, id } = addCustomScreen(d.layout, catalog, template, name.trim());
      const r = await apply(d, layout, `New screen ${name.trim()}`);
      if (r.ok) {
        // In the sheet's own place: closing it first is a step back, which would take this one back.
        navigate(`/layouts/${encodeURIComponent(d.slug)}/screens/${encodeURIComponent(id)}`, { viewTransition: true, replace: true });
      } else setErr(r.message);
    } catch (e) {
      setErr(errorMessage(e));
    } finally {
      setBusy(false);
    }
  };
  return (
    <Sheet
      open={open}
      onClose={onClose}
      closeOnBack={false}
      title="New screen"
      dirty={!!name}
      onSubmit={() => void create()}
      footer={
        <Button type="submit" className="w-full" disabled={!name.trim() || tooLong || busy}>
          Make it
        </Button>
      }
    >
      <div className="grid gap-4">
        <div role="group" aria-label="Shape" className="grid grid-cols-3 gap-2">
          {shown.map((t) => (
            <PlainButton
              key={t.id}
              aria-pressed={template === t.id}
              onClick={() => setTemplate(t.id)}
              className={cn("grid gap-1 border-2 p-1.5 text-small font-bold", template === t.id ? "border-ink bg-yellow text-ink" : "border-ink bg-paper hover:bg-ink/5")}
            >
              <TemplateShape catalog={catalog} id={t.id} />
              {t.name}
            </PlainButton>
          ))}
        </div>
        <TextField
          label="Name"
          placeholder="Kitchen"
          value={name}
          maxLength={MAX_SCREEN_NAME}
          autoCapitalize="words"
          enterKeyHint="done"
          onChange={(e) => setName(e.target.value)}
          hint={`Its tab on the wall, up to ${MAX_SCREEN_NAME} letters. Every part starts with a widget that fits; change them on the next page.`}
          error={tooLong ? "Too long" : err}
        />
      </div>
    </Sheet>
  );
}

/* ---------- play the loop ---------- */

const SPEED = 4;

function PlaySheet({ open, onClose, detail: d, catalog }: { open: boolean; onClose: () => void; detail: LayoutDetail; catalog: Catalog }) {
  const on = d.layout.rotation.filter((s) => s.enabled);
  const [i, setI] = useState(0);
  const [prev, setPrev] = useState<number | null>(null);
  useEffect(() => {
    if (!open || on.length === 0) return;
    const t = setTimeout(() => {
      setPrev(i);
      setI((x) => (x + 1) % on.length);
    }, ((on[i % on.length]?.dwell ?? 14) * 1000) / SPEED);
    return () => clearTimeout(t);
  }, [open, i, on]);
  useEffect(() => {
    if (open) {
      setI(0);
      setPrev(null);
    }
  }, [open]);
  const cur = on[i % Math.max(1, on.length)];
  const was = prev !== null ? on[prev] : undefined;
  return (
    <Sheet open={open} onClose={onClose} closeOnBack={false} title="Play, four times as fast">
      {cur ? (
        <div className="grid gap-3">
          <div className="relative w-full overflow-hidden bg-black" style={{ aspectRatio: "1280 / 800" }}>
            {was && (
              <span key={`was-${prev}-${i}`} className="v-slide-out absolute inset-0">
                <Thumb slug={d.slug} layout={d.layout} screen={was.screen} alt="" />
              </span>
            )}
            <span key={`cur-${i}`} className={cn("absolute inset-0", was && "v-slide-in")}>
              <Thumb slug={d.slug} layout={d.layout} screen={cur.screen} alt={`${screenTitle(d.layout, catalog, cur.screen)}, playing`} />
            </span>
          </div>
          <p className="text-body font-black" aria-live="polite">
            {screenTitle(d.layout, catalog, cur.screen)}, {cur.dwell} s on the wall
          </p>
          <ol aria-label="Loop" className="flex flex-wrap gap-1.5">
            {on.map((s, k) => (
              <li key={s.screen} className={cn("px-2 py-1 text-label", k === i % on.length ? "bg-yellow text-ink" : "bg-black text-white")}>
                {screenTitle(d.layout, catalog, s.screen)}
              </li>
            ))}
          </ol>
        </div>
      ) : (
        <p className="text-body">No screen is on. Switch one on first.</p>
      )}
    </Sheet>
  );
}

/* ---------- the bar's sheets ---------- */

function RenameSheet({ open, onClose, detail }: { open: boolean; onClose: () => void; detail: LayoutDetail }) {
  const [name, setName] = useState(detail.name);
  const [err, setErr] = useState<string | null>(null);
  const toast = useToast();
  useEffect(() => {
    if (open) {
      setName(detail.name);
      setErr(null);
    }
  }, [open, detail.name]);
  const save = useMutation({
    mutationFn: () => api.renameLayout(detail.slug, name.trim()),
    onSuccess: (l) => {
      void invalidateLayouts();
      toast.show(`Renamed to ${l.name}. Its link stays the same.`);
      onClose();
    },
    onError: (e) => setErr(errorMessage(e)),
  });
  return (
    <Sheet
      open={open}
      onClose={onClose}
      closeOnBack={false}
      title="Rename layout"
      dirty={name !== detail.name}
      onSubmit={() => save.mutate()}
      footer={
        <Button type="submit" className="w-full" disabled={!name.trim() || name === detail.name || save.isPending}>
          Apply
        </Button>
      }
    >
      <TextField label="Name" value={name} onChange={(e) => setName(e.target.value)} error={err} />
    </Sheet>
  );
}

export function NameSheet({
  open,
  onClose,
  title,
  hint,
  placeholder,
  run,
  action = "Save",
}: {
  open: boolean;
  onClose: () => void;
  title: string;
  hint: string;
  placeholder: string;
  run: (name: string) => Promise<void>;
  action?: string;
}) {
  const [name, setName] = useState("");
  const [err, setErr] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    if (open) {
      setName("");
      setErr(null);
    }
  }, [open]);
  const go = async () => {
    setBusy(true);
    try {
      await run(name.trim());
      onClose();
    } catch (e) {
      setErr(errorMessage(e));
    } finally {
      setBusy(false);
    }
  };
  return (
    <Sheet
      open={open}
      onClose={onClose}
      closeOnBack={false}
      title={title}
      dirty={!!name}
      onSubmit={() => void go()}
      footer={
        <Button type="submit" className="w-full" disabled={!name.trim() || busy}>
          {action}
        </Button>
      }
    >
      <div className="grid gap-3">
        <p className="text-body">{hint}</p>
        <TextField label="Name" placeholder={placeholder} value={name} onChange={(e) => setName(e.target.value)} error={err} />
      </div>
    </Sheet>
  );
}

function ApplyTemplateSheet({ open, onClose, detail }: { open: boolean; onClose: () => void; detail: LayoutDetail }) {
  const templates = useTemplates();
  const [pick, setPick] = useState<string | null>(null);
  const toast = useToast();
  const undo = useUndo();
  const confirm = useConfirm();
  useEffect(() => {
    if (open) setPick(null);
  }, [open]);
  const go = async () => {
    const t = templates.data?.find((x) => String(x.id) === pick);
    if (!t) return;
    const ok = await confirm({
      title: `Apply ${t.name} to ${detail.name}?`,
      body: `It replaces the whole layout${detail.walls.length ? ` on ${plural(detail.walls.length, "wall")}` : ""}. The change is a new version, so Undo and History can bring this one back.`,
      confirmLabel: "Apply template",
    });
    if (!ok) return;
    try {
      const ans = await api.applyTemplate(t.id, detail.slug);
      void invalidateLayouts();
      onClose();
      toast.show(appliedWords(ans.appliedTo), "ok", {
        action: { label: "Undo", onClick: () => void undo(detail.slug, { before: ans.rev - 1, made: ans.rev }) },
      });
    } catch (e) {
      toast.show(errorMessage(e), "error");
    }
  };
  return (
    <Sheet
      open={open}
      onClose={onClose}
      closeOnBack={false}
      title="Apply a template"
      footer={
        <Button className="w-full" disabled={!pick} onClick={() => void go()}>
          Apply
        </Button>
      }
    >
      <Select
        label="Template"
        value={pick}
        onChange={setPick}
        options={(templates.data ?? []).map((t) => ({ id: String(t.id), label: t.name, hint: t.builtin ? "Built in" : undefined }))}
      />
    </Sheet>
  );
}
