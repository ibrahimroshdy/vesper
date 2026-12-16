/**
 * Templates: Vesper default first. New layout from one, apply one to a layout, rename, delete.
 * The built-in one cannot be renamed or deleted. Search and pages in the URL.
 */
import { useEffect, useState } from "react";
import { api, invalidateLayouts, keys, queryClient, useLayouts, useTemplates } from "../api";
import type { TemplateItem } from "../api/types";
import { appliedWords, undoTo } from "../components/use-apply";
import { PictureFailed } from "../components/picture-failed";
import { usePicture } from "../components/use-picture";
import { Button } from "../components/ui/button";
import { useConfirm } from "../components/ui/confirm";
import { TextField } from "../components/ui/field";
import { List, Row } from "../components/ui/list";
import { ListBar, Pager } from "../components/ui/list-controls";
import { Menu } from "../components/ui/menu";
import { Page, Section } from "../components/ui/page";
import { Segmented } from "../components/ui/segmented";
import { Select } from "../components/ui/select";
import { Sheet } from "../components/ui/sheet";
import { ListSkeleton } from "../components/ui/skeleton";
import { EmptyState, ErrorState } from "../components/ui/states";
import { useToast } from "../components/ui/toast";
import { PAGE_SIZE } from "../api/types";
import { errorMessage } from "../lib/errors";
import { when } from "../lib/format";
import { useListState, useUrlDetail } from "../lib/useUrlState";
import { NewLayoutSheet } from "./layouts";

const SPEC = { defaults: { q: "", group: "kind" }, allowed: { group: ["kind", "none"] } };

export default function TemplatesPage() {
  const { state, page, update } = useListState(SPEC);
  const templates = useTemplates();
  const [newFrom, setNewFrom] = useUrlDetail("new");
  const [applying, setApplying] = useUrlDetail("apply");
  const [renaming, setRenaming] = useUrlDetail("rename");
  const toast = useToast();
  const confirm = useConfirm();

  // The hub lists every template at once; search and pages are drawn here, in the URL as everywhere.
  const all = (templates.data ?? []).filter((t) => !state.q || t.name.toLowerCase().includes(state.q.toLowerCase()));
  const slice = all.slice((page - 1) * PAGE_SIZE, page * PAGE_SIZE);
  const groups =
    state.group === "kind"
      ? [
          { title: "Built in", items: slice.filter((t) => t.builtin) },
          { title: "Yours", items: slice.filter((t) => !t.builtin) },
        ].filter((g) => g.items.length)
      : [{ title: null as string | null, items: slice }];

  const remove = async (t: TemplateItem) => {
    if (!(await confirm({ title: `Delete ${t.name}?`, body: "Layouts made from it keep their copy.", confirmLabel: "Delete template", tone: "danger" })))
      return;
    try {
      await api.deleteTemplate(t.id);
      void queryClient.invalidateQueries({ queryKey: keys.templates });
      toast.show(`${t.name} is deleted`);
    } catch (e) {
      toast.show(errorMessage(e), "error");
    }
  };

  return (
    <Page>
      <p className="text-body">Templates are copies to start from. Changing one never changes the layouts made from it.</p>
      <ListBar search={state.q} onSearch={(q) => update({ q })} searchLabel="Search templates">
        <Segmented stretch
          label="Group"
          value={state.group}
          onChange={(v) => update({ group: v })}
          options={[
            { value: "kind", label: "Built in, then yours" },
            { value: "none", label: "No groups" },
          ]}
        />
      </ListBar>
      {templates.isPending ? (
        <ListSkeleton />
      ) : templates.isError ? (
        <ErrorState error={templates.error} onRetry={() => void templates.refetch()} />
      ) : all.length === 0 ? (
        <EmptyState action={<Button variant="secondary" onClick={() => update({ q: "" })}>Clear the search</Button>}>
          No template matches that.
        </EmptyState>
      ) : (
        groups.map((g) => (
          <Section key={g.title ?? "all"} title={g.title ?? undefined}>
            <List label={g.title ?? "Templates"}>
              {g.items.map((t) => (
                <Row
                  key={t.id}
                  leading={<TemplatePicture id={t.id} name={t.name} />}
                  title={t.name}
                  subtitle={t.builtin ? "Today's wall, as Vesper ships it" : `Saved ${when(t.createdAt)}`}
                  trailing={
                    <Menu
                      label={`${t.name} actions`}
                      items={[
                        { id: "new", label: "New layout from this", onSelect: () => setNewFrom(String(t.id)) },
                        { id: "apply", label: "Apply to a layout", onSelect: () => setApplying(String(t.id)) },
                        ...(t.builtin
                          ? []
                          : [
                              { id: "rename", label: "Rename", onSelect: () => setRenaming(String(t.id)) },
                              { id: "delete", label: "Delete", danger: true, onSelect: () => void remove(t) },
                            ]),
                      ]}
                    />
                  }
                />
              ))}
            </List>
          </Section>
        ))
      )}
      <Pager page={page} total={all.length} onPage={(p) => update({ page: p })} noun="templates" />
      <NewLayoutSheet open={!!newFrom} onClose={() => setNewFrom("")} from={newFrom ? `t:${newFrom}` : undefined} />
      <ApplySheet template={templates.data?.find((t) => String(t.id) === applying) ?? null} onClose={() => setApplying("")} />
      <RenameTemplate template={templates.data?.find((t) => String(t.id) === renaming) ?? null} onClose={() => setRenaming("")} />
    </Page>
  );
}

