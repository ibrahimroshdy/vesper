/**
 * List and Row: one list row for the whole panel (D7). Rows are never cut: long names
 * wrap. A row goes somewhere (`to`), does something (`onClick`) or just shows.
 */
import { Children, type ReactNode } from "react";
import { Link } from "react-router-dom";
import { tapActivate } from "../../lib/tapActivate";
import { cn } from "../../lib/utils";
import { ChevronRight } from "../icons";

export function List({
  children,
  label,
  className,
}: {
  children: ReactNode;
  label?: string;
  className?: string;
}) {
  const rows = Children.toArray(children);
  return (
    <ul aria-label={label} className={cn("border-y-2 border-ink [&>li+li]:border-t [&>li+li]:border-ink/20", className)}>
      {rows.map((r, i) => (
        <li key={(r as { key?: string }).key ?? i} className="min-w-0">
          {r}
        </li>
      ))}
    </ul>
  );
}

export function Row({
  leading,
  title,
  subtitle,
  trailing,
  children,
  to,
  onClick,
  current,
  className,
}: {
  leading?: ReactNode;
  title: ReactNode;
  subtitle?: ReactNode;
  trailing?: ReactNode;
  children?: ReactNode;
  to?: string;
  onClick?: () => void;
  current?: boolean;
  className?: string;
}) {
  const cls = cn(
    "flex min-h-[56px] w-full items-center gap-3 px-1 py-2.5 text-left",
    (to || onClick) && "press hover:bg-ink/5",
    current && "bg-yellow",
    className,
  );
  const body = (
    <>
      {leading && <span className="flex shrink-0 items-center">{leading}</span>}
      <span className="grid min-w-0 flex-1 gap-0.5">
        <span className="text-body font-bold text-ink">{title}</span>
        {subtitle && <span className="text-small text-mute">{subtitle}</span>}
        {children}
      </span>
      {trailing && <span className="shrink-0 text-right text-small text-ink">{trailing}</span>}
      {to && <ChevronRight className="h-5 w-5 shrink-0 text-ink" />}
    </>
  );
  if (to)
    return (
      <Link to={to} className={cls} aria-current={current ? "page" : undefined}>
        {body}
      </Link>
    );
  if (onClick)
    return (
      <button type="button" className={cls} onClick={onClick} {...tapActivate(onClick)}>
        {body}
      </button>
    );
  return <div className={cls}>{body}</div>;
}
