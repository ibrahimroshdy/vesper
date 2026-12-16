/**
 * The editor, drawn from the catalog's option schema (plan C3) and nothing else: one control per
 * option type, chosen by `type`. No screen or widget is named here. Nothing is typed but a
 * `text` option (names); everything else is a tap (spec B1.3, A2):
 *
 *   toggle      a switch
 *   choice      segmented up to four choices, else a list in a sheet (phone) or a popover
 *   multi       tiles with icons, on or off, within min and max
 *   count       a stepper with preset chips
 *   poster      swatches, only the posters the widget clears in this region
 *   place       a city: the place picker (search, recents, on your walls)
 *   places      cities as chips you hold to move, "Add a city" opens the picker
 *   symbol      a market: the symbol picker
 *   symbols     the board as chips you hold to move, "Add" opens the picker
 *   checks      every check, or some, from the live list with status dots
 *   machines    the first few, or some, from the live list
 *   feeds       every calendar feed, or some, from the live list
 *   prayers     the five prayers as chips
 *   dateFormat  cards showing today in each format
 *   text        a name, 16 px, with its limit
 *
 * An option that inherits (`inherit`) offers "Same as layout" first; picking it unsets the value.
 * A value that breaks a rule is said at the field in three words or fewer, and not applied.
 */
import { useQuery } from "@tanstack/react-query";
import { type ReactNode, useId, useRef, useState } from "react";
import { api } from "../../api";
import type { Catalog, Layout, OptionSpec, Place, Poster, Size, WidgetDef } from "../../api/types";
import { PRAYERS } from "../../api/types";
import { localTime, mapDot, placeLine } from "../../lib/places";
import { moveIn } from "../../lib/layout-edit";
import { cn } from "../../lib/utils";
import { checkOption, placeName, placeNames, zoneCity } from "../../lib/widgets";
import { checksFrom, feedsFrom, machinesFrom } from "../../lib/live-lists";
import { quoteWords } from "../../lib/board";
import { ChevronRight, Plus } from "../icons";
import { PlainButton } from "../ui/button";
import { Chip, ChipButton } from "../ui/chip";
import { TextField } from "../ui/field";
import { Segmented } from "../ui/segmented";
import { Select } from "../ui/select";
import { SortableChips } from "../ui/sortable-chips";
import { Stepper } from "../ui/stepper";
import { Swatches } from "../ui/swatches";
import { Toggle } from "../ui/toggle";
import { WidgetIcon } from "../widget-icons";
import { ListPicker } from "./list-picker";
import { PlacePicker } from "./place-picker";
import { SymbolPicker } from "./symbol-picker";

export const SAME_AS_LAYOUT = "Same as layout";
const INHERIT = "__layout";

export interface OptionContext {
  layout: Layout;
  catalog: Catalog;
  screen: string;
  screenName: string;
  size: Size;
  def: WidgetDef;
  colour: (p: Poster) => string;
  symbolName: (s: string) => string;
}

export interface OptionControlProps {
  o: OptionSpec;
  /** The value in force: its own, its default, or the layout's. */
  value: unknown;
  /** The value comes from the layout ("Same as layout"). */
  inherited: boolean;
  /** `null` unsets the option. */
  onChange: (v: unknown) => void;
  /** The option is being worked on (its affected regions light up on the picture). */
  onFocus?: () => void;
  ctx: OptionContext;
}

/** Each control under its one or two word label, with its message at the field. */
function Field({ label, error, children, id }: { label: string; error?: string | null; children: ReactNode; id?: string }) {
  return (
    <div role="group" aria-labelledby={id} className="grid gap-2">
      <span id={id} className="text-label text-ink">
        {label}
      </span>
      {children}
      {error && <p className="text-small font-bold text-hot">{error}</p>}
    </div>
  );
}

