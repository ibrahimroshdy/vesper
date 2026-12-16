/**
 * Select: pick one (D10, in Vesper's look). Label above; the trigger shows the value in
 * full. Search past seven options; the chosen row has a check mark, never coloured text. On a
 * phone a bottom sheet with 52 px rows; from 768 px a panel pinned to the trigger.
 *
 * Keyboard: Enter, Space or an arrow on the trigger opens it. Arrows, Home, End and the page
 * keys move, Enter picks, Escape closes, Tab leaves; with no search box, letters jump.
 */
import { type KeyboardEvent, useEffect, useId, useMemo, useRef, useState } from "react";
import {
  filterOptions,
  moveHighlight,
  noMatchText,
  type SelectOption,
  typeaheadIndex,
  wantsSearch,
} from "../../lib/select";
import { tapActivate } from "../../lib/tapActivate";
import { useIsPhone } from "../../lib/useBreakpoint";
import { cn } from "../../lib/utils";
import { Check, ChevronDown, Search } from "../icons";
import { inputClass } from "./field";
import { Surface } from "./surface";

export type { SelectOption } from "../../lib/select";

export function Swatch({ colour }: { colour: string }) {
  return <span aria-hidden className="inline-block h-5 w-5 shrink-0 border-2 border-ink" style={{ background: colour }} />;
}

export function Select({
  options,
  value,
  onChange,
  label,
  placeholder = "Choose",
  hideLabel,
  error,
  disabled,
  className,
}: {
  options: SelectOption[];
  value: string | null;
  onChange: (id: string) => void;
  /** Above the field, and the sheet's title. */
  label: string;
  placeholder?: string;
  hideLabel?: boolean;
  error?: string | null;
  disabled?: boolean;
  className?: string;
}) {
  const [open, setOpen] = useState(false);
  const trigger = useRef<HTMLButtonElement>(null);
  const labelId = useId();
  const selected = options.find((o) => o.id === value) ?? null;

  const onKey = (e: KeyboardEvent) => {
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      setOpen(true);
    }
  };

  return (
    <div className={cn("grid min-w-0 gap-1.5", className)}>
      <span id={labelId} className={cn("text-small font-bold text-ink", hideLabel && "sr-only")}>
        {label}
      </span>
      <button
        ref={trigger}
        type="button"
        disabled={disabled}
        aria-haspopup="listbox"
        aria-expanded={open}
        aria-labelledby={`${labelId} ${labelId}-v`}
        onClick={() => setOpen((o) => !o)}
        onKeyDown={onKey}
        className={cn(inputClass, "press flex items-center gap-2.5 text-left font-bold disabled:opacity-40", error && "border-hot")}
      >
        {selected?.swatch && <Swatch colour={selected.swatch} />}
        <span id={`${labelId}-v`} className={cn("min-w-0 flex-1", !selected && "font-normal text-mute")}>
          {selected ? selected.label : placeholder}
        </span>
        <ChevronDown className={cn("h-5 w-5 shrink-0 transition-transform duration-small", open && "rotate-180")} />
      </button>
      {error && <p className="text-small font-bold text-hot">{error}</p>}
      <Surface open={open} onClose={() => setOpen(false)} anchor={trigger} title={label} minWidth={288} ownScroll role="none" fixedHeight={wantsSearch(options.length)}>
        <OptionList
          options={options}
          value={value}
          label={label}
          onPick={(id) => {
            onChange(id);
            setOpen(false);
          }}
          onLeave={() => setOpen(false)}
        />
      </Surface>
    </div>
  );
}

