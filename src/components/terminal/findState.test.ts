import { describe, expect, it } from "vitest";
import type { SearchMatch } from "@/lib/types";
import {
  counterText,
  findTarget,
  pickCurrent,
  shouldFocusTextarea,
  snapshotUsable,
  stepIndex,
  viewportSegments,
  type FindSnapshot,
} from "./findState";

function match(stableRow: number, startCol = 0, endCol = 1): SearchMatch {
  return { segments: [{ stableRow, startCol, endCol }] };
}

function snapshot(matches: SearchMatch[], current = 0): FindSnapshot {
  return {
    query: "q",
    caseSensitive: false,
    matches,
    truncated: false,
    altScreen: false,
    epoch: 0,
    current,
  };
}

describe("stepIndex", () => {
  it("wraps in both directions and survives zero matches", () => {
    expect(stepIndex(2, 1, 3)).toBe(0);
    expect(stepIndex(0, -1, 3)).toBe(2);
    expect(stepIndex(1, 1, 3)).toBe(2);
    expect(stepIndex(0, 1, 0)).toBe(0);
    expect(stepIndex(0, -1, 0)).toBe(0);
  });
});

describe("counterText", () => {
  it.each([
    { query: "a", total: 2, current: 0, truncated: false, expected: "1 of 2" },
    { query: "a", total: 0, current: 0, truncated: false, expected: "No results" },
    { query: "", total: 0, current: 0, truncated: false, expected: "" },
    { query: "a", total: 10000, current: 0, truncated: true, expected: "1 of 10000+" },
  ])("renders $expected", ({ expected, ...state }) => {
    expect(counterText(state)).toBe(expected);
  });
});

describe("viewportSegments", () => {
  const matches = [match(10), match(102, 3, 5), match(104), match(200)];

  it("keeps only visible segments, maps them to viewport rows and marks the current one", () => {
    expect(viewportSegments(snapshot(matches, 1), 100, 5, true)).toEqual([
      { row: 2, startCol: 3, endCol: 5, current: true },
      { row: 4, startCol: 0, endCol: 1, current: false },
    ]);
  });

  it("returns none when the snapshot is not usable or missing", () => {
    expect(viewportSegments(snapshot(matches), 100, 5, false)).toEqual([]);
    expect(viewportSegments(null, 100, 5, true)).toEqual([]);
  });
});

describe("snapshotUsable", () => {
  const base = { epoch: 3, altScreen: false };

  it("is false when the epoch or the screen differs and true otherwise", () => {
    expect(snapshotUsable(base, { reflowEpoch: 3, isAltScreen: false })).toBe(true);
    expect(snapshotUsable(base, { reflowEpoch: 4, isAltScreen: false })).toBe(false);
    expect(snapshotUsable(base, { reflowEpoch: 3, isAltScreen: true })).toBe(false);
  });

  it("stays false after a column round trip that advanced the epoch by two", () => {
    expect(snapshotUsable(base, { reflowEpoch: 5, isAltScreen: false })).toBe(false);
  });
});

describe("pickCurrent", () => {
  const matches = [match(10), match(50), match(90)];

  it("picks the newest match at or above the last visible row", () => {
    expect(pickCurrent(matches, 45, 10)).toBe(1);
  });

  it("picks the first match when every match is below the viewport", () => {
    expect(pickCurrent(matches, 0, 5)).toBe(0);
  });

  it("picks the newest match at the live bottom when all matches are in history", () => {
    expect(pickCurrent(matches, 200, 5)).toBe(2);
  });
});

describe("findTarget", () => {
  it.each([
    { zone: "quake", quakeEntryExists: true, centerEntryExists: true, expected: "quake" },
    { zone: "panel", quakeEntryExists: false, centerEntryExists: true, expected: "center" },
    { zone: "panel", quakeEntryExists: false, centerEntryExists: false, expected: null },
    { zone: "quake", quakeEntryExists: false, centerEntryExists: true, expected: "center" },
  ])("zone $zone gives $expected", ({ expected, ...inputs }) => {
    expect(findTarget(inputs)).toBe(expected);
  });
});

describe("shouldFocusTextarea", () => {
  it("lets a forced focus through a focused bar and blocks a plain one", () => {
    expect(shouldFocusTextarea({ ownsFocus: true, force: true })).toBe(true);
    expect(shouldFocusTextarea({ ownsFocus: true, force: false })).toBe(false);
    expect(shouldFocusTextarea({ ownsFocus: false, force: false })).toBe(true);
  });
});
