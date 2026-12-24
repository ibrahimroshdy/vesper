/**
 * History (spec B2 "History"; the History mockup): every change as a before and after pair of
 * the page it changed, the changed area outlined on the after, grouped by day, newest first.
 * One search field and one row of chips (all, snapshots, each layout); pages; all in the URL.
 * Restore and Save as snapshot on each pair; tap the pair for a compare slider with Restore,
 * Snapshot and Template, and what restoring would change against live.
 */
import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { api, invalidateLayouts, useCatalog, useLayout, useLayouts, useSnapshots, useVersion, useVersions, useScreens } from "../api";
import type { ChangedAnswer, Rect, VersionItem } from "../api/types";
import { toPct } from "../lib/changed";
import { PagePicture } from "../components/page-picture";
import { appliedWords } from "../components/use-apply";
import { usePicture } from "../components/use-picture";
import { Button, IconButton, PlainButton } from "../components/ui/button";
import { ChipButton } from "../components/ui/chip";
import { CompareSlider } from "../components/ui/compare-slider";
import { useConfirm } from "../components/ui/confirm";
import { SearchField } from "../components/ui/field";
import { Pager } from "../components/ui/list-controls";
import { Page, Section } from "../components/ui/page";
import { Sheet } from "../components/ui/sheet";
import { ListSkeleton, Skeleton } from "../components/ui/skeleton";
import { EmptyState, ErrorState } from "../components/ui/states";
import { useToast } from "../components/ui/toast";
import { changes } from "../lib/diff";
import { errorMessage } from "../lib/errors";
import { dayKey, dayLabel, when } from "../lib/format";
import { useListState, useUrlDetail } from "../lib/useUrlState";
import { pageTitle } from "../lib/widgets";
import { NameSheet } from "./layout";

const SPEC = {
  defaults: { q: "", layout: "", screen: "", kind: "" },
  allowed: { kind: ["snapshot"] },
};

export default function HistoryPage() {
  const { state, page, update } = useListState(SPEC);
  const layouts = useLayouts();
  const screens = useScreens({});
  const screenLayout = screens.data?.items.find((w) => w.slug === state.screen)?.layout.slug;
  const layout = state.screen ? (screenLayout ?? "") : state.layout;
  const versions = useVersions({ layout, q: state.q, kind: state.kind as "" | "snapshot", page });
  const [open, setOpen] = useUrlDetail("version");
  const [snapshotOf, setSnapshotOf] = useState<number | null>(null);
  const toast = useToast();
  const restore = useRestore();

  const items = versions.data?.items ?? [];
  const groups: { title: string; items: VersionItem[] }[] = [];
  for (const v of items) {
    const k = dayKey(v.createdAt);
    const last = groups[groups.length - 1];
    if (last && last.title === k) last.items.push(v);
    else groups.push({ title: k, items: [v] });
  }
  const filtered = !!(state.q || state.kind || layout);

  return (
    <Page>
      <div className="grid gap-2.5">
        <SearchField value={state.q} onChange={(q) => update({ q })} label="Search changes" />
        <div role="group" aria-label="Show" className="flex flex-wrap gap-1.5">
          <ChipButton current={!state.kind && !layout} onClick={() => update({ kind: "", layout: "", screen: "" })}>
            All
          </ChipButton>
          <ChipButton current={state.kind === "snapshot"} onClick={() => update({ kind: state.kind === "snapshot" ? "" : "snapshot" })}>
            Snapshots
          </ChipButton>
          {(layouts.data ?? []).map((l) => (
            <ChipButton key={l.slug} current={layout === l.slug} onClick={() => update({ layout: layout === l.slug ? "" : l.slug, screen: "" })}>
              {l.name}
            </ChipButton>
          ))}
        </div>
      </div>
      {versions.isPending ? (
        <ListSkeleton rows={4} />
      ) : versions.isError ? (
        <ErrorState error={versions.error} onRetry={() => void versions.refetch()} />
      ) : items.length === 0 ? (
        <EmptyState>{filtered ? "Nothing in the history matches that." : "No changes yet. Every change to a layout lands here."}</EmptyState>
      ) : (
        groups.map((g) => (
          <Section key={g.title} title={dayLabel(g.title)}>
            <ul className="grid gap-4">
              {g.items.map((v) => (
                <Pair
                  key={v.id}
                  v={v}
                  live={layouts.data?.find((l) => l.slug === v.layout.slug)?.rev === v.rev}
                  onOpen={() => setOpen(String(v.id))}
                  onRestore={() => void restore(v)}
                  onSnapshot={() => setSnapshotOf(v.id)}
                />
              ))}
            </ul>
          </Section>
        ))
      )}
      {versions.data && <Pager page={page} total={versions.data.total} onPage={(p) => update({ page: p })} noun="changes" />}
      <CompareSheet id={open ? Number(open) : null} onClose={() => setOpen("")} />
      <NameSheet
        open={snapshotOf !== null}
        onClose={() => setSnapshotOf(null)}
        title="Save as snapshot"
        hint="A name for this version, to find it again."
        placeholder="Ramadan"
        run={async (name) => {
          await api.snapshot(snapshotOf!, name);
          void invalidateLayouts();
          toast.show(`Snapshot ${name} saved`);
        }}
      />
    </Page>
  );
}

