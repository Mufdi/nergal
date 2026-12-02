import { describe, expect, it } from "vitest";
import {
  buildCollapsedLayout,
  currentIndex,
  moveCursor,
  resolveSessionOpen,
  type CollapsedEntry,
  type CollapsedSession,
  type CollapsedWorkspace,
} from "./collapsedSidebar";

function session(id: string, status: CollapsedSession["status"] = "running"): CollapsedSession {
  return { id, name: `name-${id}`, status };
}

function workspace(name: string, sessions: CollapsedSession[]): CollapsedWorkspace {
  return { id: `id-${name}`, name, sessions };
}

function shape(entries: CollapsedEntry[]): string[] {
  return entries.map((e) => (e.kind === "session" ? e.session.id : `sep(${e.workspaceName})`));
}

describe("buildCollapsedLayout", () => {
  it("two workspaces get one separator naming the second", () => {
    const layout = buildCollapsedLayout([
      workspace("alpha", [session("a1"), session("a2")]),
      workspace("beta", [session("b1")]),
    ]);
    expect(shape(layout)).toEqual(["a1", "a2", "sep(beta)", "b1"]);
  });

  it("one workspace gets no separator", () => {
    const layout = buildCollapsedLayout([workspace("alpha", [session("a1"), session("a2")])]);
    expect(shape(layout)).toEqual(["a1", "a2"]);
  });

  it("a workspace with only completed sessions is skipped", () => {
    const layout = buildCollapsedLayout([
      workspace("alpha", [session("a1")]),
      workspace("beta", [session("b1", "completed")]),
      workspace("gamma", [session("c1")]),
    ]);
    expect(shape(layout)).toEqual(["a1", "sep(gamma)", "c1"]);
  });

  it("three workspaces get two separators and none at the edges", () => {
    const layout = buildCollapsedLayout([
      workspace("alpha", [session("a1")]),
      workspace("beta", [session("b1")]),
      workspace("gamma", [session("c1")]),
    ]);
    expect(shape(layout)).toEqual(["a1", "sep(beta)", "b1", "sep(gamma)", "c1"]);
  });

  it("a completed session is dropped from its group", () => {
    const layout = buildCollapsedLayout([workspace("alpha", [session("a1", "completed"), session("a2", "idle")])]);
    expect(shape(layout)).toEqual(["a2"]);
  });

  it.each([
    ["no workspaces", []],
    ["only empty and completed workspaces", [workspace("e", []), workspace("c", [session("x", "completed")])]],
    ["empty groups between live ones", [workspace("a", [session("a1")]), workspace("e", []), workspace("b", [session("b1")])]],
    ["completed groups at both edges", [workspace("c1", [session("x", "completed")]), workspace("a", [session("a1")]), workspace("c2", [session("y", "completed")])]],
  ])("never emits adjacent separators or one at an edge: %s", (_name, workspaces) => {
    const kinds = buildCollapsedLayout(workspaces).map((e) => e.kind);
    expect(kinds.join(",")).not.toMatch(/separator,separator/);
    expect(kinds[0]).not.toBe("separator");
    expect(kinds[kinds.length - 1]).not.toBe("separator");
  });
});

describe("currentIndex", () => {
  it.each([
    ["no icon marked", [false, false, false], -1],
    ["the first icon marked", [true, false, false], 0],
    ["a middle icon marked", [false, true, false], 1],
    ["no icons", [], -1],
  ])("%s", (_name, selected, expected) => {
    expect(currentIndex(selected)).toBe(expected);
  });
});

describe("moveCursor", () => {
  it.each([
    ["ArrowDown with no cursor starts at the first icon", -1, 3, "ArrowDown", 0],
    ["ArrowUp with no cursor starts at the last icon", -1, 3, "ArrowUp", 2],
    ["entering the zone marks the first icon and ArrowDown moves on", 0, 3, "ArrowDown", 1],
    ["ArrowUp moves back one icon", 2, 3, "ArrowUp", 1],
    ["the cursor stops at the last icon", 2, 3, "ArrowDown", 2],
    ["the cursor stops at the first icon", 0, 3, "ArrowUp", 0],
    ["an empty list has no cursor", -1, 0, "ArrowDown", -1],
  ] as const)("%s", (_name, idx, count, key, expected) => {
    expect(moveCursor(idx, count, key)).toBe(expected);
  });

  it("the cursor crosses a separator without stopping on it", () => {
    const layout = buildCollapsedLayout([
      workspace("alpha", [session("a1"), session("a2")]),
      workspace("beta", [session("b1")]),
    ]);
    const iconIds = layout.flatMap((e) => (e.kind === "session" ? [e.session.id] : []));
    expect(iconIds[moveCursor(1, iconIds.length, "ArrowDown")]).toBe("b1");
  });
});

describe("resolveSessionOpen", () => {
  it.each([
    ["a completed session opens its transcript", { status: "completed", fresh: false, hasTerminal: false }, "transcript"],
    ["an idle session with no terminal resumes", { status: "idle", fresh: false, hasTerminal: false }, "open-resume"],
    ["a fresh session does not resume", { status: "idle", fresh: true, hasTerminal: false }, "open"],
    ["a live session with a terminal only opens", { status: "running", fresh: false, hasTerminal: true }, "open"],
  ] as const)("%s", (_name, state, expected) => {
    expect(resolveSessionOpen(state)).toBe(expected);
  });
});
