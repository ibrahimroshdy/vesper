/**
 * The place picker (spec B2 "Pickers", A2 `place`; the Place mockup). Search a city from two
 * letters, with the matched letters marked, its region and country, and its time against home;
 * before typing, the recent places and the ones on your screens, as chips. A full-height sheet on a
 * phone that rides the keyboard; a popover pinned to the field from 768 px. Never a zone id.
 * Under the results, the geocoder's credit: Open-Meteo, with location data based on GeoNames
 * (Open-Meteo's attribution asks for a link next to its data).
 */
import { useQuery } from "@tanstack/react-query";
import { type RefObject, useEffect, useState } from "react";
import { api } from "../../api";
import type { Place } from "../../api/types";
import { matchParts, offsetWords, placeKey, placeLine, readRecent, rememberPlace } from "../../lib/places";
import { useDebounced } from "../../lib/useDebounced";
import { cn } from "../../lib/utils";
import { Check } from "../icons";
import { PlainButton } from "../ui/button";
import { ChipButton } from "../ui/chip";
import { SearchField } from "../ui/field";
import { Surface } from "../ui/surface";
import { useScreenPlaces } from "./screen-places";
import { MapDot } from "./option-control";

export function PlacePicker({
  open,
  onClose,
  anchor,
  title,
  home,
  chosen,
  onPick,
  sameAsLayout,
  multi,
}: {
  open: boolean;
  onClose: () => void;
  anchor: RefObject<HTMLElement | null>;
  title: string;
  /** The home zone the offsets are said against. */
  home: string;
  chosen: Place[];
  /** `null`: back to the layout's place. */
  onPick: (p: Place | null) => void;
  sameAsLayout?: { on: boolean; label: string };
  multi?: boolean;
}) {
  const [q, setQ] = useState("");
  const [recent, setRecent] = useState<Place[]>([]);
  const words = useDebounced(q.trim(), 120);
  const screens = useScreenPlaces(open);
  useEffect(() => {
    if (open) {
      setQ("");
      setRecent(readRecent());
    }
  }, [open]);
  const found = useQuery({
    queryKey: ["search-place", words],
    queryFn: () => api.searchPlace(words),
    enabled: open && words.length >= 2,
    staleTime: 300_000,
  });
  const isChosen = (p: Place) => chosen.some((c) => placeKey(c) === placeKey(p));
  const pick = (p: Place) => {
    rememberPlace(p);
    setRecent(readRecent());
    onPick(p);
  };
  const hits = words.length >= 2 ? (found.data ?? []) : [];

  return (
    <Surface open={open} onClose={onClose} anchor={anchor} title={title} width={420} wants={560} trap ownScroll fixedHeight role="dialog">
      <div className="flex min-h-0 flex-1 flex-col">
        <div className="shrink-0 p-3 pb-2">
          <SearchField label="Search a city" value={q} onChange={setQ} autoFocus />
        </div>
        <div className="min-h-0 flex-1 overflow-y-auto overscroll-contain px-3 pb-4">
          {sameAsLayout && (
            <div className="pb-3">
              <ChipButton current={sameAsLayout.on} onClick={() => onPick(null)}>
                {sameAsLayout.label}
              </ChipButton>
            </div>
          )}
          {words.length >= 2 ? (
            <ul aria-label="Cities" className="border-t-2 border-ink">
              {hits.map((p) => (
                <li key={placeKey(p)} className="border-b-2 border-ink">
                  <PlainButton onClick={() => pick(p)} className="flex min-h-[64px] w-full items-center gap-3 py-2 hover:bg-ink/5" aria-pressed={isChosen(p)}>
                    <MapDot place={p} />
                    <span className="grid min-w-0 flex-1">
                      <span className="text-body font-black">
                        {matchParts(p.name, words).map((part, i) =>
                          part.hit ? (
                            <mark key={i} className="bg-yellow text-ink">
                              {part.text}
                            </mark>
                          ) : (
                            <span key={i}>{part.text}</span>
                          ),
                        )}
                      </span>
                      <span className="text-small text-mute">{placeLine(p)}</span>
                    </span>
                    <span className="shrink-0 text-right text-small font-bold">{offsetWords(p.zone, home)}</span>
                    {isChosen(p) && <Check className="h-5 w-5 shrink-0" />}
                  </PlainButton>
                </li>
              ))}
              {!found.isPending && hits.length === 0 && <li className="py-4 text-body text-mute">No city by that name.</li>}
            </ul>
          ) : (
            <div className="grid gap-4">
              {q.trim().length === 1 && <p className="text-small text-mute">One more letter.</p>}
              <Chips title="Recent" places={recent} onPick={pick} isChosen={isChosen} />
              <Chips title="On your screens" places={screens.filter((p) => !recent.some((r) => placeKey(r) === placeKey(p)))} onPick={pick} isChosen={isChosen} />
            </div>
          )}
          {multi && <p className="pt-3 text-small text-mute">Tap a city to add it. Done when you are.</p>}
          {words.length >= 2 && (
            <p className="pt-3 text-small text-mute">
              Places from{" "}
              <a className="font-bold underline underline-offset-4" href="https://open-meteo.com/" target="_blank" rel="noreferrer">
                Open-Meteo
              </a>
              , location data based on GeoNames.
            </p>
          )}
        </div>
      </div>
    </Surface>
  );
}

function Chips({ title, places, onPick, isChosen }: { title: string; places: Place[]; onPick: (p: Place) => void; isChosen: (p: Place) => boolean }) {
  if (places.length === 0) return null;
  return (
    <section className="grid gap-2">
      <h3 className="text-label">{title}</h3>
      <div className="flex flex-wrap gap-2">
        {places.map((p) => (
          <ChipButton key={placeKey(p)} current={isChosen(p)} onClick={() => onPick(p)} className={cn("font-bold")}>
            {p.name}
          </ChipButton>
        ))}
      </div>
    </section>
  );
}
