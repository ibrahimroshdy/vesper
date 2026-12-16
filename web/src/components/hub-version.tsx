/**
 * The Vesper version, said once and quietly (D25): 12 px, on the black rail in white at 60 % (it
 * still clears 4.5:1, tested), on paper in the mute ink. From /api/v1/health; nothing while it
 * loads or when the hub does not say, never a placeholder.
 */
import { useHubVersion } from "../api";
import { hubVersion } from "../lib/format";
import { cn } from "../lib/utils";

export function HubVersion({ onBar, className }: { onBar?: boolean; className?: string }) {
  const v = useHubVersion();
  const words = hubVersion(v.data);
  if (!words) return null;
  return (
    <p data-version="" className={cn("text-label !normal-case !font-medium !tracking-normal", onBar ? "text-white/60" : "text-mute", className)}>
      {words}
    </p>
  );
}
