/**
 * Walls: the walls waiting to be claimed first, then one card per wall with its live mirror,
 * its name, one line in words and its layout. Search, status filter, grouping and pages live
 * in the URL. Pull to refresh on a phone.
 */
import { useMutation } from "@tanstack/react-query";
import { Link } from "react-router-dom";
import { api, invalidateLayouts, useCatalog, useLayout, useLayouts, useMessages, useTurns, useWalls } from "../api";
import { type PendingWall, type WallSummary } from "../api/types";
import { LivePicture } from "../components/mirror";
import { Ring } from "../components/ring";
import { playing, rotationNow, scheduleAt } from "../lib/schedule";
import { useNow } from "../lib/useNow";
import { screenTitle } from "../lib/widgets";
import { AddAWall, Status } from "./wall";
import { HubVersion } from "../components/hub-version";
import { PullToRefresh } from "../components/pull-to-refresh";
import { BarActions } from "../components/shell-bar";
import { Button, ButtonLink } from "../components/ui/button";
import { TextField } from "../components/ui/field";
import { ListBar, Pager } from "../components/ui/list-controls";
import { Page, Section } from "../components/ui/page";
import { Segmented } from "../components/ui/segmented";
import { Select } from "../components/ui/select";
import { Sheet } from "../components/ui/sheet";
import { CardSkeleton } from "../components/ui/skeleton";
import { EmptyState, ErrorState } from "../components/ui/states";
import { useToast } from "../components/ui/toast";
import { errorMessage } from "../lib/errors";
import { profileLine, revMismatch, wallLine, when } from "../lib/format";
import { screenSize } from "../lib/screen-fit";
import { useListState, useUrlDetail } from "../lib/useUrlState";
import { useEffect, useState } from "react";
import { plural } from "../lib/utils";

const SPEC = {
  defaults: { q: "", status: "", group: "none" },
  allowed: { status: ["online", "offline"], group: ["none", "layout"] },
};

/** The way to Messages (D39), saying how many are up. */
function MessagesLine() {
  const messages = useMessages();
  const n = messages.data?.length ?? 0;
  return (
    <div className="flex flex-wrap items-center justify-between gap-3">
      <p className="text-body">{n ? `${plural(n, "message")} up on the walls.` : "Put a few words on the walls for a while."}</p>
      <ButtonLink to="/messages" viewTransition small>
        Messages
      </ButtonLink>
    </div>
  );
}

export default function WallsPage() {
  const { state, page, update } = useListState(SPEC);
  const walls = useWalls({ q: state.q, status: state.status as "" | "online" | "offline", page });
  const [claim, setClaim] = useUrlDetail("claim");

  const groups = groupWalls(walls.data?.items ?? [], state.group === "layout");

  return (
    <Page wide>
      <BarActions>
        <Button small onClick={() => setClaim("new")}>
          Claim a wall
        </Button>
      </BarActions>
      <PullToRefresh />
      <MessagesLine />

      {!!walls.data?.pending.length && (
        <Section title="Waiting" id="waiting">
          <ul className="grid gap-3 md:grid-cols-2">
            {walls.data.pending.map((p) => (
              <Waiting key={p.code} p={p} onClaim={() => setClaim(p.code)} />
            ))}
          </ul>
        </Section>
      )}

      <ListBar search={state.q} onSearch={(q) => update({ q })} searchLabel="Search walls">
        <Segmented stretch
          label="Status"
          value={state.status || "all"}
          onChange={(v) => update({ status: v === "all" ? "" : v })}
          options={[
            { value: "all", label: "All" },
            { value: "online", label: "Online" },
            { value: "offline", label: "Offline" },
          ]}
        />
        <Segmented stretch
          label="Group"
          value={state.group}
          onChange={(v) => update({ group: v })}
          options={[
            { value: "none", label: "No groups" },
            { value: "layout", label: "By layout" },
          ]}
        />
      </ListBar>

      {walls.isPending ? (
        <CardSkeleton />
      ) : walls.isError ? (
        <ErrorState error={walls.error} onRetry={() => void walls.refetch()} />
      ) : walls.data.items.length === 0 ? (
        state.q || state.status ? (
          <EmptyState action={<Button variant="secondary" onClick={() => update({ q: "", status: "" })}>Clear the search</Button>}>
            No wall matches that.
          </EmptyState>
        ) : (
          <EmptyState action={<Button onClick={() => setClaim("new")}>Claim a wall</Button>}>
            No walls yet. Switch on a Pi with Vesper and claim it here.
          </EmptyState>
        )
      ) : (
        groups.map((g) => (
          <Section key={g.title ?? "all"} title={g.title ?? undefined}>
            <ul className="grid gap-x-4 gap-y-6 md:grid-cols-2 xl:grid-cols-3">
              {g.walls.map((w) => (
                <WallCard key={w.slug} w={w} />
              ))}
            </ul>
          </Section>
        ))
      )}
      {walls.data && <Pager page={page} total={walls.data.total} onPage={(p) => update({ page: p })} noun="walls" />}

      <AddAWall />
      {/* The phone's one quiet line; from 768 px the rail says it. */}
      <HubVersion className="md:hidden" />
      <ClaimSheet code={claim} onClose={() => setClaim("")} pending={walls.data?.pending ?? []} />
    </Page>
  );
}

