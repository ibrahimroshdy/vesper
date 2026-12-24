/**
 * Settings' About: Vesper's licence, the hub's notices, and where the screen's readings come from.
 * The licence and the notices are the hub's own pages (/licence.txt, /notices.txt), never the
 * panel's routes, so they open in a new tab and the service worker leaves them alone.
 */
import { file } from "../lib/where";
import { List, Row } from "./ui/list";

/** Where the screen's numbers and pictures come from, said once on Settings. */
export const SOURCES: { name: string; what: string }[] = [
  { name: "Open-Meteo", what: "The weather, and place search, with location data based on GeoNames" },
  { name: "Aladhan", what: "Prayer times and Hijri dates" },
  { name: "Nager.Date", what: "Public holidays" },
  { name: "Yahoo Finance", what: "Market prices, from an unofficial endpoint" },
  { name: "Natural Earth", what: "The world map's coastlines" },
  { name: "The IANA tz database", what: "Time zones and their countries" },
  { name: "Unicode CLDR", what: "The Windows time zone names in calendar feeds" },
];

const link = "press inline-flex min-h-[44px] items-center font-bold underline underline-offset-4";

export function About() {
  return (
    <div className="grid gap-2.5">
      <p className="text-body">Free software under AGPL-3.0-only, with no warranty.</p>
      <p className="flex flex-wrap gap-x-5 text-body">
        <a className={link} href={file("licence.txt")} target="_blank" rel="noreferrer">
          The licence
        </a>
        <a className={link} href={file("notices.txt")} target="_blank" rel="noreferrer">
          Notices and third-party licences
        </a>
      </p>
      <List label="Data sources">
        {SOURCES.map((s) => (
          <Row key={s.name} title={s.name} subtitle={s.what} />
        ))}
      </List>
    </div>
  );
}
