/**
 * What the panel's Add a screen says. A installed screen installs with `curl HUB/install | sudo sh`,
 * which only works when the hub knows the address screens reach it at (`VESPER_HUB_URL`, sent
 * as the catalog's `hub.hubUrl`): without it the panel says how to set it instead of showing a
 * command that cannot work. A browser screen needs no install and no screen address: the whole
 * `/display` link, at the screen address when there is one, else at this panel's own address.
 */
export type AddScreen =
  | { kind: "ready"; install: string; display: string }
  | { kind: "no-address"; display: string };

const bare = (u: string) => u.trim().replace(/\/+$/, "");

/** `hubUrl` is the catalog's `hub.hubUrl`: `null` when the hub has none, `undefined` from a hub too old to say. */
export function addScreen(origin: string, hubUrl: string | null | undefined): AddScreen {
  const here = bare(origin);
  if (hubUrl === null) return { kind: "no-address", display: `${here}/display` };
  const hub = bare(hubUrl || here);
  return { kind: "ready", install: `curl -fsSL ${hub}/install | sudo sh`, display: `${hub}/display` };
}
