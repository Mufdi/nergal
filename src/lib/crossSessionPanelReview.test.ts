import { describe, it, expect } from "vitest";
import { conversationSelector, goToHintVisible, shouldMarkSeen } from "@/lib/crossSessionPanel";
import type { CrossSessionConversation } from "@/stores/crossSession";

function conv(over: Partial<CrossSessionConversation> = {}): CrossSessionConversation {
  return {
    key: "A|B",
    participants: ["A", "B"],
    thread_ids: ["t1"],
    status: "active",
    last_message_at: 1,
    last_message_preview: "hi",
    last_from: "B",
    summary: null,
    unread: false,
    unread_by: {},
    ...over,
  };
}

describe("shouldMarkSeen", () => {
  it("is true only when the active session has unread messages", () => {
    expect(shouldMarkSeen(conv({ unread: true, unread_by: { A: 2 } }), "A")).toBe(true);
  });

  it("is false when the unread messages are for the other participant", () => {
    expect(shouldMarkSeen(conv({ unread: true, unread_by: { B: 3 } }), "A")).toBe(false);
  });

  it("is false when the active session has zero or no entry", () => {
    expect(shouldMarkSeen(conv({ unread_by: { A: 0 } }), "A")).toBe(false);
    expect(shouldMarkSeen(conv(), "A")).toBe(false);
  });

  it("uses the aggregate flag when the active session is not a participant", () => {
    expect(shouldMarkSeen(conv({ unread: true, unread_by: { B: 1 } }), "Z")).toBe(true);
    expect(shouldMarkSeen(conv({ unread: false }), "Z")).toBe(false);
  });
});

describe("goToHintVisible", () => {
  it("is false for a null target and true for a session id", () => {
    expect(goToHintVisible(null)).toBe(false);
    expect(goToHintVisible("B")).toBe(true);
  });
});

describe("conversationSelector", () => {
  it("wraps a plain key in an attribute selector", () => {
    expect(conversationSelector("A|B")).toBe('[data-conversation-key="A|B"]');
  });

  it("escapes double quotes and backslashes without touching the DOM", () => {
    const selector = conversationSelector('a"b\\c');
    expect(selector).toBe('[data-conversation-key="a\\"b\\\\c"]');
    expect(selector).toContain('\\"');
  });
});