export function OptionControl(props: OptionControlProps) {
  const { o } = props;
  const [error, setError] = useState<string | null>(null);
  const labelId = useId();
  /** Check before applying (spec B3: validation inline before Apply). */
  const set = (v: unknown) => {
    const e = checkOption(o, v);
    setError(e);
    if (!e) props.onChange(v);
  };
  const p = { ...props, set, setError };
  const body = (() => {
    switch (o.type) {
      case "toggle":
        return <Toggle label={o.label} on={props.value === true} onChange={(v) => set(v)} />;
      case "choice":
        return <ChoiceControl {...p} />;
      case "multi":
        return <MultiControl {...p} />;
      case "count":
        return (
          <Stepper
            label={o.label}
            value={Number(props.value)}
            min={o.min ?? 0}
            max={o.max ?? 100}
            step={o.step ?? 1}
            presets={o.presets}
            onChange={set}
          />
        );
      case "poster":
        return (
          <Swatches
            label={o.label}
            value={(props.value as Poster | null) ?? null}
            options={props.ctx.def.fits[props.ctx.size] ?? []}
            colour={props.ctx.colour}
            onChange={(v) => set(v)}
          />
        );
      case "place":
        return <PlaceControl {...p} />;
      case "places":
        return <PlacesControl {...p} />;
      case "symbol":
        return <SymbolControl {...p} />;
      case "symbols":
        return <SymbolsControl {...p} />;
      case "checks":
      case "machines":
      case "feeds":
        return <LiveListControl {...p} />;
      case "prayers":
        return <PrayersControl {...p} />;
      case "dateFormat":
        return <DateFormatControl {...p} />;
      case "text":
        return (
          <TextField
            label={o.label}
            value={String(props.value ?? "")}
            maxLength={o.maxLen}
            autoCapitalize="sentences"
            autoCorrect="on"
            enterKeyHint="done"
            onChange={(e) => set(e.target.value)}
            hint={o.maxLen ? `Up to ${o.maxLen} letters` : undefined}
          />
        );
    }
  })();
  // A switch and a text field carry their own label.
  if (o.type === "toggle" || o.type === "text")
    return (
      <div onFocusCapture={props.onFocus} onPointerDownCapture={props.onFocus} data-option={o.key}>
        {body}
        {error && <p className="text-small font-bold text-hot">{error}</p>}
      </div>
    );
  return (
    <div onFocusCapture={props.onFocus} onPointerDownCapture={props.onFocus} data-option={o.key}>
      <Field label={o.label} error={error} id={labelId}>
        {body}
      </Field>
    </div>
  );
}

type Inner = OptionControlProps & { set: (v: unknown) => void; setError: (e: string | null) => void };

/* ---------- choice ---------- */

function ChoiceControl({ o, value, inherited, set }: Inner) {
  const chosen = inherited ? INHERIT : String(value);
  const inheritedLabel = o.choices?.find((c) => c.id === value)?.label;
  const all = [
    ...(o.inherit ? [{ id: INHERIT, label: SAME_AS_LAYOUT, example: inheritedLabel }] : []),
    ...(o.choices ?? []),
  ];
  const pick = (id: string) => set(id === INHERIT ? null : id);
  if (all.length <= 4)
    return (
      <div className="grid gap-1.5">
        <Segmented label={o.label} stretch value={chosen} onChange={pick} options={all.map((c) => ({ value: c.id, label: c.label }))} />
        {o.inherit && inherited && inheritedLabel && <p className="text-small text-mute">The layout says {inheritedLabel}.</p>}
      </div>
    );
  return (
    <Select
      label={o.label}
      hideLabel
      value={chosen}
      onChange={pick}
      options={all.map((c) => ({ id: c.id, label: c.label, hint: "example" in c ? c.example : undefined }))}
      placeholder={`Pick ${o.label.toLowerCase()}`}
    />
  );
}

/* ---------- multi ---------- */

function MultiControl({ o, value, set }: Inner) {
  const now = (value as string[] | null) ?? [];
  return (
    <div className="grid grid-cols-2 gap-2">
      {(o.choices ?? []).map((c) => {
        const on = now.includes(c.id);
        return (
          <Chip
            key={c.id}
            tile
            on={on}
            icon={<WidgetIcon id={c.icon} />}
            onChange={(next) => set(next ? (o.choices ?? []).map((x) => x.id).filter((id) => id === c.id || now.includes(id)) : now.filter((x) => x !== c.id))}
          >
            {c.label}
          </Chip>
        );
      })}
    </div>
  );
}

/* ---------- prayers ---------- */

const PRAYER_WORDS: Record<string, string> = { fajr: "Fajr", dhuhr: "Dhuhr", asr: "Asr", maghrib: "Maghrib", isha: "Isha" };

