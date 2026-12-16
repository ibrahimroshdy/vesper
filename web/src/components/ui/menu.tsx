/**
 * Menu: actions (D10). On the one surface every picker shares; a bottom sheet with
 * 52 px rows on a phone. A destructive item comes last, after a separator, in the hot colour.
 * Arrows, Home and End move and wrap, Enter or Space runs, Escape and Tab close.
 */
import { type KeyboardEvent, type ReactNode, type Ref, useEffect, useMemo, useRef, useState } from "react";
import { Link } from "react-router-dom";
import { type MenuEntry, type MenuItemBase, nextItem, normalizeMenu } from "../../lib/menu";
import { tapActivate } from "../../lib/tapActivate";
import { useIsPhone } from "../../lib/useBreakpoint";
import { cn } from "../../lib/utils";
import { More } from "../icons";
import { IconButton } from "./button";
import { Surface } from "./surface";

export interface MenuItem extends MenuItemBase {
  to?: string;
  onSelect?: () => void;
}

export function Menu({
  label,
  items,
  trigger,
  onBar,
}: {
  /** Accessible name, and the sheet's title. */
  label: string;
  items: MenuEntry<MenuItem>[];
  /** The default is a "More" glyph button. */
  trigger?: (p: { ref: Ref<HTMLButtonElement>; onClick: () => void; "aria-expanded": boolean }) => ReactNode;
  onBar?: boolean;
}) {
  const [open, setOpen] = useState(false);
  const anchor = useRef<HTMLButtonElement>(null);
  const props = { ref: anchor, onClick: () => setOpen((o) => !o), "aria-expanded": open };
  return (
    <>
      {trigger ? (
        trigger(props)
      ) : (
        <IconButton {...props} label={label} onBar={onBar} aria-haspopup="menu">
          <More />
        </IconButton>
      )}
      <Surface open={open} onClose={() => setOpen(false)} anchor={anchor} title={label} align="end" width={240} role="none">
        <MenuList label={label} items={items} onDone={() => setOpen(false)} />
      </Surface>
    </>
  );
}

function MenuList({ label, items, onDone }: { label: string; items: MenuEntry<MenuItem>[]; onDone: () => void }) {
  const phone = useIsPhone();
  const entries = useMemo(() => normalizeMenu(items), [items]);
  const real = entries.filter((e): e is MenuItem => e !== "separator");
  const [hi, setHi] = useState(() => (phone ? -1 : nextItem(real.map((r) => !!r.disabled), -1, "ArrowDown")));
  const box = useRef<HTMLUListElement>(null);

  useEffect(() => {
    if (!phone) box.current?.focus();
  }, [phone]);
  useEffect(() => {
    box.current?.querySelectorAll<HTMLElement>("[role=menuitem]")[hi]?.focus();
  }, [hi]);

  const run = (it: MenuItem) => {
    if (it.disabled) return;
    onDone();
    it.onSelect?.();
  };
  const onKey = (e: KeyboardEvent) => {
    if (["ArrowDown", "ArrowUp", "Home", "End"].includes(e.key)) {
      e.preventDefault();
      setHi((h) => nextItem(real.map((r) => !!r.disabled), h, e.key));
    } else if (e.key === "Tab") onDone();
  };

  let i = -1;
  return (
    <ul ref={box} role="menu" aria-label={label} tabIndex={-1} onKeyDown={onKey} className="py-1 outline-none">
      {entries.map((e, k) => {
        if (e === "separator") return <li key={`s${k}`} role="separator" className="my-1 border-t-2 border-ink/20" />;
        i += 1;
        const cls = cn(
          "press flex w-full items-center px-4 text-left text-body font-bold focus:bg-ink/10 focus:outline-none",
          phone ? "min-h-[52px]" : "min-h-[44px]",
          e.danger ? "text-hot" : "text-ink",
          e.disabled && "opacity-40",
        );
        return (
          <li key={e.id} role="none">
            {e.to ? (
              <Link role="menuitem" to={e.to} className={cls} onClick={onDone}>
                {e.label}
              </Link>
            ) : (
              <button
                type="button"
                role="menuitem"
                aria-disabled={e.disabled || undefined}
                className={cls}
                onClick={() => run(e)}
                {...tapActivate(() => run(e))}
              >
                {e.label}
              </button>
            )}
          </li>
        );
      })}
    </ul>
  );
}
