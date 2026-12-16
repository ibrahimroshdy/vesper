/**
 * The symbol picker (spec B2 "Pickers", A2 `symbol`; the Symbol mockup): the board on top as
 * chips you hold to move, a search, the curated groups as chips, and the markets with their last
 * reading and its time. Tap + to add, the check to take one off; a board says "Board is full".
 * A full-height sheet on a phone, a popover from 768 px. Never a raw ticker to type.
 */
import { useQuery } from "@tanstack/react-query";
import { type RefObject, useEffect, useState } from "react";
import { api } from "../../api";
import { SYMBOL_GROUPS, type SymbolGroup } from "../../api/types";
import { addToBoard, quoteWords } from "../../lib/board";
import { moveIn } from "../../lib/layout-edit";
import { useDebounced } from "../../lib/useDebounced";
import { cn } from "../../lib/utils";
import { Check, Plus } from "../icons";
import { PlainButton } from "../ui/button";
import { ChipButton } from "../ui/chip";
import { SearchField } from "../ui/field";
import { SortableChips } from "../ui/sortable-chips";
import { Surface } from "../ui/surface";

export const GROUP_WORDS: Record<SymbolGroup, string> = {
  us: "US",
  egypt: "Egypt",
  currency: "Currency",
  metals: "Metals",
  energy: "Energy",
};

export function SymbolPicker({
  open,
  onClose,
  anchor,
  title,
  board,
  max = 8,
  single,
  names,
  onBoard,
  onRefuse,
}: {
  open: boolean;
  onClose: () => void;
  anchor: RefObject<HTMLElement | null>;
  title: string;
  board: string[];
  max?: number;
  /** One symbol: a tap picks it and closes. */
  single?: boolean;
  names?: (s: string) => string;
  onBoard: (list: string[]) => void;
  onRefuse?: (why: string) => void;
}) {
  const [q, setQ] = useState("");
  const [group, setGroup] = useState<SymbolGroup | null>(null);
  const [why, setWhy] = useState<string | null>(null);
  const words = useDebounced(q.trim(), 120);
  useEffect(() => {
    if (open) {
      setQ("");
      setWhy(null);
    }
  }, [open]);
  const found = useQuery({
    queryKey: ["symbols", words, group ?? ""],
    queryFn: () => api.searchSymbol(words, group ?? undefined),
    enabled: open,
    staleTime: 60_000,
  });
  const name = (s: string) => names?.(s) ?? found.data?.find((x) => x.symbol === s)?.name ?? s;

  const add = (s: string) => {
    if (single) return onBoard([s]);
    const r = addToBoard(board, s, max);
    if ("error" in r) {
      setWhy(r.error);
      onRefuse?.(r.error);
    } else {
      setWhy(null);
      onBoard(r.list);
    }
  };

  return (
    <Surface open={open} onClose={onClose} anchor={anchor} title={title} width={440} wants={600} trap ownScroll fixedHeight role="dialog">
      <div className="flex min-h-0 flex-1 flex-col">
        <div className="grid shrink-0 gap-2.5 p-3 pb-2">
          {!single && (
            <>
              <p className="text-small font-bold text-mute">
                {board.length} of {max} places used{board.length > 1 ? ". Hold a chip to move it" : ""}
              </p>
              {board.length > 0 && (
                <SortableChips
                  label={title}
                  items={board.map((s) => ({ id: s, label: name(s) }))}
                  onMove={(a, b) => onBoard(moveIn(board, a, b))}
                  onRemove={(id) => onBoard(board.filter((x) => x !== id))}
                />
              )}
              {why && <p className="text-small font-bold text-hot">{why}</p>}
            </>
          )}
          <SearchField label="Search markets" placeholder="Search a market, a currency, a metal" value={q} onChange={setQ} />
          <div role="group" aria-label="Groups" className="flex flex-wrap gap-1.5">
            <ChipButton current={group === null} onClick={() => setGroup(null)}>
              All
            </ChipButton>
            {SYMBOL_GROUPS.map((g) => (
              <ChipButton key={g} current={group === g} onClick={() => setGroup(g)}>
                {GROUP_WORDS[g]}
              </ChipButton>
            ))}
          </div>
        </div>
        <ul aria-label="Markets" className="min-h-0 flex-1 overflow-y-auto overscroll-contain border-t-2 border-ink px-3 pb-4">
          {(found.data ?? []).map((s) => {
            const on = board.includes(s.symbol);
            return (
              <li key={s.symbol} className="flex min-h-[60px] items-center gap-3 border-b-2 border-ink py-2">
                <span className="grid min-w-0 flex-1">
                  <span className="text-body font-black">{s.name}</span>
                  <span className="text-small text-mute">
                    {s.kind}, {s.exchange}, {quoteWords(s.quote)}
                    {s.quote ? `, ${s.quote.source}` : ""}
                  </span>
                </span>
                <PlainButton
                  aria-label={on ? (single ? `${s.name}, chosen` : `On the board, take ${s.name} off`) : single ? `Pick ${s.name}` : `Add ${s.name}`}
                  aria-pressed={on}
                  onClick={() => (on && !single ? onBoard(board.filter((x) => x !== s.symbol)) : add(s.symbol))}
                  className={cn("flex h-11 w-11 shrink-0 items-center justify-center border-2 border-ink", on ? "bg-black text-accent" : "bg-paper text-ink hover:bg-ink/5")}
                >
                  {on ? <Check /> : <Plus />}
                </PlainButton>
              </li>
            );
          })}
          {found.data && found.data.length === 0 && <li className="py-4 text-body text-mute">No market by that name.</li>}
        </ul>
      </div>
    </Surface>
  );
}
