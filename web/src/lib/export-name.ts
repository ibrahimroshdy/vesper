/**
 * The export's file name: the hub's own (`vesper-export-DATE.yaml`, its Content-Disposition), so
 * a download never takes the nightly backup's name (`vesper-DATE.yaml`). When the hub says
 * nothing, the same form with today's date here.
 */
export function exportFileName(disposition: string | null, now: Date): string {
  const m = disposition?.match(/filename\*?=(?:"([^"]+)"|([^;\s]+))/i);
  const given = (m?.[1] ?? m?.[2] ?? "").split(/[\\/]/).pop()?.trim();
  if (given) return given;
  const day = `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, "0")}-${String(now.getDate()).padStart(2, "0")}`;
  return `vesper-export-${day}.yaml`;
}
