import { isAwaitingSession } from "@/lib/sessionIndicatorState";
import type { ProgramStatusEntry } from "@/stores/programStatus";

const LINE_BREAKS = /\r\n|\r|\u2028|\u2029/g;
// C0 except LF, DEL, C1, bidirectional controls, tags and variation selectors: text a program printed must not
// close the bracketed paste or reorder or hide what the user is about to send.
const UNSAFE = /[\x00-\x09\x0b-\x1f\x7f-\x9f\u061c\u200e\u200f\u202a-\u202e\u2066-\u2069\u{e0000}-\u{e007f}\u{e0100}-\u{e01ef}]/gu;

export function formatQuote(selection: string): string {
  const rows = selection
    .replace(LINE_BREAKS, "\n")
    .replace(/\t/g, " ")
    .replace(UNSAFE, "")
    .split("\n")
    .map((row) => row.replace(/ +$/, ""));
  const first = rows.findIndex((row) => row !== "");
  if (first < 0) return "";
  let end = rows.length;
  while (rows[end - 1] === "") end -= 1;
  const quote = rows
    .slice(first, end)
    .map((row) => `> ${row}`)
    .join("\n");
  return `${quote} `;
}

export interface SessionSignals {
  planReview: string | undefined;
  pendingAsk: boolean;
  pendingAttention: boolean;
  root: ProgramStatusEntry | undefined;
}

export type QuoteRoute = { kind: "nothing" } | { kind: "waiting" } | { kind: "paste"; quote: string };

export function quoteRoute(selection: string, { planReview, ...awaiting }: SessionSignals): QuoteRoute {
  const quote = formatQuote(selection);
  if (!quote) return { kind: "nothing" };
  const waiting = planReview === "pending_review" || planReview === "undelivered" || isAwaitingSession(awaiting);
  return waiting ? { kind: "waiting" } : { kind: "paste", quote };
}
