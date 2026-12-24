/**
 * Loading is a skeleton only: flat blocks in the shape of what is coming, after 150 ms so a
 * fast answer never flashes one. No shimmer gradient: a slow fade (off with reduced motion).
 */
import { useEffect, useState } from "react";
import { cn } from "../../lib/utils";

export function Skeleton({ className }: { className?: string }) {
  return <span aria-hidden className={cn("skeleton block bg-ink/10", className)} />;
}

/** Shows its children only once the wait has lasted 150 ms. */
export function Delayed({ children, ms = 150 }: { children: React.ReactNode; ms?: number }) {
  const [shown, setShown] = useState(false);
  useEffect(() => {
    const t = setTimeout(() => setShown(true), ms);
    return () => clearTimeout(t);
  }, [ms]);
  return shown ? (
    <div role="status" aria-label="Loading">
      {children}
    </div>
  ) : null;
}

/** A list's shape: rows of a title and a quiet line. */
export function ListSkeleton({ rows = 4 }: { rows?: number }) {
  return (
    <Delayed>
      <div className="grid gap-4 border-y-2 border-ink/20 py-4">
        {Array.from({ length: rows }, (_, i) => (
          <div key={i} className="grid gap-2">
            <Skeleton className="h-5 w-2/5" />
            <Skeleton className="h-4 w-3/5" />
          </div>
        ))}
      </div>
    </Delayed>
  );
}

/** Cards with a 16:10 picture each, as the Screens list draws them. */
export function CardSkeleton({ cards = 2 }: { cards?: number }) {
  return (
    <Delayed>
      <div className="grid gap-4 md:grid-cols-2">
        {Array.from({ length: cards }, (_, i) => (
          <div key={i} className="grid gap-2">
            <Skeleton className="aspect-[16/10] w-full" />
            <Skeleton className="h-5 w-1/2" />
            <Skeleton className="h-4 w-2/3" />
          </div>
        ))}
      </div>
    </Delayed>
  );
}