function PrayersControl({ value, set }: Inner) {
  const now = (value as string[] | null) ?? [];
  return (
    <div className="flex flex-wrap gap-2">
      {PRAYERS.map((id) => (
        <Chip key={id} on={now.includes(id)} onChange={(on) => set(on ? PRAYERS.filter((p) => p === id || now.includes(p)) : now.filter((x) => x !== id))}>
          {PRAYER_WORDS[id]}
        </Chip>
      ))}
    </div>
  );
}

/* ---------- date format ---------- */

function DateFormatControl({ o, value, inherited, set, ctx }: Inner) {
  const cards = [
    ...(o.inherit ? [{ id: INHERIT, top: SAME_AS_LAYOUT, example: ctx.catalog.dateFormats.find((f) => f.id === value)?.example ?? "" }] : []),
    ...ctx.catalog.dateFormats.map((f) => ({ id: f.id as string, top: "", example: f.example })),
  ];
  const chosen = inherited ? INHERIT : String(value);
  return (
    <div className="grid gap-2 sm:grid-cols-2">
      {cards.map((c) => (
        <PlainButton
          key={c.id}
          aria-pressed={chosen === c.id}
          onClick={() => set(c.id === INHERIT ? null : c.id)}
          className={cn("grid min-h-[56px] content-center gap-0.5 border-2 border-ink px-3 py-2", chosen === c.id ? "bg-yellow text-ink" : "bg-paper text-ink hover:bg-ink/5")}
        >
          {c.top && <span className="text-label">{c.top}</span>}
          <span className="text-body font-black">{c.example}</span>
        </PlainButton>
      ))}
    </div>
  );
}

/* ---------- place, places ---------- */

export function MapDot({ place, className }: { place: Pick<Place, "lat" | "lon"> | null; className?: string }) {
  const d = place ? mapDot(place.lat, place.lon) : null;
  return (
    <span aria-hidden className={cn("relative block h-10 w-10 shrink-0 border-2 border-ink bg-sky", className)}>
      {/* The equator, so the dot reads as north or south. */}
      <span className="absolute inset-x-0 top-1/2 h-px bg-ink/40" />
      {d && <span className="absolute h-2 w-2 -translate-x-1/2 -translate-y-1/2 bg-ink" style={{ left: `${d.x}%`, top: `${d.y}%` }} />}
    </span>
  );
}

/**
 * A place of the widget's own (the map's home, decisions D26). One that inherits says "Same as
 * layout: Cairo" until a city is picked, and can go back to it. The layout's place (weather and
 * prayers, W1) is not a widget option: it is set on the layout page.
 */
function PlaceControl({ o, value, inherited, set, ctx }: Inner) {
  const [open, setOpen] = useState(false);
  const anchor = useRef<HTMLButtonElement>(null);
  const place = value && typeof value === "object" ? (value as Place) : null;
  // A place that is the widget's own and may be none (the top bar's second clock): Off.
  const off = !o.inherit && !place;
  const name = off ? "Off" : placeName(value, ctx.layout);
  return (
    <div className="grid gap-2">
      <PlainButton
        ref={anchor}
        aria-haspopup="dialog"
        aria-label={`${o.label}: ${inherited ? `${SAME_AS_LAYOUT}, ${name}` : name}. Change`}
        onClick={() => setOpen(true)}
        className="flex min-h-[56px] w-full items-center gap-3 border-2 border-ink bg-paper px-2 py-2 hover:bg-ink/5"
      >
        <MapDot place={off ? null : (place ?? ctx.layout.home)} />
        <span className="grid min-w-0 flex-1">
          <span className="text-body font-black">{inherited ? `${SAME_AS_LAYOUT}: ${name}` : name}</span>
          {place && <span className="text-small text-mute">{`${placeLine(place)}, ${localTime(place.zone)}`}</span>}
        </span>
        <ChevronRight className="h-5 w-5 shrink-0" />
      </PlainButton>
      {o.inherit && !inherited && (
        <div>
          <ChipButton onClick={() => set(null)}>Back to the layout's place</ChipButton>
        </div>
      )}
      {!o.inherit && place && (
        <div>
          <ChipButton onClick={() => set(null)}>Off</ChipButton>
        </div>
      )}
      <PlacePicker
        open={open}
        onClose={() => setOpen(false)}
        anchor={anchor}
        title={o.label}
        home={ctx.layout.home?.zone ?? ctx.layout.zones.home}
        chosen={place ? [place] : !off && ctx.layout.home ? [ctx.layout.home] : []}
        onPick={(p) => {
          setOpen(false);
          if (p) set(p);
        }}
      />
    </div>
  );
}