/** A template's thumbnail: the hub's render of it, never a placeholder (spec B2 "Templates"). */
function TemplatePicture({ id, name }: { id: number; name: string }) {
  const pic = usePicture(["template", id], () => api.templatePreview(id));
  return (
    <span className="relative block w-24 overflow-hidden bg-black md:w-32" style={{ aspectRatio: "1280 / 800" }}>
      {pic.url ? (
        <img src={pic.url} alt={`${name}, as a wall draws it`} className="absolute inset-0 h-full w-full object-contain" />
      ) : pic.failed ? (
        <PictureFailed onRetry={pic.retry} />
      ) : (
        <span aria-hidden className="skeleton absolute inset-0 bg-white/10" />
      )}
    </span>
  );
}

function ApplySheet({ template, onClose }: { template: TemplateItem | null; onClose: () => void }) {
  const layouts = useLayouts({});
  const [pick, setPick] = useState<string | null>(null);
  const toast = useToast();
  useEffect(() => setPick(null), [template]);
  const go = async () => {
    const l = layouts.data?.items.find((x) => x.slug === pick);
    if (!template || !l) return;
    try {
      const ans = await api.applyTemplate(template.id, l.slug);
      void invalidateLayouts();
      onClose();
      toast.show(appliedWords(ans.appliedTo), "ok", {
        action: {
          label: "Undo",
          onClick: () =>
            void undoTo(l.slug, l.rev)
              .then(() => {
                toast.show("Undone");
                return invalidateLayouts();
              })
              .catch((e) => toast.show(errorMessage(e), "error")),
        },
      });
    } catch (e) {
      toast.show(errorMessage(e), "error");
    }
  };
  return (
    <Sheet
      open={!!template}
      onClose={onClose}
      closeOnBack={false}
      title={`Apply ${template?.name ?? ""}`}
      footer={
        <Button className="w-full" disabled={!pick} onClick={() => void go()}>
          Apply
        </Button>
      }
    >
      <div className="grid gap-3">
        <p className="text-body">The layout becomes a copy of this template, as a new version. Undo brings it back.</p>
        <Select label="Layout" value={pick} onChange={setPick} options={(layouts.data?.items ?? []).map((l) => ({ id: l.slug, label: l.name }))} />
      </div>
    </Sheet>
  );
}

function RenameTemplate({ template, onClose }: { template: TemplateItem | null; onClose: () => void }) {
  const [name, setName] = useState("");
  const [err, setErr] = useState<string | null>(null);
  const toast = useToast();
  useEffect(() => {
    setName(template?.name ?? "");
    setErr(null);
  }, [template]);
  const go = async () => {
    try {
      await api.renameTemplate(template!.id, name.trim());
      void queryClient.invalidateQueries({ queryKey: keys.templates });
      toast.show(`Renamed to ${name.trim()}`);
      onClose();
    } catch (e) {
      setErr(errorMessage(e));
    }
  };
  return (
    <Sheet
      open={!!template}
      onClose={onClose}
      closeOnBack={false}
      title="Rename template"
      dirty={!!template && name !== template.name}
      footer={
        <Button className="w-full" disabled={!name.trim() || name === template?.name} onClick={() => void go()}>
          Apply
        </Button>
      }
    >
      <TextField label="Name" value={name} onChange={(e) => setName(e.target.value)} error={err} />
    </Sheet>
  );
}
