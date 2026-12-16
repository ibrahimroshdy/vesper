/** The countdown ring (spec B4): how much of a screen's dwell is left, as a square-capped arc. */
export function Ring({ left, of, size = 16 }: { left: number; of: number; size?: number }) {
  const r = 9;
  const c = 2 * Math.PI * r;
  const done = of > 0 ? Math.min(1, Math.max(0, 1 - left / of)) : 0;
  return (
    <svg width={size} height={size} viewBox="0 0 24 24" aria-hidden className="shrink-0">
      <circle cx="12" cy="12" r={r} fill="none" stroke="rgb(var(--mute))" strokeWidth="3" />
      <circle
        cx="12"
        cy="12"
        r={r}
        fill="none"
        stroke="rgb(var(--accent))"
        strokeWidth="3"
        strokeDasharray={`${c * (1 - done)} ${c}`}
        transform="rotate(-90 12 12)"
      />
    </svg>
  );
}
