/**
 * Messages in words (D39): how long one has left, which screens it is on, how long the text is
 * as the hub counts it. The hub checks everything again; this only says it early.
 */
import { MESSAGE_TEXT_MAX, MESSAGE_TITLE_MAX, type MessageInfo } from "../api/types";

/** The duration chips: a minute is the hub's default. */
export const DURATIONS: { secs: number; label: string }[] = [
  { secs: 60, label: "1 min" },
  { secs: 300, label: "5 min" },
  { secs: 900, label: "15 min" },
  { secs: 3600, label: "1 h" },
];

/** As the screen draws it: trimmed, every run of spaces and line breaks one space. */
export const squeeze = (s: string) => s.split(/\s+/).filter(Boolean).join(" ");

/** Characters as the hub counts them: code points, after squeezing. */
export const length = (s: string) => [...squeeze(s)].length;

/** Why the text or title cannot be sent yet, in the hub's words, or null. */
export function textProblem(text: string): string | null {
  const n = length(text);
  return n > MESSAGE_TEXT_MAX ? `At most ${MESSAGE_TEXT_MAX} characters; this is ${n}` : null;
}
export function titleProblem(title: string): string | null {
  const n = length(title);
  return n > MESSAGE_TITLE_MAX ? `At most ${MESSAGE_TITLE_MAX} characters; this is ${n}` : null;
}

/** `45 s left`, `4 min left`, `1 h 5 min left`; whole minutes round up, so it never says 0. */
export function leftWords(until: string, now = Date.now()): string {
  const secs = Math.max(0, Math.ceil((Date.parse(until) - now) / 1000));
  if (secs < 60) return `${secs} s left`;
  const mins = Math.ceil(secs / 60);
  if (mins < 60) return `${mins} min left`;
  const h = Math.floor(mins / 60);
  const m = mins % 60;
  return m ? `${h} h ${m} min left` : `${h} h left`;
}

/** `Every screen`, `Kitchen`, `Kitchen and Office`, `Kitchen, Office and Hall`. */
export function screensWords(m: Pick<MessageInfo, "everyScreen" | "screens">): string {
  if (m.everyScreen) return "Every screen";
  const names = m.screens.map((w) => w.name);
  if (names.length <= 1) return names[0] ?? "No screen";
  return `${names.slice(0, -1).join(", ")} and ${names[names.length - 1]}`;
}

/** One line under a message in the list: where, who sent it, how long it has. */
export function messageLine(m: MessageInfo, now = Date.now()): string {
  const from = m.sender === "token" ? "sent with the token" : "sent here";
  return `${screensWords(m)}, ${from}, ${leftWords(m.until, now)}`;
}

/** The hub's answer to a send, in one line for the toast. */
export function sentWords(m: MessageInfo): string {
  const to = m.everyScreen ? "every screen" : screensWords(m);
  const ended = m.ended?.length ?? 0;
  return ended
    ? `Sent to ${to}. The oldest message ended to make room`
    : `Sent to ${to}`;
}
