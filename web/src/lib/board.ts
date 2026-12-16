/**
 * A board of symbols (MARKETS, MONEY): what may go on it, and a quote in words. Every number
 * carries its time; a symbol with no reading says so rather than showing a made-up figure.
 */
import type { SymbolHit } from "../api/types";
import { dayKey } from "./format";

export function addToBoard(list: string[], symbol: string, max: number): { list: string[] } | { error: string } {
  if (list.includes(symbol)) return { error: "Already on board" };
  if (list.length >= max) return { error: "Board is full" };
  return { list: [...list, symbol] };
}

const num = (v: number) =>
  new Intl.NumberFormat("en-GB", { minimumFractionDigits: 2, maximumFractionDigits: 2 }).format(v);

const hm = (ms: number) =>
  new Intl.DateTimeFormat("en-GB", { hour: "2-digit", minute: "2-digit", hourCycle: "h23" }).format(ms);
const dm = (ms: number) => new Intl.DateTimeFormat("en-GB", { day: "numeric", month: "short" }).format(ms);

/** "7,738.99, up 0.21% today, at 17:26"; an earlier day drops "today" and names the day. */
export function quoteWords(q: SymbolHit["quote"] | undefined, now = Date.now()): string {
  if (!q) return "No price yet";
  const at = Date.parse(q.at);
  const today = dayKey(at) === dayKey(now);
  const pct = Math.abs(q.changePct);
  const move = pct < 0.005 ? "flat" : `${q.changePct > 0 ? "up" : "down"} ${num(pct)}%`;
  return `${num(q.price)}, ${move}${today ? " today" : ""}, at ${today ? hm(at) : `${dm(at)}, ${hm(at)}`}`;
}
