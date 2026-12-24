/**
 * What the panel's Add a screen says. An installed screen installs with `curl HUB/install | sudo sh`,
 * with the address screens reach the hub at: `VESPER_HUB_URL` (the catalog's `hub.hubUrl`), else this
 * panel's own when a screen can use it, over plain HTTP and not this machine's own name. When
 * neither will do, the panel says how to set it instead of showing a command that cannot work. A browser screen needs no install and no hub address: the whole
 * `/display` link, at the hub address when there is one, else at this panel's own address.
 */
export type AddScreen =
  | { kind: "ready"; install: string; display: string }
  | { kind: "no-address"; display: string };

const bare = (u: string) => u.trim().replace(/\/+$/, "");

/** `hubUrl` is the catalog's `hub.hubUrl`: `null` when the hub has none, `undefined` from a hub too old to say. */
export function addScreen(origin: string, hubUrl: string | null | undefined): AddScreen {
  const here = bare(origin);
  const { protocol, hostname } = new URL(here);
  const own = /^(localhost|.*\.localhost|127\..*|\[::1\])$/.test(hostname);
  if (hubUrl === null && (protocol !== "http:" || own)) return { kind: "no-address", display: `${here}/display` };
  const hub = bare(hubUrl || here);
  return { kind: "ready", install: `curl -fsSL ${hub}/install | sudo sh`, display: `${hub}/display` };
}
