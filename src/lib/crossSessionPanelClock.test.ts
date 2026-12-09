import { describe, it, expect } from "vitest";
import {
  goToHintLabel,
  goToTargets,
  messageClock,
  messageFooter,
  rowLabel,
  rowParticipants,
} from "@/lib/crossSessionPanel";
import type { CrossSessionConversation } from "@/stores/crossSession";

function conv(participants: string[]): CrossSessionConversation {
  return {
    key: participants.join("|"),
    participants,
    thread_ids: ["t1"],
    status: "active",
    last_message_at: 1000,
    last_message_preview: "hi",
    last_from: participants[1],
    summary: null,
    unread: false,
    unread_by: {},
  };
}

const names: Record<string, string> = { A: "alpha", B: "bravo", C: "charlie" };
const nameOf = (id: string) => names[id] ?? id;

function epoch(h: number, m: number): number {
  return new Date(2026, 11, 9, h, m, 0).getTime() / 1000;
}

describe("rowLabel with every participant", () => {
  it("puts the others first and the active session last", () => {
    expect(rowLabel(conv(["A", "B", "C"]), "A", nameOf)).toBe("bravo, charlie, alpha");
    expect(rowLabel(conv(["A", "B"]), "A", nameOf)).toBe("bravo, alpha");
  });

  it("keeps participant order when the active session is not a participant", () => {
    expect(rowLabel(conv(["A", "B", "C"]), "Z", nameOf)).toBe("alpha, bravo, charlie");
  });
});

describe("rowParticipants", () => {
  it("orders ids like the label", () => {
    expect(rowParticipants(conv(["A", "B", "C"]), "B")).toEqual(["A", "C", "B"]);
  });

  it("keeps participant order for a non-participant viewer", () => {
    expect(rowParticipants(conv(["A", "B"]), null)).toEqual(["A", "B"]);
  });
});

describe("messageClock", () => {
  it("formats local 24 h zero-padded HH:MM", () => {
    expect(messageClock(epoch(15, 32))).toBe("15:32");
    expect(messageClock(epoch(7, 5))).toBe("07:05");
    expect(messageClock(epoch(0, 0))).toBe("00:00");
  });
});

describe("messageFooter", () => {
  const t = epoch(15, 32);

  it("shows seen, delivered and queued for own messages", () => {
    expect(messageFooter(true, t, "seen")).toBe("15:32 · ✓✓ seen");
    expect(messageFooter(true, t, "delivered")).toBe("15:32 · ✓ delivered");
    expect(messageFooter(true, t, "queued")).toBe("15:32 · · queued");
  });

  it("shows only the clock for received messages", () => {
    expect(messageFooter(false, t, "seen")).toBe("15:32");
    expect(messageFooter(false, t, "queued")).toBe("15:32");
  });
});

describe("goToTargets", () => {
  const known = new Set(["A", "B", "C"]);

  it("returns the single peer of a pair", () => {
    expect(goToTargets(conv(["A", "B"]), "A", known)).toEqual(["B"]);
  });

  it("returns every other participant of a group in order", () => {
    expect(goToTargets(conv(["A", "B", "C"]), "B", known)).toEqual(["A", "C"]);
  });

  it("excludes unknown sessions", () => {
    expect(goToTargets(conv(["A", "B", "C"]), "A", new Set(["A", "C"]))).toEqual(["C"]);
    expect(goToTargets(conv(["A", "B"]), "A", new Set(["A"]))).toEqual([]);
  });

  it("returns all known participants when the active session is not one", () => {
    expect(goToTargets(conv(["A", "B"]), "Z", known)).toEqual(["A", "B"]);
  });
});

describe("goToHintLabel", () => {
  it("names a single target", () => {
    expect(goToHintLabel(["B"], nameOf)).toBe("bravo");
  });

  it("collapses several targets to a generic label", () => {
    expect(goToHintLabel(["B", "C"], nameOf)).toBe("go to…");
  });

  it("is null with no targets", () => {
    expect(goToHintLabel([], nameOf)).toBeNull();
  });
});
