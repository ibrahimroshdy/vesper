/**
 * Chips: the panel's tap targets for values (spec B1.3, no typing). A `Chip` is a toggle: on is
 * the act yellow, off a dashed ink outline with quiet text (the Widget mockup). A `ChipButton`
 * does one thing (a preset, a recent place). Both are 44 px to a thumb and wrap their words.
 */
import { forwardRef, type ButtonHTMLAttributes, type ReactNode } from "react";
import { cn } from "../../lib/utils";

export const Chip = forwardRef<
  HTMLButtonElement,
  Omit<ButtonHTMLAttributes<HTMLButtonElement>, "onChange"> & {
    on: boolean;
    onChange: (on: boolean) => void;
    icon?: ReactNode;
    /** A tile in a grid (the Widget sheet's SHOW) rather than a chip in a row. */
    tile?: boolean;
  }
>(({ on, onChange, icon, tile, className, children, ...rest }, ref) => (
  <button
    ref={ref}
    type="button"
    aria-pressed={on}
    onClick={() => onChange(!on)}
    className={cn(
      "press flex min-h-[44px] items-center gap-2.5 border-2 px-3 text-left font-bold disabled:opacity-40",
      tile ? "min-h-[52px] text-body" : "text-small",
      on ? "border-ink bg-yellow text-ink" : "border-dashed border-ink bg-paper text-mute",
      className,
    )}
    {...rest}
  >
    {icon && <span className="flex h-5 w-5 shrink-0 items-center justify-center">{icon}</span>}
    <span className="min-w-0">{children}</span>
  </button>
));
Chip.displayName = "Chip";

export const ChipButton = forwardRef<
  HTMLButtonElement,
  ButtonHTMLAttributes<HTMLButtonElement> & { current?: boolean; dark?: boolean }
>(({ current, dark, className, children, type = "button", ...rest }, ref) => (
  <button
    ref={ref}
    type={type}
    aria-pressed={current}
    className={cn(
      "press inline-flex min-h-[44px] items-center gap-2 border-2 px-3.5 text-small font-bold disabled:opacity-40 md:min-h-[40px]",
      dark ? "border-black bg-black text-white" : current ? "border-ink bg-yellow text-ink" : "border-ink bg-paper text-ink hover:bg-ink/5",
      className,
    )}
    {...rest}
  >
    {children}
  </button>
));
ChipButton.displayName = "ChipButton";
