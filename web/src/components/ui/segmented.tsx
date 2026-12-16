/**
 * Segmented: a small, fixed choice. An ink outline holding the choices; the chosen one is a
 * yellow block (the act colour). Wraps on a narrow phone rather than cutting a word.
 */
import { cn } from "../../lib/utils";

export function Segmented<T extends string>({
  options,
  value,
  onChange,
  label,
  stretch,
  className,
}: {
  options: { value: T; label: string }[];
  value: T;
  onChange: (v: T) => void;
  /** The group's accessible name. */
  label: string;
  /** Fill the row with equal shares on a phone. */
  stretch?: boolean;
  className?: string;
}) {
  return (
    <div
      role="group"
      aria-label={label}
      className={cn(
        "flex max-w-full flex-wrap border-2 border-ink",
        stretch ? "w-full md:inline-flex md:w-auto" : "inline-flex",
        className,
      )}
    >
      {options.map((o) => {
        const on = o.value === value;
        return (
          <button
            key={o.value}
            type="button"
            aria-pressed={on}
            onClick={() => onChange(o.value)}
            className={cn(
              "press min-h-[40px] px-3 text-small font-bold max-md:min-h-[44px]",
              stretch && "max-md:flex-1",
              on ? "bg-yellow text-ink" : "text-ink hover:bg-ink/10",
            )}
          >
            {o.label}
          </button>
        );
      })}
    </div>
  );
}