export function OptionList({
  options,
  value,
  label,
  onPick,
  onLeave,
}: {
  options: SelectOption[];
  value: string | null;
  label: string;
  onPick: (id: string) => void;
  onLeave?: () => void;
}) {
  const phone = useIsPhone();
  const [query, setQuery] = useState("");
  const listId = useId();
  const input = useRef<HTMLInputElement>(null);
  const list = useRef<HTMLUListElement>(null);
  const typed = useRef({ text: "", at: 0 });
  const search = wantsSearch(options.length);
  const { shown, hidden } = useMemo(() => filterOptions(options, query), [options, query]);
  const [hi, setHi] = useState(() => Math.max(0, shown.findIndex((o) => o.id === value)));
  const at = hi < shown.length ? hi : 0;

  useEffect(() => {
    if (search && !phone) input.current?.focus();
    else if (!phone) list.current?.focus();
  }, [search, phone]);
  useEffect(() => {
    list.current?.querySelector('[aria-selected="true"]')?.scrollIntoView({ block: "center" });
  }, []);
  useEffect(() => {
    list.current?.querySelector('[data-hi="true"]')?.scrollIntoView({ block: "nearest" });
  }, [at]);

  const onKey = (e: KeyboardEvent) => {
    if (["ArrowDown", "ArrowUp", "Home", "End", "PageDown", "PageUp"].includes(e.key)) {
      if ((e.key === "Home" || e.key === "End") && search && query) return;
      e.preventDefault();
      setHi((h) => moveHighlight(h, e.key, shown.length));
    } else if (e.key === "Enter" || (e.key === " " && !search)) {
      const o = shown[at];
      if (o) {
        e.preventDefault();
        onPick(o.id);
      }
    } else if (e.key === "Tab") {
      onLeave?.();
    } else if (!search && e.key.length === 1 && !e.metaKey && !e.ctrlKey && !e.altKey) {
      const now = Date.now();
      const text = (now - typed.current.at < 600 ? typed.current.text : "") + e.key;
      typed.current = { text, at: now };
      setHi((h) => typeaheadIndex(shown.map((o) => o.label), text, h));
    }
  };

  const rowId = (i: number) => `${listId}-${i}`;
  return (
    <div onKeyDown={onKey} className="flex min-h-0 flex-1 flex-col">
      {search && (
        <div className="relative m-2 flex shrink-0 items-center">
          <Search className="pointer-events-none absolute left-3 h-5 w-5 text-mute" />
          <input
            ref={input}
            value={query}
            role="combobox"
            aria-expanded="true"
            aria-controls={listId}
            aria-autocomplete="list"
            aria-activedescendant={shown.length ? rowId(at) : undefined}
            aria-label={`Search ${label.toLowerCase()}`}
            placeholder={`Search ${label.toLowerCase()}`}
            autoComplete="off"
            spellCheck={false}
            onChange={(e) => {
              setQuery(e.target.value);
              setHi(0);
            }}
            className={cn(inputClass, "pl-10")}
          />
        </div>
      )}
      <ul
        ref={list}
        id={listId}
        role="listbox"
        aria-label={label}
        tabIndex={search ? -1 : 0}
        aria-activedescendant={!search && shown.length ? rowId(at) : undefined}
        className={cn("min-h-0 flex-1 overflow-y-auto overscroll-contain py-1 outline-none", !phone && "max-h-[320px]")}
      >
        {shown.length === 0 && (
          <li role="presentation" className="px-4 py-5 text-body text-mute">
            {noMatchText(query)}
          </li>
        )}
        {shown.map((o, i) => {
          const sel = o.id === value;
          return (
            <li
              key={o.id}
              id={rowId(i)}
              role="option"
              aria-selected={sel}
              data-hi={i === at}
              onPointerMove={(e) => {
                if (e.pointerType === "mouse" && i !== at) setHi(i);
              }}
              onClick={() => onPick(o.id)}
              {...tapActivate(() => onPick(o.id))}
              className={cn(
                "flex cursor-pointer items-center gap-3 px-4 text-body text-ink",
                phone ? "min-h-[52px]" : "min-h-[44px]",
                i === at && !phone && "bg-ink/10",
              )}
            >
              {o.swatch && <Swatch colour={o.swatch} />}
              <span className="min-w-0 flex-1">{o.label}</span>
              {o.hint && <span className="shrink-0 text-small text-mute">{o.hint}</span>}
              <span className="flex h-5 w-5 shrink-0 items-center justify-center">{sel && <Check className="h-5 w-5" />}</span>
            </li>
          );
        })}
        {hidden > 0 && (
          <li role="presentation" className="px-4 py-3 text-small text-mute">
            Type to reach {hidden} more
          </li>
        )}
      </ul>
    </div>
  );
}
