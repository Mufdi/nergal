import { describe, it, expect } from "vitest";
import {
  goToTarget,
  isGoToKey,
  rowLabel,
  scrollActionFor,
  shouldStickToBottom,
  summaryLine,
} from "@/lib/crossSessionPanel";
import type { CrossSessionConversation } from "@/stores/crossSession";

function conv(over: Partial<CrossSessionConversation> = {}): CrossSessionConversation {
  return {
    key: "A|B",
    participants: ["A", "B"],
    thread_ids: ["t1"],
    status: "active",
    last_message_at: 1000,
    last_message_preview: "Deploy finished, tests green",
    last_from: "B",
    summary: null,
    unread: false,
    unread_by: {},
    ...over,
  };
}

const names: Record<string, string> = { A: "alpha", B: "bravo", C: "charlie" };
const nameOf = (id: string) => names[id] ?? id;

describe("rowLabel", () => {
  it("lists the other participant first and the active session last", () => {
    expect(rowLabel(conv(), "A", nameOf)).toBe("bravo, alpha");
    expect(rowLabel(conv(), "B", nameOf)).toBe("alpha, bravo");
  });

  it("lists every participant of a 3-way conversation, active last", () => {
    const c = conv({ key: "A|B|C", participants: ["A", "B", "C"] });
    expect(rowLabel(c, "A", nameOf)).toBe("bravo, charlie, alpha");
  });

  it("shows all names when the active session is not a participant", () => {
    expect(rowLabel(conv(), "Z", nameOf)).toBe("alpha, bravo");
    expect(rowLabel(conv(), null, nameOf)).toBe("alpha, bravo");
  });
});

describe("summaryLine", () => {
  it("active conversation previews the last message", () => {
    expect(summaryLine(conv({ summary: "Old summary" }))).toBe("Deploy finished, tests green");
  });

  it("closed conversation shows the summary", () => {
    expect(summaryLine(conv({ status: "closed", summary: "Agreed on the schema" }))).toBe(
      "Agreed on the schema",
    );
  });

  it("closed conversation without a summary falls back to the preview", () => {
    expect(summaryLine(conv({ status: "closed", summary: null }))).toBe("Deploy finished, tests green");
    expect(summaryLine(conv({ status: "closed", summary: "" }))).toBe("Deploy finished, tests green");
  });
});

describe("goToTarget", () => {
  const known = new Set(["A", "B", "C"]);
  const msg = (from_session: string, created_at: number) => ({ from_session, created_at });

  it("G jumps to the other side", () => {
    expect(goToTarget(conv(), "A", [msg("A", 1), msg("B", 2)], known)).toBe("B");
  });

  it("picks the newest other author among several participants", () => {
    const c = conv({ key: "A|B|C", participants: ["A", "B", "C"] });
    const messages = [msg("B", 1), msg("C", 2), msg("A", 3)];
    expect(goToTarget(c, "A", messages, known)).toBe("C");
  });

  it("ignores array order and uses the newest created_at", () => {
    const c = conv({ key: "A|B|C", participants: ["A", "B", "C"] });
    const messages = [msg("C", 5), msg("B", 9), msg("A", 3)];
    expect(goToTarget(c, "A", messages, known)).toBe("B");
  });

  it("falls back to the first other participant, sorted, when only the active session wrote", () => {
    const c = conv({ key: "A|B|C", participants: ["C", "B", "A"] });
    expect(goToTarget(c, "A", [msg("A", 1)], known)).toBe("B");
    expect(goToTarget(c, "A", [], known)).toBe("B");
  });

  it("picks the newest author when the active session is not a participant", () => {
    expect(goToTarget(conv(), "Z", [msg("A", 1), msg("B", 2)], known)).toBe("B");
  });

  it("is a no-op (null) when the target session is unknown", () => {
    expect(goToTarget(conv(), "A", [msg("B", 2)], new Set(["A"]))).toBeNull();
  });
});

describe("isGoToKey", () => {
  const base = {
    code: "KeyG",
    key: "g",
    ctrlKey: false,
    altKey: false,
    metaKey: false,
    shiftKey: false,
    defaultPrevented: false,
    targetIsField: false,
  };

  it("accepts KeyG", () => {
    expect(isGoToKey(base, false)).toBe(true);
  });

  it("accepts key g when code is empty (WebKitGTK)", () => {
    expect(isGoToKey({ ...base, code: "" }, false)).toBe(true);
  });

  it("rejects other keys", () => {
    expect(isGoToKey({ ...base, code: "KeyH", key: "h" }, false)).toBe(false);
  });

  it.each(["shiftKey", "ctrlKey", "altKey", "metaKey"] as const)("rejects %s", (mod) => {
    expect(isGoToKey({ ...base, [mod]: true }, false)).toBe(false);
  });

  it("rejects an uppercase G", () => {
    expect(isGoToKey({ ...base, key: "G", shiftKey: true }, false)).toBe(false);
  });

  it("rejects defaultPrevented, fields and a pending leader chord", () => {
    expect(isGoToKey({ ...base, defaultPrevented: true }, false)).toBe(false);
    expect(isGoToKey({ ...base, targetIsField: true }, false)).toBe(false);
    expect(isGoToKey(base, true)).toBe(false);
  });
});

describe("shouldStickToBottom", () => {
  it("is true at the bottom", () => {
    expect(shouldStickToBottom(600, 1000, 400)).toBe(true);
  });

  it("is true within 8 px and false past it", () => {
    expect(shouldStickToBottom(592, 1000, 400)).toBe(true);
    expect(shouldStickToBottom(591, 1000, 400)).toBe(false);
  });

  it("is false when scrolled far up", () => {
    expect(shouldStickToBottom(0, 1000, 400)).toBe(false);
  });

  it("is true when the content fits without scrolling", () => {
    expect(shouldStickToBottom(0, 300, 400)).toBe(true);
  });
});

describe("scrollActionFor", () => {
  it("a key change always goes to the bottom, even when not stuck", () => {
    expect(scrollActionFor("A|B", "C|D", false)).toBe("bottom");
    expect(scrollActionFor(null, "A|B", false)).toBe("bottom");
  });

  it("the same key follows the stick flag", () => {
    expect(scrollActionFor("A|B", "A|B", true)).toBe("bottom");
    expect(scrollActionFor("A|B", "A|B", false)).toBe("keep");
  });
});