/** Restore a version, asked first; the hub writes it as a new version, so it can be undone too. */
function useRestore() {
  const toast = useToast();
  const confirm = useConfirm();
  return async (v: VersionItem, after?: () => void) => {
    const ok = await confirm({
      title: `Restore rev ${v.rev} of ${v.layout.name}?`,
      body: "It becomes live as a new version, so this restore can be undone too.",
      confirmLabel: "Restore",
    });
    if (!ok) return;
    try {
      const ans = await api.restore(v.id);
      void invalidateLayouts();
      after?.();
      toast.show(ans.appliedTo !== undefined ? appliedWords(ans.appliedTo) : `Restored as rev ${ans.rev}`);
    } catch (e) {
      toast.show(errorMessage(e), "error");
    }
  };
}

const useChanged = (id: number) =>
  useQuery<ChangedAnswer>({ queryKey: ["changed", id], queryFn: () => api.versionChanged(id), staleTime: Number.POSITIVE_INFINITY });

/** One change: the page it changed, before and after, the area outlined. */
function Pair({
  v,
  live,
  onOpen,
  onRestore,
  onSnapshot,
}: {
  v: VersionItem;
  live: boolean;
  onOpen: () => void;
  onRestore: () => void;
  onSnapshot: () => void;
}) {
  const ch = useChanged(v.id);
  const page = ch.data?.page ?? undefined;
  const beforeId = ch.data?.before ?? null;
  const after = usePicture(["version", v.id, page ?? ""], () => api.versionPreview(v.id, { page }), ch.isSuccess);
  const before = usePicture(["version", beforeId ?? 0, page ?? ""], () => api.versionPreview(beforeId!, { page }), ch.isSuccess && beforeId !== null);
  return (
    <li className="grid gap-2 border-b-2 border-ink pb-3">
      <PlainButton onClick={onOpen} aria-label={`${v.layout.name}: ${v.summary}. Compare`} className="grid grid-cols-[minmax(0,1fr)_24px_minmax(0,1fr)] items-center gap-1">
        <Half url={beforeId === null && ch.isSuccess ? null : before.url} label="Before" empty="The first version" />
        <svg width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.6" strokeLinecap="square" aria-hidden>
          <path d="M5 12h14M13 6l6 6-6 6" />
        </svg>
        <Half url={after.url} label="After" empty="" rects={ch.data?.rects ?? []} />
      </PlainButton>
      <div className="flex items-center gap-2">
        <div className="grid min-w-0 flex-1">
          <span className="text-body font-black">{v.summary}</span>
          <span className="text-small font-bold text-mute">
            {v.layout.name}, rev {v.rev}, {when(v.createdAt)}
            {v.agent && `, by ${v.agent}`}
          </span>
          {v.snapshot && <span className="mt-1 w-fit bg-black px-2 py-0.5 text-label text-white">Snapshot: {v.snapshot}</span>}
        </div>
        {live ? (
          <span className="bg-black px-2 py-1 text-label text-white">Live</span>
        ) : (
          <Button variant="secondary" small onClick={onRestore}>
            Restore
          </Button>
        )}
        {!v.snapshot && (
          <IconButton label="Save as snapshot" className="border-2 border-ink" onClick={onSnapshot}>
            <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.2" strokeLinecap="square" aria-hidden>
              <path d="M6 3h12v18l-6-4-6 4z" />
            </svg>
          </IconButton>
        )}
      </div>
    </li>
  );
}

