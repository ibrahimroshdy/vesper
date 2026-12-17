/**
 * The top bar, edited (spec "Date and time and the top bar"; decision D35): the `top-bar`
 * widget's options from the catalog, drawn by the same option controls as any widget's, with the
 * hub's picture of the draft above them on a phone (the centre shows it on a desktop). The bar is
 * on every screen, so its options are the layout's (`bar`): a change shows on every screen.
 * Cancel, and Apply, live with Undo, as every widget sheet (D17).
 */
import { useState } from "react";
import { api } from "../api";
import type { Catalog, Layout, LayoutDetail, OptionSpec, Place, WidgetDef } from "../api/types";
import { BAR, TOP_BAR } from "../lib/datetime";
import { summary } from "../lib/diff";
import { usePosterColour } from "../lib/poster-colour";
import { checkOption, inheritedValue, optionValue } from "../lib/widgets";
import { OptionControl } from "./options/option-control";
import { ScreenPicture } from "./screen-picture";
import { Button } from "./ui/button";
import { Sheet } from "./ui/sheet";
import { useApply } from "./use-apply";
import { usePicture } from "./use-picture";
import { useSymbolNames } from "./use-symbol-names";
import { type Applied, applyWords, NOT_YET } from "./widget-editor";

export const barDef = (cat: Catalog): WidgetDef | undefined => cat.widgets.find((w) => w.kind === TOP_BAR);

const spec = (l: Layout) => ({ kind: TOP_BAR, options: (l.bar ?? {}) as Record<string, unknown> });

/** An option's value in force on the bar: its own, its default, or the layout's. */
export const barValue = (l: Layout, o: OptionSpec) => optionValue(o, spec(l), inheritedValue(l, "now", o));

/** The bar with one option changed; `null` unsets it. */
export function withBarOption(l: Layout, key: string, v: unknown): Layout {
  const bar = { ...(l.bar ?? {}) };
  if (v === null || v === undefined) delete bar[key];
  else bar[key] = v;
  const { bar: _old, ...rest } = l;
  return Object.keys(bar).length === 0 ? rest : { ...rest, bar };
}

/** What the bar shows, in words, for the row under the picture. */
export function barChips(l: Layout, def: WidgetDef): string[] {
  const v = (k: string) => {
    const o = def.options.find((x) => x.key === k);
    return o ? barValue(l, o) : undefined;
  };
  const out: string[] = [];
  if (v("clock") === true) out.push(v("seconds") === true ? "Clock with seconds" : "Clock");
  if (v("date") === true) out.push("Date");
  const second = v("secondClock") as Place | null;
  if (second) out.push(second.name);
  const left = v("left");
  out.push(left === "wall" ? "Wall's name" : left === "screen" ? "Screen's name" : "Vesper");
  return out;
}

export function BarEditor({
  detail,
  catalog,
  screen,
  draft,
  setDraft,
  dirty,
  pane,
  onCancel,
  onApplied,
}: {
  detail: LayoutDetail;
  catalog: Catalog;
  screen: string;
  draft: Layout;
  setDraft: (l: Layout) => void;
  dirty: boolean;
  pane?: boolean;
  onCancel: () => void;
  onApplied: (a: Applied) => void;
}) {
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);
  const apply = useApply(detail.slug);
  const colour = usePosterColour(catalog);
  const symbolName = useSymbolNames();
  const def = barDef(catalog);
  const live = usePicture(["preview", detail.slug, screen, JSON.stringify(detail.layout)], () => api.preview(detail.slug, detail.layout, { screen }), !pane);
  const after = usePicture(
    ["draft", detail.slug, screen, detail.rev, JSON.stringify(draft)],
    () => api.previewChanged(detail.slug, draft, { screen, before: detail.rev }),
    !pane,
  );

  const go = async () => {
    setBusy(true);
    setErr(null);
    const res = await apply(detail, draft, summary(detail.layout, draft, catalog));
    setBusy(false);
    if (res.ok) onApplied({ rev: res.rev, before: res.before, layout: draft });
    else setErr(res.conflict ? NOT_YET : res.message);
  };

  const body = (
    <div className="grid gap-5">
      {!pane && (
        <ScreenPicture
          src={after.url}
          before={live.url}
          alt="The screen with this top bar"
          dashed={after.changed}
          hotspots={[]}
          lit={[]}
          badge={<span className="bg-yellow px-2 py-0.5 text-label text-ink">{dirty ? "After" : "Now"}</span>}
          footer={<p className="text-small font-bold text-mute">Hold the picture for before.</p>}
        />
      )}
      <p className="text-small font-bold text-mute">On every screen: a change here shows on all of them.</p>
      {def ? (
        def.options.map((o) => (
          <OptionControl
            key={o.key}
            o={o}
            value={barValue(draft, o)}
            inherited={!!o.inherit && (draft.bar ?? {})[o.key] == null}
            onChange={(v) => {
              if (checkOption(o, v) === null) setDraft(withBarOption(draft, o.key, v));
            }}
            ctx={{ layout: draft, catalog, screen, screenName: "Top bar", size: "strip", def, colour, symbolName }}
          />
        ))
      ) : (
        <p className="text-body">This hub has no top bar to set.</p>
      )}
    </div>
  );

  const footer = (
    <div className="grid gap-2">
      {err && <p className="text-small font-bold text-hot">{err}</p>}
      <div className="flex gap-2">
        <Button variant="secondary" className="flex-1" onClick={onCancel}>
          Cancel
        </Button>
        <Button className="flex-[2]" disabled={!dirty || busy} onClick={() => void go()}>
          {busy ? "Applying" : applyWords(detail.walls.length)}
        </Button>
      </div>
    </div>
  );

  if (!pane)
    return (
      <Sheet
        open
        onClose={onCancel}
        closeOnBack={false}
        dirty={dirty}
        title={
          <span className="grid">
            <span>Top bar</span> <span className="text-small font-bold text-white">On every screen</span>
          </span>
        }
        footer={footer}
      >
        {body}
      </Sheet>
    );
  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="min-h-0 flex-1 overflow-y-auto overscroll-contain p-5">
        <p className="text-small font-bold text-mute">On every screen</p>
        <h2 className="text-display font-black">Top bar</h2>
        <div className="mt-4">{body}</div>
      </div>
      <div className="shrink-0 border-t-2 border-ink p-4">{footer}</div>
    </div>
  );
}

export { BAR };
