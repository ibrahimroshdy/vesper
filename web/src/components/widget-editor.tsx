/**
 * One region's widget, edited (spec B2 "Widget sheet"; the Widget and DeskScreen mockups): the
 * draft drawn by the hub, with what it changes outlined and the live picture under a hold; the
 * widget's options as typed controls (components/options); "Put another widget here" lists the
 * widgets that fit the region's size; Cancel, and Apply, which goes live with Undo. The same
 * body is a bottom sheet on a phone and the right pane of the three-pane editor on a desktop.
 */
import { useCallback, useEffect, useMemo, useState } from "react";
import { api, SIGNED_OUT } from "../api";
import type { Catalog, Layout, LayoutDetail } from "../api/types";
import { standsFor } from "../lib/calendar";
import { summary } from "../lib/diff";
import { usePosterColour } from "../lib/poster-colour";
import { rebase, same } from "../lib/rebase";
import { cn, plural } from "../lib/utils";
import { isInherited, resolveScreen, valueOn, widgetsFitting, withOption, withWidget } from "../lib/widgets";
import { Check } from "./icons";
import { OptionControl } from "./options/option-control";
import { ScreenPicture } from "./screen-picture";
import { Button, PlainButton } from "./ui/button";
import { Sheet } from "./ui/sheet";
import { usePicture } from "./use-picture";
import { useApply } from "./use-apply";
import { useSymbolNames } from "./use-symbol-names";
import { WidgetIcon } from "./widget-icons";

export interface Applied {
  rev: number;
  before: number;
  layout: Layout;
}

interface Edit {
  /** Which part of which screen: another one starts clean. */
  key: string;
  /** The layout the edit was made on, and what it made of it. */
  base: Layout;
  mine: Layout;
}

const KEPT = "vesper.edit";

/** An edit the end of the session cut short, once, for the same part. */
function kept(key: string): Edit | null {
  try {
    const e = JSON.parse(sessionStorage.getItem(KEPT) ?? "null") as Edit | null;
    return e && e.key === key ? e : null;
  } catch {
    return null;
  }
}

/**
 * The change being made to one part (`part`, "" while none is open), always on the newest layout:
 * what someone else applies meanwhile shows under it and is sent back as they left it.
 */
export function useWidgetDraft(detail: LayoutDetail, catalog: Catalog, screen: string, part: string) {
  const key = part && `${detail.slug}/${screen}/${part}`;
  const [edit, setEdit] = useState<Edit | null>(() => kept(key));
  const mine = key && edit?.key === key ? edit : null;
  // A part that closed or changed leaves nothing for the next time it opens.
  useEffect(() => {
    setEdit((e) => (e && e.key !== key ? null : e));
    sessionStorage.removeItem(KEPT);
  }, [key]);

  const draft = useMemo(() => (mine ? rebase(catalog, mine.base, mine.mine, detail.layout) : detail.layout), [catalog, mine, detail.layout]);
  const dirty = useMemo(() => !!mine && !same(draft, detail.layout), [mine, draft, detail.layout]);
  const setDraft = useCallback((l: Layout) => setEdit({ key, base: detail.layout, mine: l }), [key, detail.layout]);
  const drop = useCallback(() => setEdit(null), []);

  useEffect(() => {
    if (!mine) return; // Not `dirty`: an apply on its way already shows as applied.
    const keep = () => sessionStorage.setItem(KEPT, JSON.stringify(mine));
    window.addEventListener(SIGNED_OUT, keep);
    return () => window.removeEventListener(SIGNED_OUT, keep);
  }, [mine]);
  return { draft, setDraft, dirty, drop };
}

/** Someone else's change came first: the edit is still here, on top of theirs now. */
export const NOT_YET = "Not applied yet. Your change sits on the latest now: press Apply again.";

/** The applied-to words on the button: "Apply to 1 wall", or "Apply" when no wall uses it. */
export const applyWords = (walls: number) => (walls ? `Apply to ${plural(walls, "wall")}` : "Apply");

export function WidgetEditor({
  detail,
  catalog,
  screen,
  region,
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
  region: string;
  draft: Layout;
  setDraft: (l: Layout) => void;
  dirty: boolean;
  /** The desktop's right pane: no picture (the centre shows it), its own footer. Else a sheet. */
  pane?: boolean;
  onCancel: () => void;
  onApplied: (a: Applied) => void;
}) {
  // Keyed by region: another part starts with its own state (swap mode, the active option).
  return <EditorBody key={region} {...{ detail, catalog, screen, region, draft, setDraft, dirty, pane, onCancel, onApplied }} />;
}

