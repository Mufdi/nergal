import { describe, it, expect } from "vitest";
import { createStore } from "jotai";
import {
  NEUTRAL_SESSION_COLOR,
  SESSION_PALETTE,
  assignSessionColors,
  liveSessionIdsAtom,
  sessionColorMapAtom,
} from "@/stores/sessionColors";
import { workspacesAtom, type Workspace } from "@/stores/workspace";

const ids = (n: number) => Array.from({ length: n }, (_, i) => `s${i + 1}`);

const paletteIndex = (c: unknown) => SESSION_PALETTE.indexOf(c as (typeof SESSION_PALETTE)[number]);

describe("assignSessionColors", () => {
  it("the palette has 8 distinct entries with text, dot and bubble classes", () => {
    expect(SESSION_PALETTE).toHaveLength(8);
    for (const entry of SESSION_PALETTE) {
      expect(entry.text).toBeTruthy();
      expect(entry.dot).toBeTruthy();
      expect(entry.bubble).toBeTruthy();
    }
    expect(new Set(SESSION_PALETTE.map((c) => c.dot)).size).toBe(8);
    expect(SESSION_PALETTE).not.toContain(NEUTRAL_SESSION_COLOR);
  });

  it("three live sessions get three colors and a non-live one is neutral", () => {
    const { colors } = assignSessionColors({}, ["A", "B", "C", "D"], new Set(["A", "B", "C"]));
    expect(colors.A).toBe(SESSION_PALETTE[0]);
    expect(colors.B).toBe(SESSION_PALETTE[1]);
    expect(colors.C).toBe(SESSION_PALETTE[2]);
    expect(colors.D).toBe(NEUTRAL_SESSION_COLOR);
  });

  it("at first assignment a non-live session does not consume a slot", () => {
    const { colors, slots } = assignSessionColors({}, ["A", "D", "B"], new Set(["A", "B"]));
    expect(colors.A).toBe(SESSION_PALETTE[0]);
    expect(colors.B).toBe(SESSION_PALETTE[1]);
    expect(colors.D).toBe(NEUTRAL_SESSION_COLOR);
    expect(slots.D).toBeUndefined();
  });

  it("no repeats up to the palette size", () => {
    const all = ids(8);
    const { colors } = assignSessionColors({}, all, new Set(all));
    expect(new Set(all.map((id) => colors[id])).size).toBe(8);
  });

  it("past 8 live sessions the extras reuse slots lowest-first", () => {
    const all = ids(10);
    const { colors } = assignSessionColors({}, all, new Set(all));
    expect(colors.s9).toBe(SESSION_PALETTE[0]);
    expect(colors.s10).toBe(SESSION_PALETTE[1]);
  });

  it("none live means all neutral and no slots", () => {
    const { colors, slots } = assignSessionColors({}, ["A", "B"], new Set());
    expect(colors).toEqual({ A: NEUTRAL_SESSION_COLOR, B: NEUTRAL_SESSION_COLOR });
    expect(slots).toEqual({});
  });

  it("colors stay put when another session changes", () => {
    const order = ["A", "B", "C", "E"];
    const first = assignSessionColors({}, order, new Set(["A", "B", "C"]));

    const afterDeath = assignSessionColors(first.slots, order, new Set(["A", "C"]));
    expect(afterDeath.colors.A).toBe(first.colors.A);
    expect(afterDeath.colors.C).toBe(first.colors.C);
    expect(afterDeath.colors.B).toBe(NEUTRAL_SESSION_COLOR);
    expect(afterDeath.slots.B).toBeUndefined();

    const afterNew = assignSessionColors(afterDeath.slots, order, new Set(["A", "C", "E"]));
    expect(afterNew.colors.A).toBe(SESSION_PALETTE[0]);
    expect(afterNew.colors.C).toBe(SESSION_PALETTE[2]);
    expect(afterNew.colors.E).toBe(SESSION_PALETTE[1]);
  });

  it("several newly live sessions take free slots lowest-first in sidebar order", () => {
    const order = ["A", "B", "C", "D"];
    const first = assignSessionColors({}, order, new Set(["A", "D"]));
    const next = assignSessionColors(first.slots, order, new Set(["A", "B", "C", "D"]));
    expect(paletteIndex(next.colors.A)).toBe(paletteIndex(first.colors.A));
    expect(paletteIndex(next.colors.D)).toBe(paletteIndex(first.colors.D));
    expect(paletteIndex(next.colors.B)).toBe(2);
    expect(paletteIndex(next.colors.C)).toBe(3);
  });

  it("does not mutate its inputs", () => {
    const live = new Set(["A", "B"]);
    const prev = { A: 0 };
    assignSessionColors(prev, ["A", "B"], live);
    expect(prev).toEqual({ A: 0 });
    expect(live.size).toBe(2);
  });
});

describe("sessionColorMapAtom", () => {
  it("orders initial slots by workspace then session order and reacts to liveness", () => {
    const store = createStore();
    store.set(workspacesAtom, [
      { id: "w1", sessions: [{ id: "a" }, { id: "b" }] },
      { id: "w2", sessions: [{ id: "c" }] },
    ] as unknown as Workspace[]);
    store.set(liveSessionIdsAtom, new Set(["c", "a"]));

    let map = store.get(sessionColorMapAtom);
    expect(map.a).toBe(SESSION_PALETTE[0]);
    expect(map.c).toBe(SESSION_PALETTE[1]);
    expect(map.b).toBe(NEUTRAL_SESSION_COLOR);

    store.set(liveSessionIdsAtom, new Set(["b", "c", "a"]));
    map = store.get(sessionColorMapAtom);
    expect(map.a).toBe(SESSION_PALETTE[0]);
    expect(map.c).toBe(SESSION_PALETTE[1]);
    expect(map.b).toBe(SESSION_PALETTE[2]);
  });

  it("keeps previous slots across updates when another session dies or appears", () => {
    const store = createStore();
    store.set(workspacesAtom, [
      { id: "w1", sessions: [{ id: "a" }, { id: "b" }, { id: "c" }, { id: "e" }] },
    ] as unknown as Workspace[]);
    store.set(liveSessionIdsAtom, new Set(["a", "b", "c"]));
    const first = store.get(sessionColorMapAtom);

    store.set(liveSessionIdsAtom, new Set(["a", "c"]));
    const afterDeath = store.get(sessionColorMapAtom);
    expect(afterDeath.a).toBe(first.a);
    expect(afterDeath.c).toBe(first.c);
    expect(afterDeath.b).toBe(NEUTRAL_SESSION_COLOR);

    store.set(liveSessionIdsAtom, new Set(["a", "c", "e"]));
    const afterNew = store.get(sessionColorMapAtom);
    expect(afterNew.a).toBe(first.a);
    expect(afterNew.c).toBe(first.c);
    expect(afterNew.e).toBe(first.b);
  });
});
