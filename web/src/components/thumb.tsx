/**
 * A page's thumbnail: always the hub's real render of the layout, never a placeholder (spec
 * B4). Cached by the layout it shows, so a filmstrip is one request per page per change. One
 * the hub could not draw says so, with Retry, instead of pulsing as a skeleton.
 */
import { api } from "../api";
import type { Layout, ScreenSummary } from "../api/types";
import { pictureView } from "../lib/picture-view";
import { displaySize } from "../lib/display-fit";
import { cn } from "../lib/utils";
import { PictureFailed } from "./picture-failed";
import { usePicture } from "./use-picture";

export function Thumb({
  slug,
  layout,
  page,
  alt,
  className,
  off,
  screen,
}: {
  slug: string;
  layout: Layout;
  page: string;
  alt: string;
  className?: string;
  /** A page that is switched off: drawn faded. */
  off?: boolean;
  /** Drawn as this screen shows it: its screen's shape, its edges and text size. */
  screen?: ScreenSummary;
}) {
  const size = screen ? displaySize(screen) : { width: 1280, height: 800 };
  const fit = screen ? JSON.stringify([size, screen.displaySettings]) : "";
  const pic = usePicture(["preview", slug, page, JSON.stringify(layout), screen?.slug ?? "", fit], () =>
    api.preview(slug, layout, { page, ...(screen ? { screen: screen.slug } : {}) }),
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