/** An inherited zone list as places: each zone's city, found by place search, kept when its zone matches. */
async function placesForZones(zones: string[]): Promise<Place[]> {
  const out: Place[] = [];
  for (const z of zones) {
    const hit = (await api.searchPlace(zoneCity(z)).catch(() => [] as Place[])).find((p) => p.zone === z);
    if (hit) out.push(hit);
  }
  return out;
}

function PlacesControl({ o, value, inherited, set, setError, ctx }: Inner) {
  const [open, setOpen] = useState(false);
  const anchor = useRef<HTMLButtonElement>(null);
  const own = inherited ? null : ((value as Place[] | null) ?? []);
  const names = placeNames(value);
  /** The list to edit: its own, or the layout's zones turned into places the first time. */
  const start = async (): Promise<Place[]> => own ?? (await placesForZones((value as string[] | null) ?? []));
  const change = async (f: (l: Place[]) => Place[]) => set(f(await start()));
  return (
    <div className="grid gap-2">
      {o.inherit && (
        <div>
          <Chip on={inherited} onChange={(on) => (on ? set(null) : void change((l) => l))}>
            {SAME_AS_LAYOUT}
          </Chip>
        </div>
      )}
      {own ? (
        own.length ? (
          <SortableChips
            label={o.label}
            items={own.map((p, i) => ({ id: `${i}:${p.name}:${p.zone}`, label: p.name }))}
            onMove={(a, b) => set(moveIn(own, a, b))}
            onRemove={(id) => set(own.filter((_, i) => `${i}:${own[i]!.name}:${own[i]!.zone}` !== id))}
          />
        ) : (
          <p className="text-body text-mute">No cities yet.</p>
        )
      ) : (
        <p className="text-body font-bold">{names.join(", ") || "None"}</p>
      )}
      <div className="flex flex-wrap items-center gap-2">
        <ChipButton ref={anchor} onClick={() => setOpen(true)} disabled={!!own && o.max !== undefined && own.length >= o.max}>
          <Plus className="h-4 w-4" /> Add a city
        </ChipButton>
        {o.max !== undefined && <span className="text-small text-mute">Up to {o.max}</span>}
      </div>
      <PlacePicker
        open={open}
        onClose={() => setOpen(false)}
        anchor={anchor}
        title={o.label}
        home={ctx.layout.home?.zone ?? ctx.layout.zones.home}
        chosen={own ?? []}
        onPick={(p) =>
          p &&
          void change((l) => {
            if (l.some((x) => x.zone === p.zone && x.name === p.name)) {
              setError("Already chosen");
              return l;
            }
            if (o.max !== undefined && l.length >= o.max) {
              setError(`Up to ${o.max}`);
              return l;
            }
            return [...l, p];
          })
        }
        multi
      />
    </div>
  );
}

/* ---------- symbol, symbols ---------- */

function SymbolControl({ o, value, set, ctx }: Inner) {
  const [open, setOpen] = useState(false);
  const anchor = useRef<HTMLButtonElement>(null);
  const s = String(value ?? "");
  const hit = useQuery({ queryKey: ["symbols", s, ""], queryFn: () => api.searchSymbol(s), enabled: !!s, staleTime: 60_000 });
  const q = hit.data?.find((x) => x.symbol === s);
  return (
    <>
      <PlainButton
        ref={anchor}
        aria-haspopup="dialog"
        aria-label={`${o.label}: ${ctx.symbolName(s)}. Change`}
        onClick={() => setOpen(true)}
        className="flex min-h-[56px] w-full items-center gap-3 border-2 border-ink bg-paper px-3 py-2 hover:bg-ink/5"
      >
        <span className="grid min-w-0 flex-1">
          <span className="text-body font-black">{ctx.symbolName(s)}</span>
          <span className="text-small text-mute">{q ? `${q.kind}, ${quoteWords(q.quote)}` : " "}</span>
        </span>
        <ChevronRight className="h-5 w-5 shrink-0" />
      </PlainButton>
      <SymbolPicker
        open={open}
        onClose={() => setOpen(false)}
        anchor={anchor}
        title={o.label}
        board={[s]}
        single
        onBoard={(l) => {
          set(l[l.length - 1] ?? s);
          setOpen(false);
        }}
      />
    </>
  );
}

