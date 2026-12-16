/** The Vesper mark (assets/brand/vesper-mono.svg geometry): the evening star over a setting sun. */
export function Mark({ size = 28, className }: { size?: number; className?: string }) {
  return (
    <svg viewBox="0 0 64 64" width={size} height={size} fill="currentColor" aria-hidden className={className}>
      <path d="M13 45a19 19 0 0 1 38 0z" />
      <rect x="6" y="48" width="52" height="3" />
      <rect x="14" y="54" width="36" height="3" />
      <rect x="22" y="60" width="20" height="3" />
      <path d="M46 5 48.26 12.74 56 15 48.26 17.26 46 25 43.74 17.26 36 15 43.74 12.74Z" />
    </svg>
  );
}
