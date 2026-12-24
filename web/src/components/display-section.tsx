/**
 * A screen's display (spec "display fit"): what the screen read about it, in plain words, and how it
 * drives it. Mode (a list, "Best for this display" first), Turn upside down, Text size (100, 115,
 * 130) apply at once with Undo (D9). Fit edges starts the screen's calibration card and opens a
 * sheet with the live mirror at the screen's real shape, the safe area outlined, and four
 * steppers that bring each edge in by half a percent; Done ends the calibration.
 *
 * A browser screen (spec "browser screens", D37) says what the device is and how it is doing
 * ("Chrome 38 on webOS TV"; "1920 x 1080, 60 Hz, 1 picture a second, full screen, kept awake by
 * video"), lists every reading it sent, and offers Picture size in the place of Mode.
 */
import { useEffect, useRef, useState } from "react";
import { api, keys, queryClient } from "../api";
import type { DisplayInfo, Edges, PatchScreenBody, RenderSize, TextScale, ScreenSummary } from "../api/types";
import { browserFacts, browserLine, browserRows, isBrowserScreen, renderSizeOf, renderSizeOptions, renderSizeWords } from "../lib/browser-screen";
import { errorMessage } from "../lib/errors";
import {
  allSame,
  canChooseMode,
  DEFAULT_SETTINGS,
  detectedLine,
  EDGE_MAX,
  EDGE_STEP,
  modeId,
  modeLabel,
  modeOf,
  modeOptions,
  safeAreaStyle,
  scaleWords,
  displaySize,
  SIDES,
  type Side,
  sourceLine,
  TEXT_SCALES,
  withEdge,
} from "../lib/display-fit";
import { useUrlDetail } from "../lib/useUrlState";
import { LivePicture } from "./mirror";
import { Button } from "./ui/button";
import { ChipButton } from "./ui/chip";
import { Section } from "./ui/page";
import { Select } from "./ui/select";
import { Sheet } from "./ui/sheet";
import { Stepper } from "./ui/stepper";
import { useToast } from "./ui/toast";
import { Toggle } from "./ui/toggle";

const SIDE_WORDS: Record<Side, string> = { top: "Top", right: "Right", bottom: "Bottom", left: "Left" };

/** Save `body` and put the answer where every page reads the screen. */
async function save(slug: string, body: PatchScreenBody): Promise<ScreenSummary> {
  const w = await api.patchScreen(slug, body);
  queryClient.setQueryData<ScreenSummary>([...keys.screens, "one", slug], w);
  void queryClient.invalidateQueries({ queryKey: keys.screens });
  return w;
}

/** Edges in words for the section's line: "Edge to edge", "2.5 % in", "Top 1 %, left 2 %". */
export function edgesWords(e: Edges): string {
  if (SIDES.every((s) => e[s] === 0)) return "Edge to edge";
  if (allSame(e)) return `${e.top} % in on every side`;
  return SIDES.filter((s) => e[s] > 0)
    .map((s, i) => `${i === 0 ? SIDE_WORDS[s] : SIDE_WORDS[s].toLowerCase()} ${e[s]} %`)
    .join(", ");
}

