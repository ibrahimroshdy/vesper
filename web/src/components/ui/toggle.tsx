/**
 * Toggle: an on/off switch, square. Off is an ink outline with the knob left; on is the act
 * yellow with the knob right. The whole row is the switch when it has a label.
 */
import { cn } from "../../lib/utils";

export function Toggle({
  on,
  onChange,
  label,
  hint,
  disabled,
  className,
}: {
  on: boolean;
  onChange: (next: boolean) => void;
  /** Its accessible name; shown beside it unless `hideLabel`. */
  label: string;
  /** A quiet line under the label. */
  hint?: string;
  disabled?: boolean;
  className?: string;
}) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={on}
      disabled={disabled}
      onClick={() => onChange(!on)}
      className={cn(
        "press flex min-h-[44px] w-full items-center gap-3 text-left disabled:opacity-40",
        className,
      )}
    >
      <span className="grid min-w-0 flex-1">
        <span className="text-body font-bold text-ink">{label}</span>
        {hint && <span className="text-small text-mute">{hint}</span>}
      </span>
      <ToggleTrack on={on} />
    </button>
  );
}

/** The mark alone, for a row that is already a button of its own. */
export function ToggleTrack({ on }: { on: boolean }) {
  return (
    <span
      aria-hidden
      className={cn(
        "relative inline-block h-[26px] w-[46px] shrink-0 border-2 border-ink transition-colors duration-small",
        on ? "bg-yellow" : "bg-paper",
      )}
    >
      <span
        className={cn(
          "absolute top-[3px] block h-4 w-4 bg-ink transition-[left] duration-small ease-drawer",
          on ? "left-[23px]" : "left-[3px]",
        )}
      />
    </span>
  );
}
