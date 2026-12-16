/**
 * Whether a drag is under way, for the things that must stand back from one but sit
 * outside its React tree: pull-to-refresh, and a row's own tap. A row's touchend runs
 * before dnd-kit's, so a long press let go on the spot would otherwise open the row.
 */
const SETTLE_MS = 300;

let active = false;
let endedAt = 0;

export function dragStarted(): void {
  active = true;
  document.documentElement.dataset.dragging = "true";
}

export function dragEnded(): void {
  active = false;
  endedAt = Date.now();
  delete document.documentElement.dataset.dragging;
}

/** A drag is on, or ended a moment ago: a touch or click now belongs to it. */
export function dragBusy(): boolean {
  return active || Date.now() - endedAt < SETTLE_MS;
}