export function DisplaySection({ w }: { w: ScreenSummary }) {
  const toast = useToast();
  const [fit, setFit] = useUrlDetail("fit");
  const s = w.displaySettings ?? DEFAULT_SETTINGS;
  const d = w.display;

  /** A direct change: saved at once, a toast with Undo back to what it was (D9). */
  const apply = async (body: PatchScreenBody["display"], words: string) => {
    // The whole of what it was, the picture size named even at its default (the hub leaves it
    // out then, and a PATCH only changes the keys it names).
    const before: PatchScreenBody["display"] = isBrowserScreen(d) ? { ...s, renderSize: renderSizeOf(s) } : s;
    try {
      await save(w.slug, { display: body });
      toast.show(`${words}, on ${w.name}`, "ok", {
        action: {
          label: "Undo",
          onClick: () =>
            void save(w.slug, { display: before })
              .then(() => toast.show("Undone"))
              .catch((e) => toast.show(errorMessage(e), "error")),
        },
      });
    } catch (e) {
      toast.show(errorMessage(e), "error");
    }
  };

  const source = sourceLine(d);
  const options = modeOptions(d).map((o) => ({ id: o.id, label: o.label, hint: o.hint }));
  const browser = isBrowserScreen(d) && d?.browser ? d : null;
  return (
    <Section title="Display" id="display">
      <div className="grid gap-4 border-2 border-ink bg-paper p-4">
        {browser ? (
          <BrowserDetected d={browser} />
        ) : (
          <div className="grid gap-0.5" data-detected="">
            <span className="text-label text-mute">{d ? "Detected" : "Detected size"}</span>
            <span className="text-title font-black">{detectedLine(w)}</span>
            {source && <span className="text-small font-bold text-mute">{source}</span>}
            {!d && <span className="text-small font-bold text-mute">The screen has not said more about its display yet</span>}
            {d?.fallback && <p className="text-small font-bold text-hot">{d.fallback}</p>}
          </div>
        )}
        {isBrowserScreen(d) ? (
          <div className="grid gap-1">
            <Select
              label="Picture size"
              value={renderSizeOf(s)}
              options={renderSizeOptions(d).map((o) => ({ id: o.id, label: o.label, hint: o.hint }))}
              onChange={(id) => id !== renderSizeOf(s) && void apply({ renderSize: id as RenderSize }, renderSizeWords(id as RenderSize))}
            />
            <span className="text-small text-mute">Fewer pixels draw faster on a slow TV. The picture always fills the screen.</span>
          </div>
        ) : canChooseMode(d) ? (
          <Select
            label="Mode"
            value={s.mode ? modeId(s.mode) : "auto"}
            options={options}
            onChange={(id) => {
              const m = modeOf(d, id);
              void apply({ mode: m }, m ? `Mode ${modeLabel(m)}` : "Mode: best for this display");
            }}
          />
        ) : (
          <p className="text-small font-bold text-mute">This display sets its own mode</p>
        )}
        <Toggle
          label="Turn upside down"
          hint="For a screen hung the other way up"
          on={s.rotate === 180}
          onChange={(on) => void apply({ rotate: on ? 180 : 0 }, on ? "Upside down" : "The right way up")}
        />
        <div role="group" aria-label="Text size" className="grid gap-2">
          <span className="grid">
            <span className="text-body font-bold text-ink">Text size</span>
            <span className="text-small text-mute">Bigger for far away</span>
          </span>
          <div className="flex flex-wrap gap-1.5">
            {TEXT_SCALES.map((t: TextScale) => (
              <ChipButton
                key={t}
                current={s.textScale === t}
                onClick={() => t !== s.textScale && void apply({ textScale: t }, `Text ${scaleWords(t)}`)}
                className="min-w-[72px] flex-1 justify-center sm:flex-none"
              >
                {scaleWords(t)}
              </ChipButton>
            ))}
          </div>
        </div>
        <div className="flex flex-wrap items-center justify-between gap-3">
          <span className="grid">
            <span className="text-body font-bold text-ink">Edges</span>
            <span className="text-small text-mute">{edgesWords(s.edges)}</span>
          </span>
          <Button variant="secondary" onClick={() => setFit("1")}>
            Fit edges
          </Button>
        </div>
      </div>
      <FitSheet open={!!fit} onClose={() => setFit("")} w={w} />
    </Section>
  );
}

/** What a browser screen said about itself: the device, one line of how it is doing, every reading. */
function BrowserDetected({ d }: { d: DisplayInfo }) {
  const b = d.browser ?? {};
  return (
    <div className="grid gap-3" data-detected="">
      <div className="grid gap-0.5">
        <span className="text-label text-mute">Detected</span>
        <span className="text-title font-black">{browserLine(b)}</span>
        <span className="text-body font-bold text-ink">{browserFacts(d)}</span>
        {b.wake === "none" && (
          <p className="text-small font-bold text-hot">Nothing keeps this screen awake, so it may sleep. Tap the screen once to start.</p>
        )}
      </div>
      <dl aria-label="About this screen" className="grid grid-cols-[auto_minmax(0,1fr)] gap-x-4 gap-y-1">
        {browserRows(d).map((r) => (
          <div key={r.label} className="contents">
            <dt className="text-small text-mute">{r.label}</dt>
            <dd className="text-small font-bold text-ink">{r.value}</dd>
          </div>
        ))}
      </dl>
      {b.userAgent && (
        <p className="grid gap-0.5">
          <span className="text-label text-mute">The browser's own words</span>
          <span className="break-all text-small text-mute">{b.userAgent}</span>
        </p>
      )}
    </div>
  );
}

