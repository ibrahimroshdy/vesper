/**
 * Swatches: poster colours as squares, only the ones that pass contrast where they go (spec A2,
 * "poster: swatches, only the ones that pass contrast for this region"). "Own" first: the screen
 * keeps its own colour. The chosen one has a thick ink border and the act outline. Each says its
 * name to a screen reader; no hex anywhere.
 */
import { MARKER_COLOURS, type MarkerColour, type Poster } from "../../api/types";
import { cn } from "../../lib/utils";

export const POSTER_WORDS: Record<Poster, string> = {
  yellow: "Yellow",
  amber: "Amber",
  red: "Red",
  blue: "Blue",
  sky: "Sky",
  pink: "Pink",
  green: "Green",
  paper: "Paper",
};

export function Swatches({
  value,
  options,
  colour,
  onChange,
  label,
  ownLabel = "Own",
}: {
  value: Poster | null;
  options: Poster[];
  /** A poster's colour in the panel's palette now. */
  colour: (p: Poster) => string;
  onChange: (p: Poster | null) => void;
  label: string;
  ownLabel?: string;
}) {
  const item = (p: Poster | null) => {
    const on = value === p;
    return (
      <button
        key={p ?? "own"}
        type="button"
        aria-pressed={on}
        aria-label={p ? POSTER_WORDS[p] : ownLabel}
        title={p ? POSTER_WORDS[p] : ownLabel}
        onClick={() => onChange(p)}
        className={cn(
          "press flex h-11 min-w-[44px] items-center justify-center border-ink text-small font-bold text-ink",
          on ? "border-[3px] outline outline-[3px] outline-offset-0 outline-accent" : "border-2",
          !p && "bg-paper px-2",
        )}
        style={p ? { background: colour(p) } : undefined}
      >
        {!p && ownLabel}
      </button>
    );
  };
  return (
    <div role="group" aria-label={label} className="flex flex-wrap gap-2">
      {item(null)}
      {options.map(item)}
    </div>
  );
}

/** A calendar marker colour's name (vesper-types `MarkerColour`). */
export const MARKER_WORDS: Record<MarkerColour, string> = {
  blue: "Blue",
  orange: "Orange",
  green: "Green",
  pink: "Pink",
  yellow: "Yellow",
  purple: "Purple",
  teal: "Teal",
  red: "Red",
};

/**
 * The eight calendar marker colours as squares, each drawn on black as the wall draws it. With
 * `auto`, a first choice lets the hub pick the first colour no feed has.
 */
export function MarkerSwatches({
  value,
  onChange,
  colour,
  label,
  auto,
}: {
  value: MarkerColour | null;
  onChange: (c: MarkerColour | null) => void;
  /** A marker's colour in the panel's palette now. */
  colour: (c: MarkerColour) => string;
  label: string;
  /** The words for "let the hub pick"; none: a colour must be chosen. */
  auto?: string;
}) {
  const item = (c: MarkerColour | null) => {
    const on = value === c;
    return (
      <button
        key={c ?? "auto"}
        type="button"
        aria-pressed={on}
        aria-label={c ? MARKER_WORDS[c] : auto}
        title={c ? MARKER_WORDS[c] : auto}
        onClick={() => onChange(c)}
        className={cn(
          "press flex h-11 min-w-[44px] items-center justify-center border-ink bg-black text-small font-bold",
          on ? "border-[3px] outline outline-[3px] outline-offset-0 outline-accent" : "border-2",
          !c && "bg-paper px-2 text-ink",
        )}
      >
        {c ? <span aria-hidden className="h-4 w-4" style={{ background: colour(c) }} /> : auto}
      </button>
    );
  };
  return (
    <div role="group" aria-label={label} className="flex flex-wrap gap-2">
      {auto !== undefined && item(null)}
      {MARKER_COLOURS.map(item)}
    </div>
  );
}