function SymbolsControl({ o, value, set, setError, ctx }: Inner) {
  const [open, setOpen] = useState(false);
  const anchor = useRef<HTMLButtonElement>(null);
  const board = (value as string[] | null) ?? [];
  const max = o.max ?? 8;
  return (
    <div className="grid gap-2">
      {board.length ? (
        <SortableChips
          label={`${ctx.screenName} board`}
          items={board.map((s) => ({ id: s, label: ctx.symbolName(s) }))}
          onMove={(a, b) => set(moveIn(board, a, b))}
          onRemove={(id) => set(board.filter((x) => x !== id))}
        />
      ) : (
        <p className="text-body text-mute">The board is empty.</p>
      )}
      <div className="flex flex-wrap items-center gap-2">
        <ChipButton ref={anchor} onClick={() => setOpen(true)}>
          <Plus className="h-4 w-4" /> Add a market
        </ChipButton>
        <span className="text-small text-mute">
          {board.length} of {max} places used. Hold a chip to move it.
        </span>
      </div>
      <SymbolPicker
        open={open}
        onClose={() => setOpen(false)}
        anchor={anchor}
        title={`${ctx.screenName} board`}
        board={board}
        max={max}
        names={ctx.symbolName}
        onBoard={(l) => set(l)}
        onRefuse={setError}
      />
    </div>
  );
}

/* ---------- checks, machines, feeds ---------- */

const LIVE_WORDS = {
  checks: { unset: () => "Every check", pick: "Pick checks", none: "The hub has not reported its checks yet." },
  machines: { unset: (max?: number) => `The first ${max ?? 3}`, pick: "Pick machines", none: "The hub has not reported its machines yet." },
  feeds: { unset: () => "Every feed", pick: "Pick feeds", none: "The hub has no calendars yet. Add one in Settings." },
} as const;

function LiveListControl({ o, value, set, ctx }: Inner) {
  const [open, setOpen] = useState(false);
  const anchor = useRef<HTMLButtonElement>(null);
  const kind = o.type === "machines" ? "machines" : o.type === "feeds" ? "feeds" : "checks";
  const words = LIVE_WORDS[kind];
  const picked = (value as string[] | null) ?? null;
  // From the wall's own widgets route: the hub has no search for checks, machines or feeds yet.
  const widgets = useQuery({ queryKey: ["widgets"], queryFn: () => api.widgets(), staleTime: 30_000 });
  const read = kind === "machines" ? machinesFrom : kind === "feeds" ? feedsFrom : checksFrom;
  const all = { data: widgets.data ? read(widgets.data) : undefined, isPending: widgets.isPending };
  const nameOf = (id: string) => all.data?.find((x) => x.id === id)?.name ?? id;
  const unset = words.unset(o.max);
  return (
    <div className="grid gap-2">
      <div>
        <Chip on={picked === null} onChange={(on) => set(on ? null : (all.data ?? []).slice(0, o.max ?? 99).map((x) => x.id))}>
          {unset}
        </Chip>
      </div>
      {picked && picked.length > 0 && (
        <SortableChips
          label={o.label}
          items={picked.map((id) => ({ id, label: nameOf(id) }))}
          onMove={(a, b) => set(moveIn(picked, a, b))}
          onRemove={(id) => set(picked.filter((x) => x !== id))}
        />
      )}
      <div className="flex flex-wrap items-center gap-2">
        <ChipButton ref={anchor} onClick={() => setOpen(true)}>
          <Plus className="h-4 w-4" /> {words.pick}
        </ChipButton>
        {o.max !== undefined && <span className="text-small text-mute">Up to {o.max}</span>}
      </div>
      {all.data && all.data.length === 0 && (
        <p className="text-small text-mute">{words.none}</p>
      )}
      <ListPicker
        open={open}
        onClose={() => setOpen(false)}
        anchor={anchor}
        title={o.label}
        items={all.data ?? []}
        loading={all.isPending}
        picked={picked ?? []}
        max={o.max}
        onChange={(l) => set(l)}
        what={ctx.screenName}
      />
    </div>
  );
}
