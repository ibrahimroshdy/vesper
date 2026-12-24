/**
 * The mirror: what a screen is drawing right now, one frame a second while it is on screen.
 * The picture keeps the screen's own shape (16:10 for the screen's 1280 by 800).
 */
import { useLiveImage } from "../lib/live-image";
import { cn } from "../lib/utils";

export function LivePicture({
  fetcher,
  alt,
  width = 1280,
  height = 800,
  everyMs = 1000,
  deps = [],
  className,
  live = true,
}: {
  fetcher: () => Promise<Blob>;
  alt: string;
  width?: number;
  height?: number;
  everyMs?: number;
  deps?: unknown[];
  className?: string;
  /** False: fetch once per change of `deps`, not every second (a preview). */
  live?: boolean;
}) {
  const img = useLiveImage(fetcher, { everyMs: live ? everyMs : 3_600_000, deps });
  return (
    <div
      ref={img.ref}
      className={cn("relative w-full overflow-hidden bg-black", className)}
      style={{ aspectRatio: `${width} / ${height}` }}
    >
      {img.url ? (
        <img src={img.url} alt={alt} className="absolute inset-0 h-full w-full object-contain" draggable={false} />
      ) : img.failed ? null : (
        <span className="skeleton absolute inset-0 bg-white/10" aria-hidden />
      )}
      {img.failed && (
        <p className="absolute inset-x-0 bottom-0 bg-black px-3 py-1.5 text-small font-bold text-white">
          {img.url ? "Can't reach the hub. This is the last frame." : "Can't reach the hub."}
        </p>
      )}
    </div>
  );
}
