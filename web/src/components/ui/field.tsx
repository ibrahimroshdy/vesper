/**
 * TextField: label above, 16 px text so iOS does not zoom, an ink outline, the hub's message
 * at the field when it refuses the value. SearchField: the same with a glyph and a clear.
 */
import { forwardRef, type InputHTMLAttributes, type ReactNode, type TextareaHTMLAttributes, useId } from "react";
import { cn } from "../../lib/utils";
import { Close, Search } from "../icons";

export const inputClass =
  "min-h-[44px] w-full min-w-0 border-2 border-ink bg-paper px-3 py-2 text-field text-ink placeholder:text-mute focus:outline-none focus-visible:outline-[3px] focus-visible:outline-accent";

export const TextField = forwardRef<
  HTMLInputElement,
  InputHTMLAttributes<HTMLInputElement> & { label: string; error?: string | null; hint?: ReactNode; trailing?: ReactNode }
>(({ label, error, hint, trailing, className, id, ...rest }, ref) => {
  const own = useId();
  const fid = id ?? own;
  return (
    <div className={cn("grid gap-1.5", className)}>
      <label htmlFor={fid} className="text-small font-bold text-ink">
        {label}
      </label>
      <div className="flex items-stretch gap-2">
        <input
          ref={ref}
          id={fid}
          aria-invalid={!!error || undefined}
          aria-describedby={error ? `${fid}-error` : undefined}
          className={cn(inputClass, error && "border-hot")}
          {...rest}
        />
        {trailing}
      </div>
      {hint && !error && <p className="text-small text-mute">{hint}</p>}
      {error && (
        <p id={`${fid}-error`} className="text-small font-bold text-hot">
          {error}
        </p>
      )}
    </div>
  );
});
TextField.displayName = "TextField";

/**
 * TextArea: TextField's look for a few lines of words (a message). It grows with them up to
 * `rows`, and says its count or the hub's refusal under it.
 */
export const TextArea = forwardRef<
  HTMLTextAreaElement,
  TextareaHTMLAttributes<HTMLTextAreaElement> & { label: string; error?: string | null; hint?: ReactNode }
>(({ label, error, hint, className, id, rows = 3, ...rest }, ref) => {
  const own = useId();
  const fid = id ?? own;
  return (
    <div className={cn("grid gap-1.5", className)}>
      <label htmlFor={fid} className="text-small font-bold text-ink">
        {label}
      </label>
      <textarea
        ref={ref}
        id={fid}
        rows={rows}
        aria-invalid={!!error || undefined}
        aria-describedby={`${fid}-note`}
        className={cn(inputClass, "resize-none", error && "border-hot")}
        {...rest}
      />
      {error ? (
        <p id={`${fid}-note`} className="text-small font-bold text-hot">
          {error}
        </p>
      ) : (
        hint && (
          <p id={`${fid}-note`} className="text-small text-mute">
            {hint}
          </p>
        )
      )}
    </div>
  );
});
TextArea.displayName = "TextArea";

/**
 * A search box (spec B3): 16 px, the search keyboard with a Search key, no autocorrect or
 * capitals, results as you type (no submit button).
 */
export function SearchField({
  value,
  onChange,
  label,
  placeholder,
  className,
  autoFocus,
}: {
  value: string;
  onChange: (v: string) => void;
  /** Says what is searched: "Search walls". */
  label: string;
  placeholder?: string;
  className?: string;
  autoFocus?: boolean;
}) {
  return (
    <div className={cn("relative flex min-w-0 items-center", className)}>
      <Search className="pointer-events-none absolute left-3 h-5 w-5 text-mute" />
      <input
        type="search"
        aria-label={label}
        placeholder={placeholder ?? label}
        value={value}
        onChange={(e) => onChange(e.target.value)}
        className={cn(inputClass, "pl-10 pr-11")}
        autoComplete="off"
        autoCorrect="off"
        autoCapitalize="off"
        inputMode="search"
        enterKeyHint="search"
        spellCheck={false}
        autoFocus={autoFocus}
      />
      {value && (
        <button
          type="button"
          aria-label="Clear search"
          onClick={() => onChange("")}
          className="press absolute right-0 flex h-11 w-11 items-center justify-center text-ink"
        >
          <Close className="h-4 w-4" />
        </button>
      )}
    </div>
  );
}
