/** The screen's renderer (crates/vesper-demo, WebAssembly): a `Picture` in, a BMP out. */
import type { Picture } from "../mock/hub";

interface Renderer {
  memory: WebAssembly.Memory;
  take(len: number): number;
  draw(at: number, len: number): number;
  drawn(): number;
}

export function drawWith(exports: WebAssembly.Exports): (p: Picture) => Uint8Array<ArrayBuffer> {
  const r = exports as unknown as Renderer;
  return ({ at, ...p }) => {
    const ask = new TextEncoder().encode(JSON.stringify({ ...p, at: at / 1000 }));
    const to = r.take(ask.length);
    new Uint8Array(r.memory.buffer, to, ask.length).set(ask);
    const from = r.draw(to, ask.length);
    // A copy: the renderer draws the next picture in the same place.
    const out = new Uint8Array(r.memory.buffer, from, r.drawn()).slice();
    if (out[0] !== 0x42 || out[1] !== 0x4d) throw new Error(new TextDecoder().decode(out));
    return out;
  };
}
