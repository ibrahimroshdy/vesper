/**
 * Page and Section. A page is a column of sections, centred at 80 rem on a desktop. A section
 * has a 12 px caps label, an optional action at its end, and its content.
 */
import type { ReactNode } from "react";
import { cn } from "../../lib/utils";

export function Page({ children, wide, className }: { children: ReactNode; wide?: boolean; className?: string }) {
  return (
    <div className={cn("mx-auto grid w-full gap-6", wide ? "max-w-content" : "max-w-3xl", className)}>
      {children}
    </div>
  );
}

export function Section({
  title,
  action,
  children,
  className,
  id,
}: {
  title?: ReactNode;
  action?: ReactNode;
  children: ReactNode;
  className?: string;
  id?: string;
}) {
  return (
    <section aria-labelledby={title && id ? `${id}-title` : undefined} className={cn("grid gap-2.5", className)}>
      {(title || action) && (
        <div className="flex min-h-[32px] flex-wrap items-end justify-between gap-2">
          {title && (
            <h2 id={id ? `${id}-title` : undefined} className="text-label text-ink">
              {title}
            </h2>
          )}
          {action}
        </div>
      )}
      {children}
    </section>
  );
}
