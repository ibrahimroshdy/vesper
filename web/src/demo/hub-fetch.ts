/**
 * The demo's way to a hub: the example hub in this page's memory (`hub.ts`), its pictures drawn by
 * the screen's own renderer. Nothing leaves the browser, and a reload starts it over.
 */
import { MOCK_PASSWORD } from "../mock/seed";
import { drawWith } from "./draw";
import { demoHub } from "./hub";
import wasm from "./vesper_demo.wasm?url";

let hub: Promise<typeof fetch> | undefined;

export const hubFetch: typeof fetch = async (input, init) => {
  hub ??= startHub();
  const to = await hub;
  // Any password signs in again: there is nobody to keep out.
  if (String(input).endsWith("/auth/login")) return to(input, { ...init, body: JSON.stringify({ password: MOCK_PASSWORD }) });
  return to(input, init);
};

async function startHub(): Promise<typeof fetch> {
  const bytes = await fetch(wasm);
  if (!bytes.ok) throw new Error("The demo's renderer did not load");
  const { instance } = await WebAssembly.instantiate(await bytes.arrayBuffer(), {});
  return demoHub(drawWith(instance.exports));
}
