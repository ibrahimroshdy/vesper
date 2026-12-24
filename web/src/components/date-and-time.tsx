/**
 * Date and time on the layout page (spec "Date and time and the top bar"; decision D34): every
 * format chosen by example, never by a pattern. The date's cards are the hub's presets written
 * for today; the weekday and the year change the current one; the time's cards are the clocks,
 * with the hours' leading zero as a switch. Every place the screen prints a date or a time follows
 * these unless its widget sets its own. Each change applies at once with Undo (D9).
 */
import type { Catalog, Layout, WeekdayStyle } from "../api/types";
import { formatsOf, isDatePreset, isTimePreset, leadingZeroOn, withFormats } from "../lib/datetime";
import { cn } from "../lib/utils";
import { PlainButton } from "./ui/button";
import { Section } from "./ui/page";
import { Segmented } from "./ui/segmented";
import { Toggle } from "./ui/toggle";

/** The weekday choices, written for today at the layout's place ("Thu", "Thursday"). */
function weekdays(zone: string): { value: WeekdayStyle; label: string }[] {
  const day = (weekday: "short" | "long") => new Intl.DateTimeFormat("en-GB", { weekday, timeZone: zone }).format(Date.now());
  return [
    { value: "off", label: "No weekday" },
    { value: "short", label: day("short") },
    { value: "full", label: day("long") },
  ];
}

function Card({ on, onClick, children }: { on: boolean; onClick: () => void; children: string }) {
  return (
    <PlainButton
      aria-pressed={on}
      onClick={onClick}
      className={cn("min-h-[52px] border-2 border-ink px-3 py-2 text-left text-body font-black", on ? "bg-yellow text-ink" : "bg-paper hover:bg-ink/5")}
    >
      {children}
    </PlainButton>
  );
}

export function DateAndTime({ layout: l, catalog, onChange }: { layout: Layout; catalog: Catalog; onChange: (l: Layout) => void }) {
  const f = formatsOf(l);
  const dates = catalog.datePresets ?? [];
  const times = catalog.timePresets ?? [];
  return (
    <Section title="Date and time" id="date-time" className="md:col-span-2">
      <div className="grid gap-6 md:grid-cols-2 md:gap-x-10">
        <div className="grid content-start gap-3">
          <h3 className="text-small font-bold text-ink">Date</h3>
          <div role="group" aria-label="Date" className="grid gap-2 sm:grid-cols-2">
            {dates.map((p) => (
              <Card key={p.id} on={isDatePreset(f, p)} onClick={() => onChange(withFormats(l, { date: p.date, weekday: p.weekday, year: p.year }))}>
                {p.example}
              </Card>
            ))}
          </div>
          <div className="grid gap-1.5">
            <span className="text-small font-bold text-ink">Weekday</span>
            <Segmented label="Weekday" stretch value={f.weekday} onChange={(weekday) => onChange(withFormats(l, { weekday }))} options={weekdays(l.home?.zone ?? l.zones.home)} />
          </div>
          <Toggle label="Year" hint="Where the date has one" on={f.year} onChange={(year) => onChange(withFormats(l, { year }))} />
        </div>
        <div className="grid content-start gap-3">
          <h3 className="text-small font-bold text-ink">Time</h3>
          <div role="group" aria-label="Time" className="grid gap-2 sm:grid-cols-2">
            {times.map((p) => (
              <Card
                key={p.id}
                on={isTimePreset(f, p)}
                onClick={() => onChange(withFormats(l, { clock: p.clock, seconds: p.seconds, meridiem: p.meridiem }))}
              >
                {p.example}
              </Card>
            ))}
          </div>
          <Toggle
            label="Leading zero"
            hint={leadingZeroOn(f) ? "09:05, the hours always two digits" : "9:05, the hours as they are"}
            on={leadingZeroOn(f)}
            onChange={(on) => onChange(withFormats(l, { leadingZero: on === (f.clock === "24h") ? null : on }))}
          />
          <p className="text-small text-mute">
            The top bar, NOW, the city clocks, prayer and sun times, AHEAD and the boards follow these, unless a widget sets its own. The top
            bar's date has its own weekday and year (by default the short weekday and no year): set them on the Bar of any page.
          </p>
        </div>
      </div>
    </Section>
  );
}
