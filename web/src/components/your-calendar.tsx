/**
 * Your calendar (spec 2026-11-12-vesper-your-calendar; decisions D31 to D33): the layout's daily
 * rhythm, how its prayer times are worked out and which holidays it shows. Every control applies
 * at once with Undo (D9) through the layout page's `onChange`. No typing: segmented choices,
 * lists, switches, and a country picker with search.
 */
import { useQuery } from "@tanstack/react-query";
import { useRef, useState } from "react";
import { api } from "../api";
import type { Calendar, CalendarCatalog, Catalog, Layout } from "../api/types";
import {
  autoWords,
  calendarOf,
  closureWords,
  closuresMissing,
  countryName,
  hijriOn,
  holidayCountries,
  placeCountry,
  widgetName,
  withCalendar,
} from "../lib/calendar";
import { Plus } from "./icons";
import { CountryPicker } from "./options/country-picker";
import { ChipButton } from "./ui/chip";
import { Section } from "./ui/page";
import { Segmented } from "./ui/segmented";
import { Select } from "./ui/select";
import { SortableChips } from "./ui/sortable-chips";
import { Toggle } from "./ui/toggle";

const RHYTHMS = [
  { value: "prayer" as const, label: "Prayer times" },
  { value: "sun" as const, label: "Sun times" },
  { value: "off" as const, label: "Off" },
];

const RHYTHM_WORDS: Record<Calendar["rhythm"], string> = {
  prayer: "NOW's card and SKY show the five prayers.",
  sun: "NOW's card and SKY show sunrise, golden hour, sunset and the daylight left.",
  off: "NOW's card and SKY show something else instead.",
};

const HIGH_LATITUDE = [
  { id: "auto", label: "Auto", hint: "From 48 degrees" },
  { id: "middle", label: "Middle of the night" },
  { id: "seventh", label: "One seventh of the night" },
  { id: "angle", label: "Angle based" },
];

export function YourCalendar({ layout: l, catalog, onChange }: { layout: Layout; catalog: Catalog; onChange: (l: Layout) => void }) {
  const cal = catalog.calendar;
  const c = calendarOf(l);
  const set = (f: (c: Calendar) => Calendar) => onChange(withCalendar(l, f));
  return (
    <Section title="Your calendar" id="calendar" className="md:col-span-2">
      <div className="grid gap-6 md:grid-cols-2 md:gap-x-10">
        <div className="grid content-start gap-4">
          <div className="grid gap-1.5">
            <span className="text-small font-bold text-ink">Daily rhythm</span>
            <Segmented
              label="Daily rhythm"
              stretch
              value={c.rhythm}
              onChange={(rhythm) => set((x) => ({ ...x, rhythm }))}
              options={RHYTHMS}
            />
            <p className="text-small text-mute">{RHYTHM_WORDS[c.rhythm]}</p>
          </div>
          {c.rhythm === "off" && cal && <Instead l={l} catalog={catalog} cal={cal} set={set} />}
          {c.rhythm === "prayer" && cal && <Prayer l={l} cal={cal} c={c} set={set} />}
          <Toggle
            label="Hijri date"
            hint={c.hijri === null ? "Under the date, with prayer times" : "Under the date"}
            on={hijriOn(c)}
            onChange={(on) => set((x) => ({ ...x, hijri: on }))}
          />
        </div>
        <Holidays l={l} cal={cal} c={c} set={set} />
      </div>
    </Section>
  );
}

function Instead({
  l,
  catalog,
  cal,
  set,
}: {
  l: Layout;
  catalog: Catalog;
  cal: CalendarCatalog;
  set: (f: (c: Calendar) => Calendar) => void;
}) {
  const c = calendarOf(l);
  return (
    <div className="grid gap-3 sm:grid-cols-2">
      {(["now", "sky"] as const).map((on) => (
        <Select
          key={on}
          label={on === "now" ? "On NOW, instead" : "On SKY, instead"}
          value={c.instead[on]}
          onChange={(kind) => set((x) => ({ ...x, instead: { ...x.instead, [on]: kind } }))}
          options={cal.instead[on].map((k) => ({ id: k, label: widgetName(catalog, k) }))}
        />
      ))}
    </div>
  );
}