/**
 * Fitting the edges: the screen shows its calibration card while this is open (started on open,
 * ended on Done or close); the mirror is the screen's live picture at its real shape with the safe
 * area outlined; each stepper moves one edge by half a percent and saves at once, so the card on
 * the screen and the mirror follow within a second.
 */
function FitSheet({ open, onClose, w }: { open: boolean; onClose: () => void; w: ScreenSummary }) {
  const toast = useToast();
  const s = w.displaySettings ?? DEFAULT_SETTINGS;
  const [edges, setEdges] = useState<Edges>(s.edges);
  const [same, setSame] = useState(allSame(s.edges) && s.edges.top > 0);
  const started = useRef(false);
  const size = displaySize(w);

  // Open: the screen shows its calibration card. Closed by Done, the scrim or Back: it goes back
  // to its rotation.
  useEffect(() => {
    const put = (x: ScreenSummary) => queryClient.setQueryData<ScreenSummary>([...keys.screens, "one", w.slug], x);
    if (open && !started.current) {
      started.current = true;
      setEdges(s.edges);
      api
        .calibrate(w.slug)
        .then(put)
        .catch((e) => toast.show(errorMessage(e), "error"));
    } else if (!open && started.current) {
      started.current = false;
      api
        .stopCalibrate(w.slug)
        .then(put)
        .catch(() => undefined);
    }
  }, [open, w.slug, s.edges, toast]);

  const move = (side: Side, value: number) => {
    const next = withEdge(edges, side, value, same);
    setEdges(next);
    save(w.slug, { display: { edges: next } }).catch((e) => toast.show(errorMessage(e), "error"));
  };

  const sameOn = (on: boolean) => {
    setSame(on);
    if (on && !allSame(edges)) move("top", Math.max(...SIDES.map((x) => edges[x])));
  };

  return (
    <Sheet
      open={open}
      onClose={onClose}
      closeOnBack={false}
      wide
      title="Fit edges"
      footer={
        <Button className="w-full" onClick={onClose}>
          Done
        </Button>
      }
    >
      <div className="grid gap-4">
        {/* The mirror stays in view while the edges move under it. */}
        <div className="sticky -top-4 z-10 -mx-4 -mt-4 bg-paper px-4 pb-2 pt-4">
          <div className="relative bg-black" data-fit-mirror="">
            <LivePicture
              fetcher={() => api.mirror(w.slug)}
              alt={`${w.name} while fitting its edges`}
              width={size.width}
              height={size.height}
              deps={[w.slug]}
            />
            <span
              aria-hidden
              data-safe-area=""
              className="pointer-events-none absolute border-2 border-dashed border-yellow outline outline-2 outline-black"
              style={safeAreaStyle(edges)}
            />
            <span className="absolute left-2 top-2 bg-yellow px-2 py-1 text-label text-ink">Live</span>
          </div>
        </div>
        <p className="text-small font-bold text-ink">
          {w.name} shows a card with a bracket in each corner. Bring each edge in until all four corners show on the screen.
        </p>
        <Toggle label="Same on all sides" on={same} onChange={sameOn} />
        <div className="grid gap-x-6 gap-y-3 sm:grid-cols-2">
          {SIDES.map((side) => (
            <div key={side} className="grid gap-1.5">
              <span className="text-small font-bold text-ink">{SIDE_WORDS[side]}</span>
              <Stepper
                label={SIDE_WORDS[side]}
                value={edges[side]}
                min={0}
                max={EDGE_MAX}
                step={EDGE_STEP}
                unit="%"
                onChange={(v) => move(side, v)}
              />
            </div>
          ))}
        </div>
      </div>
    </Sheet>
  );
}
