/**
 * Button: flat signage. Square, solid, 44 px to a thumb, a 0.97 press. `primary` is the act
 * colour (the screen's yellow, ink text); `secondary` an ink outline on paper; `danger` the
 * screen's red with white text; `bar` sits on the black bars. Words in sentence case as typed.
 */
import { forwardRef, type ButtonHTMLAttributes, type ReactNode } from "react";
import { Link, type LinkProps } from "react-router-dom";
import { cn } from "../../lib/utils";

export type Variant = "primary" | "secondary" | "ghost" | "danger" | "bar";

const look: Record<Variant, string> = {
  primary: "bg-yellow text-ink hover:bg-yellow/90",
  secondary: "border-2 border-ink bg-paper text-ink hover:bg-ink/5",
  ghost: "text-ink underline-offset-4 hover:underline",
  danger: "bg-red text-white hover:bg-red/90",
  bar: "text-white hover:bg-white/10",
};

export const buttonClass = (variant: Variant = "primary", small = false) =>
  cn(
    "press inline-flex select-none items-center justify-center gap-2 font-bold disabled:pointer-events-none disabled:opacity-40",
    small ? "min-h-[36px] px-3 text-small max-md:min-h-[44px]" : "min-h-[44px] px-4 text-body",
    look[variant],
  );

export interface ButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: Variant;
  small?: boolean;
  icon?: ReactNode;
}

export const Button = forwardRef<HTMLButtonElement, ButtonProps>(
  ({ variant = "primary", small, icon, className, children, type = "button", ...rest }, ref) => (
    <button ref={ref} type={type} className={cn(buttonClass(variant, small), className)} {...rest}>
      {icon}
      {children}
    </button>
  ),
);
Button.displayName = "Button";

/** A link that looks like a button: navigation stays a link (new tab, copy address). */
export function ButtonLink({
  variant = "secondary",
  small,
  className,
  ...rest
}: LinkProps & { variant?: Variant; small?: boolean }) {
  return <Link className={cn(buttonClass(variant, small), className)} {...rest} />;
}

/** A control that is only a glyph. `label` is its accessible name and tooltip; 44 px square. */
export const IconButton = forwardRef<
  HTMLButtonElement,
  ButtonHTMLAttributes<HTMLButtonElement> & { label: string; onBar?: boolean }
>(({ label, onBar, className, children, type = "button", ...rest }, ref) => (
  <button
    ref={ref}
    type={type}
    aria-label={label}
    title={label}
    className={cn(
      "press inline-flex h-11 w-11 shrink-0 items-center justify-center disabled:pointer-events-none disabled:opacity-40",
      onBar ? "text-white hover:bg-white/10" : "text-ink hover:bg-ink/10",
      className,
    )}
    {...rest}
  >
    {children}
  </button>
));
IconButton.displayName = "IconButton";

/** A whole surface that is one press: a card, a tile. Used by the kit, never raw elsewhere. */
export const PlainButton = forwardRef<HTMLButtonElement, ButtonHTMLAttributes<HTMLButtonElement>>(
  ({ className, type = "button", ...rest }, ref) => (
    <button ref={ref} type={type} className={cn("press text-left", className)} {...rest} />
  ),
);
PlainButton.displayName = "PlainButton";