function Prayer({ l, cal, c, set }: { l: Layout; cal: CalendarCatalog; c: Calendar; set: (f: (c: Calendar) => Calendar) => void }) {
  const methods = [
    { id: "auto", label: autoWords(l, cal) },
    ...cal.methods.map((m) => ({ id: String(m.id), label: m.name })),
  ];
  return (
    <div className="grid gap-4">
      <Select
        label="Method"
        value={c.prayer.method === null ? "auto" : String(c.prayer.method)}
        onChange={(id) => set((x) => ({ ...x, prayer: { ...x.prayer, method: id === "auto" ? null : Number(id) } }))}
        options={methods}
      />
      <div className="grid gap-1.5">
        <span className="text-small font-bold text-ink">Asr</span>
        <Segmented
          label="Asr"
          stretch
          value={c.prayer.school}
          onChange={(school) => set((x) => ({ ...x, prayer: { ...x.prayer, school } }))}
          options={[
            { value: "standard", label: "Standard" },
            { value: "hanafi", label: "Hanafi" },
          ]}
        />
      </div>
      <div className="grid gap-1.5">
        <Select
          label="High latitude"
          value={c.prayer.highLatitude}
          onChange={(id) => set((x) => ({ ...x, prayer: { ...x.prayer, highLatitude: id as Calendar["prayer"]["highLatitude"] } }))}
          options={HIGH_LATITUDE}
        />
        <p className="text-small text-mute">Where dawn and night prayers can fall at no time in summer.</p>
      </div>
    </div>
  );
}

function Holidays({
  l,
  cal,
  c,
  set,
}: {
  l: Layout;
  cal: CalendarCatalog | undefined;
  c: Calendar;
  set: (f: (c: Calendar) => Calendar) => void;
}) {
  const [picking, setPicking] = useState(false);
  const anchor = useRef<HTMLButtonElement>(null);
  const own = placeCountry(l, cal);
  const list = holidayCountries(l, cal);
  // Whether the hub has each country's public holidays (one read, cached).
  const all = useQuery({ queryKey: ["search-country", ""], queryFn: () => api.searchCountry(""), staleTime: 3_600_000 });
  const uncovered = list.filter((code) => all.data?.find((x) => x.code === code)?.publicHolidays === false);
  const max = cal?.maxCountries ?? 6;
  const put = (countries: string[] | null) => set((x) => ({ ...x, holidays: { ...x.holidays, countries } }));
  const name = (code: string) => `${countryName(cal, code)}${code === own ? ", your place" : ""}`;
  const year = new Date().getFullYear() + 1;
  const missing = cal ? closuresMissing(cal, year) : [];
  return (
    <div className="grid content-start gap-4">
      <div className="grid gap-2">
        <h3 className="text-small font-bold text-ink">Holidays for</h3>
        {list.length > 0 ? (
          <SortableChips
            label="Holiday countries"
            items={list.map((code) => ({ id: code, label: name(code) }))}
            onMove={(from, to) => {
              const next = [...list];
              const [x] = next.splice(from, 1);
              next.splice(to, 0, x!);
              put(next);
            }}
            onRemove={(code) => put(list.filter((x) => x !== code))}
          />
        ) : (
          <p className="text-small text-mute">No country: no public holidays.</p>
        )}
        {uncovered.map((code) => (
          <p key={code} className="text-small font-bold text-hot">
            No public holiday list for {countryName(cal, code)}. Its Islamic and Christian days still show.
          </p>
        ))}
        <div className="flex flex-wrap gap-2">
          <ChipButton ref={anchor} disabled={list.length >= max} onClick={() => setPicking(true)} aria-haspopup="dialog">
            <Plus className="h-4 w-4" />
            Add a country
          </ChipButton>
          {c.holidays.countries !== null && own && (
            <ChipButton onClick={() => put(null)}>Back to {countryName(cal, own)}</ChipButton>
          )}
        </div>
        <CountryPicker
          open={picking}
          onClose={() => setPicking(false)}
          anchor={anchor}
          chosen={list}
          onPick={(code) => {
            setPicking(false);
            if (!list.includes(code) && list.length < max) put([...list, code]);
          }}
        />
      </div>
      <div className="grid gap-3">
        <Toggle
          label="Public holidays"
          hint="Each country's own, from Nager.Date"
          on={c.holidays.public}
          onChange={(on) => set((x) => ({ ...x, holidays: { ...x.holidays, public: on } }))}
        />
        <Toggle
          label="Islamic days"
          hint="Ramadan, both Eids, the new year, the Mawlid. Expected dates: the moon can move them a day"
          on={c.holidays.islamic}
          onChange={(on) => set((x) => ({ ...x, holidays: { ...x.holidays, islamic: on } }))}
        />
        <Toggle
          label="Christian days"
          hint="Christmas, Coptic Christmas, Easter and Orthodox Easter"
          on={c.holidays.christian}
          onChange={(on) => set((x) => ({ ...x, holidays: { ...x.holidays, christian: on } }))}
        />
        <Toggle
          label="Market closures"
          hint={
            cal
              ? `Closed today on the boards. ${closureWords(cal)}${missing.length ? `; ${missing.join(" and ")} has not published ${year} yet` : ""}`
              : "Closed today on the boards"
          }
          on={c.holidays.markets}
          onChange={(on) => set((x) => ({ ...x, holidays: { ...x.holidays, markets: on } }))}
        />
      </div>
    </div>
  );
}
