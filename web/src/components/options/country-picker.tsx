/**
 * The country picker (your calendar's holidays): every country by name, searched as you type,
 * each saying whether the hub has its public holidays. The place picker's pattern (D19): a
 * full-height sheet on a phone that rides the keyboard, a popover pinned to its button from
 * 768 px. Never a typed code.
 */
import { useQuery } from "@tanstack/react-query";
import { type RefObject, useEffect, useState } from "react";
import { api } from "../../api";
import { matchParts } from "../../lib/places";
import { useDebounced } from "../../lib/useDebounced";
import { Check } from "../icons";
import { PlainButton } from "../ui/button";
import { SearchField } from "../ui/field";
import { Surface } from "../ui/surface";

export function CountryPicker({
  open,
  onClose,
  anchor,
  chosen,
  onPick,
}: {
  open: boolean;
  onClose: () => void;
  anchor: RefObject<HTMLElement | null>;
  chosen: string[];
  onPick: (code: string) => void;
}) {
  const [q, setQ] = useState("");
  const words = useDebounced(q.trim(), 120);
  useEffect(() => {
    if (open) setQ("");
  }, [open]);
  const found = useQuery({
    queryKey: ["search-country", words],
    queryFn: () => api.searchCountry(words),
    enabled: open,
    staleTime: 3_600_000,
  });
  const hits = found.data ?? [];
  return (
    <Surface open={open} onClose={onClose} anchor={anchor} title="Add a country" width={420} wants={560} trap ownScroll fixedHeight role="dialog">
      <div className="flex min-h-0 flex-1 flex-col">
        <div className="shrink-0 p-3 pb-2">
          <SearchField label="Search a country" value={q} onChange={setQ} autoFocus />
        </div>
        <ul aria-label="Countries" className="min-h-0 flex-1 overflow-y-auto overscroll-contain border-t-2 border-ink px-3 pb-4">
          {hits.map((c) => {
            const on = chosen.includes(c.code);
            return (
              <li key={c.code} className="border-b-2 border-ink">
                <PlainButton aria-pressed={on} disabled={on} onClick={() => onPick(c.code)} className="flex min-h-[56px] w-full items-center gap-3 py-2 hover:bg-ink/5">
                  <span className="grid min-w-0 flex-1">
                    <span className="text-body font-black">
                      {matchParts(c.name, words).map((part, i) =>
                        part.hit ? (
                          <mark key={i} className="bg-yellow text-ink">
                            {part.text}
                          </mark>
                        ) : (
                          <span key={i}>{part.text}</span>
                        ),
                      )}
                    </span>
                    {c.publicHolidays === false && <span className="text-small text-mute">No public holiday list</span>}
                  </span>
                  {on && <Check className="h-5 w-5 shrink-0" />}
                </PlainButton>
              </li>
            );
          })}
          {!found.isPending && hits.length === 0 && <li className="py-4 text-body text-mute">No country by that name.</li>}
        </ul>
      </div>
    </Surface>
  );
}