/** Half of a pair: spans only, as it sits inside the pair's one button. */
function Half({ url, label, empty, rects = [] }: { url: string | null; label: string; empty: string; rects?: Rect[] }) {
  const after = label === "After";
  return (
    <span className="relative block w-full overflow-hidden bg-black" style={{ aspectRatio: "1280 / 800" }}>
      {url ? (
        <img src={url} alt="" className="absolute inset-0 h-full w-full object-contain" />
      ) : empty ? (
        <span className="absolute inset-0 flex items-center justify-center p-2 text-center text-small font-bold text-white">{empty}</span>
      ) : (
        <span aria-hidden className="skeleton absolute inset-0 bg-white/10" />
      )}
      {rects.map((r, i) => {
        const p = toPct(r);
        return (
          <span
            key={i}
            data-changed=""
            aria-hidden
            className="absolute border-2 border-dashed border-accent bg-black/40"
            style={{ left: `${p.left}%`, top: `${p.top}%`, width: `${p.width}%`, height: `${p.height}%` }}
          />
        );
      })}
      <span className={after ? "absolute bottom-0 left-0 bg-yellow px-1.5 py-0.5 text-label text-ink" : "absolute bottom-0 left-0 bg-black px-1.5 py-0.5 text-label text-white"}>
        {label}
      </span>
    </span>
  );
}

