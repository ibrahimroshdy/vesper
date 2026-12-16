/**
 * Stepper: a whole number with minus and plus and a row of preset chips (spec A2: "count, stepper
 * with preset chips"; never a free number box). The value is said in words with its unit; the
 * buttons stop at the ends.
 */
import { Minus, Plus } from "../icons";
import { IconButton } from "./button";
import { ChipButton } from "./chip";

export function Stepper({
  value,
  onChange,
  min,
  max,
  step = 1,
  presets = [],
  unit,
  label,
}: {
  value: number;
  onChange: (n: number) => void;
  min: number;
  max: number;
  step?: number;
  presets?: number[];
  unit?: string;
  /** The group's accessible name ("Dwell", "Hours"). */
  label: string;
}) {
  const words = (n: number) => `${n}${unit ? ` ${unit}` : ""}`;
  const clamp = (n: number) => Math.min(max, Math.max(min, n));
  return (
    <div role="group" aria-label={label} className="grid gap-2">
      <div className="flex items-stretch gap-2">
        <IconButton label={`Less ${label.toLowerCase()}`} className="border-2 border-ink" disabled={value <= min} onClick={() => onChange(clamp(value - step))}>
          <Minus />
        </IconButton>
        <output aria-live="polite" className="flex min-h-[44px] min-w-[96px] items-center justify-center border-2 border-ink px-3 text-body font-black">
          {words(value)}
        </output>
        <IconButton label={`More ${label.toLowerCase()}`} className="border-2 border-ink" disabled={value >= max} onClick={() => onChange(clamp(value + step))}>
          <Plus />
        </IconButton>
      </div>
      {presets.length > 0 && (
        <div className="flex flex-wrap gap-1.5">
          {presets.map((p) => (
            <ChipButton key={p} current={p === value} onClick={() => onChange(p)} className="min-w-[60px] flex-1 justify-center sm:flex-none">
              {words(p)}
            </ChipButton>
          ))}
        </div>
      )}
    </div>
  );
}
