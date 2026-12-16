/**
 * Settings' Photos (decision D41): each photo source the hub reads (Immich, a folder), with how
 * many photos it holds, its last listing, whether it is stale and what it left out, and the disk
 * the prepared pictures take. Read only: sources are set in the hub's config file. The widget
 * names a source by its kind only, and the Immich key never leaves the hub.
 */
import { useQuery } from "@tanstack/react-query";
import { api } from "../api";
import type { PhotoSourceStatus, PhotosStatus } from "../api/types";
import { when } from "../lib/format";
import { photoStatus } from "../lib/live-lists";
import { plural } from "../lib/utils";
import { List, Row } from "./ui/list";
import { ListSkeleton } from "./ui/skeleton";
import { EmptyState, ErrorState } from "./ui/states";

const MB = 1024 * 1024;

/** A source's name in the list. */
export function sourceName(s: PhotoSourceStatus): string {
  if (s.kind === "folder") return "Folder";
  return s.albums ? `Immich, ${plural(s.albums, "album")}` : "Immich";
}

/** What a source's row says under its name: its photos, when it was listed, what it left out. */
export function sourceLine(s: PhotoSourceStatus, now = Date.now()): string {
  const parts = [s.listedAt ? `${plural(s.count, "photo")}, listed ${when(s.listedAt, now)}` : "Not listed yet"];
  if (s.skipped > 0) parts.push(`${s.skipped} left out: too big or not readable`);
  return parts.join(". ");
}

/** The disk the prepared pictures take, of the most they may. */
export function cacheLine(p: PhotosStatus): string {
  const mb = (b: number) => Math.round(b / MB);
  return `Prepared pictures take ${mb(p.cacheUsed)} MB of ${mb(p.cacheCap)} MB on the hub. The least recently shown go first.`;
}

export function PhotoSources() {
  const widgets = useQuery({ queryKey: ["widgets"], queryFn: () => api.widgets(), staleTime: 30_000 });
  if (widgets.isPending) return <ListSkeleton rows={2} />;
  if (widgets.isError) return <ErrorState error={widgets.error} onRetry={() => void widgets.refetch()} />;
  const p = photoStatus(widgets.data);
  if (!p || p.sources.length === 0) return <EmptyState>No photo sources. They are set in the hub's config file.</EmptyState>;
  return (
    <div className="grid gap-2.5">
      <List label="Photo sources">
        {p.sources.map((s) => (
          <Row
            key={s.kind}
            title={sourceName(s)}
            subtitle={
              <>
                {sourceLine(s)}
                {s.stale && <span className="block font-bold text-hot">{s.error ? `Stale: ${s.error}` : "Stale"}</span>}
              </>
            }
          />
        ))}
      </List>
      <p className="text-small text-mute">{cacheLine(p)}</p>
      <p className="text-small text-mute">Sources are set in the hub's config file. The Immich key stays on the hub.</p>
    </div>
  );
}