function CompareSheet({ id, onClose }: { id: number | null; onClose: () => void }) {
  const v = useVersion(id);
  const live = useLayout(v.data?.layout.slug ?? "");
  const catalog = useCatalog();
  const toast = useToast();
  const confirm = useConfirm();
  const restore = useRestore();
  const [naming, setNaming] = useState<"snapshot" | "template" | "rename" | null>(null);
  const snapshots = useSnapshots();
  const snap = v.data ? snapshots.data?.find((x) => x.versionId === v.data!.id) : undefined;
  const ch = useQuery<ChangedAnswer>({ queryKey: ["changed", id], queryFn: () => api.versionChanged(id!), enabled: id !== null, staleTime: Number.POSITIVE_INFINITY });
  const page = ch.data?.page ?? undefined;
  const beforeId = ch.data?.before ?? null;
  const after = usePicture(["version", id ?? 0, page ?? ""], () => api.versionPreview(id!, { page }), id !== null && ch.isSuccess);
  const before = usePicture(["version", beforeId ?? 0, page ?? ""], () => api.versionPreview(beforeId!, { page }), ch.isSuccess && beforeId !== null);

  const dropSnapshot = async () => {
    if (!snap) return;
    const ok = await confirm({
      title: `Delete the snapshot ${snap.name}?`,
      body: "The version stays in the history; only its name goes.",
      confirmLabel: "Delete snapshot",
      tone: "danger",
    });
    if (!ok) return;
    try {
      await api.deleteSnapshot(snap.id);
      void invalidateLayouts();
      toast.show(`Snapshot ${snap.name} deleted`);
    } catch (e) {
      toast.show(errorMessage(e), "error");
    }
  };
  const diff = v.data && live.data ? changes(live.data.layout, v.data.content, catalog.data) : null;
  const isLive = v.data && live.data && v.data.rev === live.data.rev;
  const img = (url: string | null, alt: string) =>
    url ? <img src={url} alt={alt} className="absolute inset-0 h-full w-full object-contain" draggable={false} /> : <span className="skeleton absolute inset-0 bg-white/10" />;

  return (
    <Sheet
      open={id !== null}
      onClose={onClose}
      closeOnBack={false}
      title={v.data ? `${v.data.layout.name}, rev ${v.data.rev}` : "Version"}
      footer={
        v.data && (
          <div className="grid gap-2 md:flex md:flex-wrap md:justify-end">
            {snap ? (
              <div className="grid grid-cols-2 gap-2 md:flex">
                <Button variant="secondary" onClick={() => setNaming("rename")}>
                  Rename snapshot
                </Button>
                <Button variant="secondary" onClick={() => void dropSnapshot()}>
                  Delete snapshot
                </Button>
              </div>
            ) : (
              <Button variant="secondary" onClick={() => setNaming("snapshot")}>
                Save as snapshot
              </Button>
            )}
            <Button variant="secondary" onClick={() => setNaming("template")}>
              Save as template
            </Button>
            <Button disabled={!!isLive} onClick={() => void restore(v.data!, onClose)}>
              {isLive ? "This is live" : "Restore"}
            </Button>
          </div>
        )
      }
    >
      {v.isError ? (
        <ErrorState error={v.error} onRetry={() => void v.refetch()} />
      ) : !v.data ? (
        <div className="grid gap-3">
          <Skeleton className="aspect-[16/10] w-full" />
          <Skeleton className="h-5 w-2/3" />
        </div>
      ) : (
        <div className="grid gap-4">
          <p className="text-body">
            {v.data.summary}. Saved {when(v.data.createdAt)}
            {v.data.snapshot ? `, snapshot ${v.data.snapshot}` : ""}.
          </p>
          {beforeId !== null ? (
            <CompareSlider
              label={`Before and after, ${page && live.data ? pageTitle(live.data.layout, catalog.data, page) : "the page"}`}
              before={img(before.url, "Before")}
              after={img(after.url, `Rev ${v.data.rev}`)}
            />
          ) : (
            <PagePicture src={after.url} alt={`Rev ${v.data.rev}`} />
          )}
          <div className="grid gap-1.5">
            <h3 className="text-label">Restoring it changes</h3>
            {diff === null ? (
              <Skeleton className="h-5 w-1/2" />
            ) : diff.length === 0 ? (
              <p className="text-body">Nothing: it is the same as live.</p>
            ) : (
              <ul className="grid list-disc gap-1 pl-5 text-body">
                {diff.map((c) => (
                  <li key={c}>{c}</li>
                ))}
              </ul>
            )}
          </div>
        </div>
      )}
      <NameSheet
        open={naming === "snapshot"}
        onClose={() => setNaming(null)}
        title="Save as snapshot"
        hint="A name for this version, to find it again."
        placeholder="Ramadan"
        run={async (name) => {
          await api.snapshot(v.data!.id, name);
          void invalidateLayouts();
          toast.show(`Snapshot ${name} saved`);
        }}
      />
      <NameSheet
        open={naming === "rename"}
        onClose={() => setNaming(null)}
        title="Rename snapshot"
        hint={`Now called ${snap?.name ?? ""}.`}
        placeholder="Eid"
        action="Apply"
        run={async (name) => {
          await api.renameSnapshot(snap!.id, name);
          void invalidateLayouts();
          toast.show(`Snapshot renamed to ${name}`);
        }}
      />
      <NameSheet
        open={naming === "template"}
        onClose={() => setNaming(null)}
        title="Save as template"
        hint="A copy of this version to start new layouts from."
        placeholder="Calm evenings"
        run={async (name) => {
          await api.createTemplate({ name, from: { version: v.data!.id } });
          void invalidateLayouts();
          toast.show(`Template ${name} saved`);
        }}
      />
    </Sheet>
  );
}
