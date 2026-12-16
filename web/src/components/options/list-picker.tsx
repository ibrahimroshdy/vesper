/**
 * Checks, machines and calendar feeds (spec A2 `check` / `machine`, W17): the live list with a status dot each, tap to
 * pick or drop, up to the option's limit. A search past seven. Never a typed key.
 */
import { type RefObject, useEffect, useState } from "react";
import { fold } from "../../lib/places";
import { cn } from "../../lib/utils";
import { Check } from "../icons";
import { PlainButton } from "../ui/button";
import { SearchField } from "../ui/field";
import { Skeleton } from "../ui/skeleton";
import { Surface } from "../ui/surface";

import type { LiveItem } from "../../lib/live-lists";

export function ListPicker({
  open,
  onClose,
  anchor,
  title,
  items,
  loading,
  picked,
  max,
  onChange,
  what,
}: {
  open: boolean;
  onClose: () => void;
  anchor: RefObject<HTMLElement | null>;
  title: string;
  items: LiveItem[];
  loading: boolean;
  picked: string[];
  max?: number;
  onChange: (ids: string[]) => void;
  what: string;
}) {
  const [q, setQ] = useState("");
  const [why, setWhy] = useState<string | null>(null);
  useEffect(() => {
    if (open) {
      setQ("");
      setWhy(null);
    }
  }, [open]);
  const shown = items.filter((i) => !q || fold(i.name).includes(fold(q)) || fold(i.group).includes(fold(q)));
  const toggle = (id: string) => {
    if (picked.includes(id)) {
      setWhy(null);
      return onChange(picked.filter((x) => x !== id));
    }
    if (max !== undefined && picked.length >= max) return setWhy(`Up to ${max}`);
    setWhy(null);
    onChange([...picked, id]);
  };
  return (
    <Surface open={open} onClose={onClose} anchor={anchor} title={`${title} on ${what}`} width={400} wants={560} trap ownScroll fixedHeight role="dialog">
      <div className="flex min-h-0 flex-1 flex-col">
        <div className="grid shrink-0 gap-2 p-3 pb-2">
          {items.length > 7 && <SearchField label={`Search ${title.toLowerCase()}`} value={q} onChange={setQ} />}
          {why && <p className="text-small font-bold text-hot">{why}</p>}
        </div>
        <ul aria-label={title} className="min-h-0 flex-1 overflow-y-auto overscroll-contain border-t-2 border-ink px-3 pb-4">
          {loading && (
            <li className="grid gap-2 py-3">
              <Skeleton className="h-5 w-1/2" />
              <Skeleton className="h-5 w-2/3" />
            </li>
          )}
          {shown.map((i) => {
            const on = picked.includes(i.id);
            return (
              <li key={i.id} className="border-b-2 border-ink">
                <PlainButton aria-pressed={on} onClick={() => toggle(i.id)} className="flex min-h-[52px] w-full items-center gap-3 py-2 hover:bg-ink/5">
                  <span aria-hidden className={cn("h-3 w-3 shrink-0", i.up ? "bg-ok" : "bg-hot")} />
                  <span className="grid min-w-0 flex-1">
                    <span className="text-body font-bold">{i.name}</span>
                    <span className="text-small text-mute">
                      {i.group ? `${i.group}, ` : ""}
                      {i.state ?? (i.up ? "up" : "down")}
                    </span>
                  </span>
                  <span className="flex h-5 w-5 shrink-0 items-center justify-center">{on && <Check className="h-5 w-5" />}</span>
                </PlainButton>
              </li>
            );
          })}
        </ul>
      </div>
    </Surface>
  );
}
