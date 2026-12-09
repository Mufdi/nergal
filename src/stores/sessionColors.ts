import { atom } from "jotai";
import { workspacesAtom } from "./workspace";

export interface SessionColor {
  text: string;
  dot: string;
  bubble: string;
}

/// Literal class strings so Tailwind keeps them.
export const SESSION_PALETTE: readonly SessionColor[] = [
  { text: "text-sky-400", dot: "bg-sky-400", bubble: "border-sky-400/30 bg-sky-400/15" },
  { text: "text-emerald-400", dot: "bg-emerald-400", bubble: "border-emerald-400/30 bg-emerald-400/15" },
  { text: "text-violet-400", dot: "bg-violet-400", bubble: "border-violet-400/30 bg-violet-400/15" },
  { text: "text-amber-400", dot: "bg-amber-400", bubble: "border-amber-400/30 bg-amber-400/15" },
  { text: "text-rose-400", dot: "bg-rose-400", bubble: "border-rose-400/30 bg-rose-400/15" },
  { text: "text-cyan-400", dot: "bg-cyan-400", bubble: "border-cyan-400/30 bg-cyan-400/15" },
  { text: "text-orange-400", dot: "bg-orange-400", bubble: "border-orange-400/30 bg-orange-400/15" },
  { text: "text-fuchsia-400", dot: "bg-fuchsia-400", bubble: "border-fuchsia-400/30 bg-fuchsia-400/15" },
];

export const NEUTRAL_SESSION_COLOR: SessionColor = {
  text: "text-muted-foreground",
  dot: "bg-muted-foreground/40",
  bubble: "border-border/40 bg-secondary/30",
};

export interface SessionColorAssignment {
  slots: Record<string, number>;
  colors: Record<string, SessionColor>;
}

/// Slots are sticky: a live session keeps its slot and a newly live one takes the lowest
/// free slot, so one session changing state never repaints the others.
export function assignSessionColors(
  prevSlots: Readonly<Record<string, number>>,
  orderedIds: readonly string[],
  live: ReadonlySet<string>,
): SessionColorAssignment {
  const slots: Record<string, number> = {};
  const usage = new Array<number>(SESSION_PALETTE.length).fill(0);
  for (const id of orderedIds) {
    const prev = prevSlots[id];
    if (live.has(id) && prev !== undefined && prev < SESSION_PALETTE.length) {
      slots[id] = prev;
      usage[prev] += 1;
    }
  }
  for (const id of orderedIds) {
    if (!live.has(id) || slots[id] !== undefined) continue;
    const slot = usage.indexOf(Math.min(...usage));
    slots[id] = slot;
    usage[slot] += 1;
  }
  const colors: Record<string, SessionColor> = {};
  for (const id of orderedIds) {
    colors[id] = slots[id] === undefined ? NEUTRAL_SESSION_COLOR : SESSION_PALETTE[slots[id]];
  }
  return { slots, colors };
}

const sessionOrderAtom = atom((get) => get(workspacesAtom).flatMap((ws) => ws.sessions.map((s) => s.id)));

const liveSetAtom = atom(new Set<string>());
const sessionSlotsAtom = atom<Record<string, number>>({});

/// Writing the live set also persists the slot map: the previous slots are the state
/// that keeps colors sticky, and a derived read cannot store it.
export const liveSessionIdsAtom = atom(
  (get) => get(liveSetAtom),
  (get, set, live: Set<string>) => {
    set(liveSetAtom, live);
    set(sessionSlotsAtom, assignSessionColors(get(sessionSlotsAtom), get(sessionOrderAtom), live).slots);
  },
);

export const sessionColorMapAtom = atom(
  (get) => assignSessionColors(get(sessionSlotsAtom), get(sessionOrderAtom), get(liveSetAtom)).colors,
);
