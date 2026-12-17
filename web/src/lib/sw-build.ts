/**
 * The build step behind "A new version is ready" (vite.config.ts): a browser looks for a new
 * service worker by comparing sw.js byte for byte, so a release that changed only the panel's
 * other files was never announced. The name of every built file carries its contents' hash, so
 * their list names the build.
 */
import { createHash } from "node:crypto";

export const BUILD_MARK = "@@BUILD@@";

export function stampWorker(source: string, files: string[]): string {
  if (source.split(BUILD_MARK).length !== 2) throw new Error(`sw.js must hold ${BUILD_MARK} once`);
  return source.replace(BUILD_MARK, createHash("sha256").update([...files].sort().join("\n")).digest("hex").slice(0, 12));
}