function EditorBody({
  detail,
  catalog,
  screen,
  region,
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
  region: string;
  draft: Layout;
  setDraft: (l: Layout) => void;
  dirty: boolean;
  pane?: boolean;
  onCancel: () => void;
  onApplied: (a: Applied) => void;
}) {
  const [swap, setSwap] = useState(false);
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);
  const [active, setActive] = useState<string | null>(null);
  const apply = useApply(detail.slug);
  const colour = usePosterColour(catalog);
  const symbolName = useSymbolNames();

  const s = resolveScreen(draft, catalog, screen);
  const r = s?.regions.find((x) => x.region.id === region);
  const live = usePicture(["preview", detail.slug, screen, JSON.stringify(detail.layout)], () => api.preview(detail.slug, detail.layout, { screen }), !pane);
  const after = usePicture(
    ["draft", detail.slug, screen, detail.rev, JSON.stringify(draft)],
    () => api.previewChanged(detail.slug, draft, { screen, before: detail.rev }),
    !pane,
  );
  if (!s || !r)
    return pane ? (
      <p className="p-5 text-body">This part is not on the screen any more.</p>
    ) : (
      <Sheet open onClose={onCancel} closeOnBack={false} title="Gone">
        <p className="text-body">This part is not on the screen any more.</p>
      </Sheet>
    );
  const def = r.def;
  const other = standsFor(draft, catalog, screen, r.spec.kind);
  const activeOpt = def?.options.find((o) => o.key === active);
  const lit = activeOpt ? (activeOpt.affects === "self" ? [region] : activeOpt.affects) : [];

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
          alt={`${s.name} with these changes`}
          dashed={after.changed}
          hotspots={[]}
          lit={lit}
          badge={<span className="bg-yellow px-2 py-0.5 text-label text-ink">{dirty ? "After" : "Now"}</span>}
          footer={<p className="text-small font-bold text-mute">Hold the picture for before.</p>}
        />
      )}
      {swap ? (
        <section className="grid gap-2" aria-label="Widgets that fit here">
          <h3 className="text-label">Put here</h3>
          <ul className="border-t-2 border-ink">
            {widgetsFitting(catalog, r.region.size).map((w) => (
              <li key={w.kind} className="border-b-2 border-ink">
                <PlainButton
                  aria-pressed={w.kind === r.spec.kind}
                  onClick={() => {
                    if (w.kind !== r.spec.kind) setDraft(withWidget(draft, catalog, screen, region, w.kind));
                    setSwap(false);
                  }}
                  className="flex min-h-[52px] w-full items-center gap-3 py-2 hover:bg-ink/5"
                >
                  <WidgetIcon id={w.icon} className="h-5 w-5 shrink-0" />
                  <span className="min-w-0 flex-1 text-body font-bold">{w.name}</span>
                  {w.kind === r.spec.kind && <Check className="h-5 w-5 shrink-0" />}
                </PlainButton>
              </li>
            ))}
          </ul>
          <div>
            <Button variant="secondary" small onClick={() => setSwap(false)}>
              Keep {def?.name ?? "this"}
            </Button>
          </div>
        </section>
      ) : (
        <>
          {other && <p className="text-body">{other}: this layout's daily rhythm is not prayer times.</p>}
          {def ? (
            def.options.map((o) => (
              <OptionControl
                key={`${r.spec.kind}.${o.key}`}
                o={o}
                value={valueOn(draft, screen, o, r.spec)}
                inherited={isInherited(o, r.spec)}
                onChange={(v) => setDraft(withOption(draft, catalog, screen, region, o.key, v))}
                onFocus={() => setActive(o.key)}
                ctx={{ layout: draft, catalog, screen, screenName: s.name, size: r.region.size, def, colour, symbolName }}
              />
            ))
          ) : (
            <p className="text-body">The hub does not know this widget. Put another one here.</p>
          )}
          {def && def.options.length === 0 && <p className="text-body text-mute">{def.name} has nothing to set.</p>}
          <PlainButton onClick={() => setSwap(true)} className="flex min-h-[44px] items-center gap-2 text-body font-bold">
            <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.2" strokeLinecap="square" aria-hidden>
              <path d="M4 7h13l-3-3M20 17H7l3 3" />
            </svg>
            Put another widget here
          </PlainButton>
        </>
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
            <span>{def?.name ?? r.spec.kind}</span>{" "}
            <span className="text-small font-bold text-white">
              {s.name}, part {r.number}
            </span>
          </span>
        }
        footer={footer}
      >
        {body}
      </Sheet>
    );
  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className={cn("min-h-0 flex-1 overflow-y-auto overscroll-contain p-5")}>
        <p className="text-small font-bold text-mute">Part {r.number}</p>
        <h2 className="text-display font-black">{def?.name ?? r.spec.kind}</h2>
        <div className="mt-4">{body}</div>
      </div>
      <div className="shrink-0 border-t-2 border-ink p-4">{footer}</div>
    </div>
  );
}
