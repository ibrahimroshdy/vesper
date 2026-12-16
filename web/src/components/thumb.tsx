/**
 * A screen's thumbnail: always the hub's real render of the layout, never a placeholder (spec
 * B4). Cached by the layout it shows, so a filmstrip is one request per screen per change. One
 * the hub could not draw says so, with Retry, instead of pulsing as a skeleton.
 */
import { api } from "../api";
import type { Layout, WallSummary } from "../api/types";
import { pictureView } from "../lib/picture-view";
import { screenSize } from "../lib/screen-fit";
import { cn } from "../lib/utils";
import { PictureFailed } from "./picture-failed";
import { usePicture } from "./use-picture";

export function Thumb({
  slug,
  layout,
  screen,
  alt,
  className,
  off,
  wall,
}: {
  slug: string;
  layout: Layout;
  screen: string;
  alt: string;
  className?: string;
  /** A screen that is switched off: drawn faded. */
  off?: boolean;
  /** Drawn as this wall shows it: its screen's shape, its edges and text size. */
  wall?: WallSummary;
}) {
  const size = wall ? screenSize(wall) : { width: 1280, height: 800 };
  const fit = wall ? JSON.stringify([size, wall.displaySettings]) : "";
  const pic = usePicture(["preview", slug, screen, JSON.stringify(layout), wall?.slug ?? "", fit], () =>
    api.preview(slug, layout, { screen, ...(wall ? { wall: wall.slug } : {}) }),
  );
  const view = pictureView(pic);
  return (
    <span className={cn("relative block w-full overflow-hidden bg-black", className)} style={{ aspectRatio: `${size.width} / ${size.height}` }}>
      {view === "image" && pic.url ? (
        <img src={pic.url} alt={alt} draggable={false} className={cn("absolute inset-0 h-full w-full object-contain", off && "opacity-40 grayscale")} />
      ) : view === "failed" ? (
        <PictureFailed onRetry={pic.retry} />
      ) : (
        <span aria-hidden className="skeleton absolute inset-0 bg-white/10" />
      )}
    </span>
  );
}