function groupWalls(items: WallSummary[], byLayout: boolean) {
  if (!byLayout) return [{ title: null as string | null, walls: items }];
  const order: string[] = [];
  const map = new Map<string, WallSummary[]>();
  for (const w of items) {
    if (!map.has(w.layout.name)) {
      order.push(w.layout.name);
      map.set(w.layout.name, []);
    }
    map.get(w.layout.name)!.push(w);
  }
  return order.map((t) => ({ title: t as string | null, walls: map.get(t)! }));
}

function Waiting({ p, onClaim }: { p: PendingWall; onClaim: () => void }) {
  return (
    <li className="flex flex-wrap items-center gap-4 border-2 border-ink bg-yellow p-4 text-ink">
      <div className="grid min-w-0 flex-1 gap-1">
        <span className="text-label">Claim code</span>
        <span className="text-display font-black tracking-widest">{p.code}</span>
        <span className="text-small">
          {profileLine(p.profile)}, waiting since {when(p.firstSeenAt)}
        </span>
      </div>
      <Button variant="secondary" onClick={onClaim}>
        Claim
      </Button>
    </li>
  );
}

function WallCard({ w }: { w: WallSummary }) {
  const mismatch = revMismatch(w);
  const layout = useLayout(w.layout.slug);
  const turns = useTurns(w.layout.slug);
  const catalog = useCatalog();
  const now = useNow(1000);
  const at = w.online && layout.data ? scheduleAt(playing(layout.data.layout.rotation, turns.data), rotationNow(w.hold, now / 1000)) : null;
  return (
    <li className="min-w-0">
      <Link to={`/walls/${encodeURIComponent(w.slug)}`} viewTransition className="press grid gap-2">
        <span className="relative block">
          <LivePicture
            fetcher={() => api.mirror(w.slug)}
            alt={w.online ? `What ${w.name} shows now` : `What ${w.name} would show, if it were online`}
            width={screenSize(w).width}
            height={screenSize(w).height}
            deps={[w.slug]}
          />
          {at && layout.data && (
            <span className="absolute bottom-2 right-2 flex items-center gap-2 bg-black px-2.5 py-1.5 text-small font-bold text-white">
              <Ring left={at.left} of={at.dwell} />
              {screenTitle(layout.data.layout, catalog.data, at.screen)}, {at.left} s
            </span>
          )}
        </span>
        <span className="flex items-start justify-between gap-2">
          <span className="text-title font-bold">{w.name}</span>
          <Status online={w.online} />
        </span>
        <span className="text-small text-ink">{wallLine(w)}</span>
        <span className="text-small text-mute">Layout: {w.layout.name}</span>
        {mismatch && <span className="text-small font-bold text-hot">{mismatch}</span>}
      </Link>
    </li>
  );
}

function ClaimSheet({ code, onClose, pending }: { code: string; onClose: () => void; pending: PendingWall[] }) {
  const layouts = useLayouts();
  const toast = useToast();
  const [typed, setTyped] = useState("");
  const [name, setName] = useState("");
  const [layout, setLayout] = useState<string | null>(null);
  const [err, setErr] = useState<{ key?: string; text: string } | null>(null);

  // Opening the sheet starts it clean. Only opening it: the waiting walls load and change while a
  // name is being typed, and must not take it away.
  useEffect(() => {
    if (!code) return;
    setTyped(code === "new" ? "" : code);
    setName("");
    setErr(null);
  }, [code]);
  // One wall waiting is the one meant, unless a code is already typed.
  const only = code === "new" && pending.length === 1 ? pending[0]!.code : "";
  useEffect(() => {
    if (only) setTyped((t) => t || only);
  }, [only]);
  useEffect(() => {
    if (!layout && layouts.data?.[0]) setLayout(layouts.data[0].slug);
  }, [layout, layouts.data]);

  const claim = useMutation({
    mutationFn: () => api.claim({ code: typed.trim().toUpperCase(), name: name.trim(), layout: layout ?? "" }),
    onSuccess: (w) => {
      void invalidateLayouts();
      toast.show(`${w.name} is claimed. It shows ${w.layout.name} in a moment.`);
      onClose();
    },
    onError: (e) => setErr({ key: (e as { key?: string }).key, text: errorMessage(e) }),
  });

  return (
    <Sheet
      open={!!code}
      onClose={onClose}
      closeOnBack={false}
      title="Claim a wall"
      dirty={!!name}
      onSubmit={() => claim.mutate()}
      footer={
        <Button type="submit" className="w-full" disabled={!typed.trim() || !name.trim() || !layout || claim.isPending}>
          Claim
        </Button>
      }
    >
      <div className="grid gap-4">
        <p className="text-body">The wall shows a six-character code on its screen. Type it here and name the wall.</p>
        <TextField
          label="Code"
          value={typed}
          onChange={(e) => setTyped(e.target.value.toUpperCase())}
          autoCapitalize="characters"
          autoComplete="off"
          maxLength={6}
          error={err && (err.key === "code" || !err.key) ? err.text : null}
        />
        <TextField
          label="Name"
          placeholder="Kitchen"
          value={name}
          onChange={(e) => setName(e.target.value)}
          error={err?.key === "name" ? err.text : null}
        />
        <Select
          label="Layout"
          value={layout}
          onChange={setLayout}
          options={(layouts.data ?? []).map((l) => ({ id: l.slug, label: l.name }))}
          error={err?.key === "layout" ? err.text : null}
        />
      </div>
    </Sheet>
  );
}
