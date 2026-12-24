/**
 * Layouts: name, the screens using it, the last change. Search, filter (in use or not), group and
 * pages in the URL. New layout from a template or a copy of another. Templates sit here too.
 */
import { useEffect, useState } from "react";
import { useNavigate } from "react-router-dom";
import { api, invalidateLayouts, useLayouts, useTemplates } from "../api";
import { type LayoutListItem, PAGE_SIZE } from "../api/types";
import { BarActions } from "../components/shell-bar";
import { Button, ButtonLink } from "../components/ui/button";
import { TextField } from "../components/ui/field";
import { List, Row } from "../components/ui/list";
import { ListBar, Pager } from "../components/ui/list-controls";
import { Page, Section } from "../components/ui/page";
import { Segmented } from "../components/ui/segmented";
import { Select } from "../components/ui/select";
import { Sheet } from "../components/ui/sheet";
import { ListSkeleton } from "../components/ui/skeleton";
import { EmptyState, ErrorState } from "../components/ui/states";
import { errorMessage } from "../lib/errors";
import { when } from "../lib/format";
import { useListState, useUrlDetail } from "../lib/useUrlState";

const SPEC = {
  defaults: { q: "", use: "", group: "none" },
  allowed: { use: ["used", "unused"], group: ["none", "use"] },
};

export default function LayoutsPage() {
  const { state, page, update } = useListState(SPEC);
  const layouts = useLayouts();
  const [creating, setCreating] = useUrlDetail("new");

  const q = state.q.trim().toLowerCase();
  const found = (layouts.data ?? []).filter(
    (l) =>
      (!q || l.name.toLowerCase().includes(q) || l.slug.includes(q)) &&
      (!state.use || (state.use === "used" ? l.screens.length > 0 : l.screens.length === 0)),
  );
  const items = found.slice((page - 1) * PAGE_SIZE, page * PAGE_SIZE);
  const groups: { title: string | null; items: LayoutListItem[] }[] =
    state.group === "use"
      ? [
          { title: "In use", items: items.filter((l) => l.screens.length) },
          { title: "Not in use", items: items.filter((l) => !l.screens.length) },
        ].filter((g) => g.items.length)
      : [{ title: null, items }];

  return (
    <Page>
      <BarActions>
        <Button small onClick={() => setCreating("1")}>
          New layout
        </Button>
      </BarActions>
      <div className="flex flex-wrap items-center justify-between gap-3">
        <p className="text-body">A layout is everything a screen shows. Screens that share one change together.</p>
        <ButtonLink to="/templates" viewTransition small>
          Templates
        </ButtonLink>
      </div>
      <ListBar search={state.q} onSearch={(q) => update({ q })} searchLabel="Search layouts">
        <Segmented stretch
          label="Filter"
          value={state.use || "all"}
          onChange={(v) => update({ use: v === "all" ? "" : v })}
          options={[
            { value: "all", label: "All" },
            { value: "used", label: "In use" },
            { value: "unused", label: "Not in use" },
          ]}
        />
        <Segmented stretch
          label="Group"
          value={state.group}
          onChange={(v) => update({ group: v })}
          options={[
            { value: "none", label: "No groups" },
            { value: "use", label: "By use" },
          ]}
        />
      </ListBar>
      {layouts.isPending ? (
        <ListSkeleton />
      ) : layouts.isError ? (
        <ErrorState error={layouts.error} onRetry={() => void layouts.refetch()} />
      ) : items.length === 0 ? (
        state.q || state.use ? (
          <EmptyState action={<Button variant="secondary" onClick={() => update({ q: "", use: "" })}>Clear the search</Button>}>
            No layout matches that.
          </EmptyState>
        ) : (
          <EmptyState action={<Button onClick={() => setCreating("1")}>New layout</Button>}>No layouts yet. Start one from Vesper default.</EmptyState>
        )
      ) : (
        groups.map((g) => (
          <Section key={g.title ?? "all"} title={g.title ?? undefined}>
            <List label={g.title ?? "Layouts"}>
              {g.items.map((l) => (
                <Row
                  key={l.slug}
                  to={`/layouts/${encodeURIComponent(l.slug)}`}
                  title={l.name}
                  subtitle={l.screens.length ? `On ${l.screens.join(", ")}` : "No screen uses it"}
                  trailing={`Changed ${when(l.updatedAt)}`}
                />
              ))}
            </List>
          </Section>
        ))
      )}
      {layouts.data && <Pager page={page} total={found.length} onPage={(p) => update({ page: p })} noun="layouts" />}
      <NewLayoutSheet open={!!creating} onClose={() => setCreating("")} />
    </Page>
  );
}

export function NewLayoutSheet({ open, onClose, from }: { open: boolean; onClose: () => void; from?: string }) {
  const templates = useTemplates();
  const layouts = useLayouts();
  const navigate = useNavigate();
  const [name, setName] = useState("");
  const [source, setSource] = useState<string | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    if (!open) return;
    setName("");
    setErr(null);
    setSource(from ?? null);
  }, [open, from]);
  useEffect(() => {
    if (open && !source && templates.data?.[0]) setSource(`t:${templates.data[0].id}`);
  }, [open, source, templates.data]);

  const options = [
    ...(templates.data ?? []).map((t) => ({ id: `t:${t.id}`, label: t.name, hint: "Template" })),
    ...(layouts.data ?? []).map((l) => ({ id: `l:${l.slug}`, label: `A copy of ${l.name}`, hint: "Layout" })),
  ];

  const create = async () => {
    setBusy(true);
    try {
      const [kind, id] = [source!.slice(0, 1), source!.slice(2)];
      const made = await api.createLayout({
        name: name.trim(),
        from: kind === "t" ? { template: Number(id) } : { layout: id },
      });
      void invalidateLayouts();
      // In the sheet's own place: closing it first is a step back, which would take this one back.
      navigate(`/layouts/${encodeURIComponent(made.slug)}`, { viewTransition: true, replace: true });
    } catch (e) {
      setErr(errorMessage(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <Sheet
      open={open}
      onClose={onClose}
      closeOnBack={false}
      title="New layout"
      dirty={!!name}
      onSubmit={() => void create()}
      footer={
        <Button type="submit" className="w-full" disabled={!name.trim() || !source || busy}>
          Create
        </Button>
      }
    >
      <div className="grid gap-4">
        <TextField label="Name" placeholder="Kitchen" value={name} onChange={(e) => setName(e.target.value)} error={err} />
        <Select label="Start from" value={source} onChange={setSource} options={options} />
      </div>
    </Sheet>
  );
}
