/**
 * What the panel's Add a wall says. A drawing wall installs with `curl HUB/install | sudo sh`,
 * which only works when the hub knows the address walls reach it at (`VESPER_WALL_URL`, sent
 * as the catalog's `hub.wallUrl`): without it the panel says how to set it instead of showing a
 * command that cannot work. A browser wall needs no install and no wall address: the whole
 * `/display` link, at the wall address when there is one, else at this panel's own address.
 */
export type AddWall =
  | { kind: "ready"; install: string; display: string }
  | { kind: "no-address"; display: string };

const bare = (u: string) => u.trim().replace(/\/+$/, "");

/** `wallUrl` is the catalog's `hub.wallUrl`: `null` when the hub has none, `undefined` from a hub too old to say. */
export function addWall(origin: string, wallUrl: string | null | undefined): AddWall {
  const here = bare(origin);
  if (wallUrl === null) return { kind: "no-address", display: `${here}/display` };
  const hub = bare(wallUrl || here);
  return { kind: "ready", install: `curl -fsSL ${hub}/install | sudo sh`, display: `${hub}/display` };
}
