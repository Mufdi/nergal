import { describe, it, expect } from "vitest";
import {
  SIDEBAR_SELECTED_SESSION_SELECTOR,
  blinkingKeys,
  clearChatsPlan,
  isClearChatsKey,
  rowConversationIcons,
} from "@/lib/sidebarConversations";
import type { CrossSessionConversation } from "@/stores/crossSession";
import { SESSION_PALETTE, type SessionColor } from "@/stores/sessionColors";

const colors: Record<string, SessionColor> = Object.fromEntries(
  ["A", "B", "C", "D", "E"].map((id, i) => [id, SESSION_PALETTE[i]]),
);

function conv(participants: string[], over: Partial<CrossSessionConversation> = {}): CrossSessionConversation {
  const sorted = [...participants].sort();
  return {
    key: sorted.join("|"),
    participants: sorted,
    thread_ids: [`t-${sorted.join("")}`],
    status: "active",
    last_message_at: 10,
    last_message_preview: "hi",
    last_from: sorted[0],
    summary: null,
    unread: false,
    unread_by: {},
    ...over,
  };
}

describe("isClearChatsKey with the context menu", () => {
  const e = {
    code: "KeyX",
    key: "x",
    ctrlKey: false,
    altKey: false,
    metaKey: false,
    shiftKey: false,
    repeat: false,
    defaultPrevented: false,
    targetIsField: false,
  };
  const ctx = {
    focusZone: "sidebar",
    leaderPending: false,
    dialogOpen: false,
    selectedSessionId: "A" as string | null,
    targetInMenu: false,
  };

  it("accepts when the target is not in a menu", () => {
    expect(isClearChatsKey(e, ctx)).toBe(true);
  });

  it("rejects when the session context menu is open", () => {
    expect(isClearChatsKey(e, { ...ctx, targetInMenu: true })).toBe(false);
  });
});

describe("SIDEBAR_SELECTED_SESSION_SELECTOR", () => {
  it("is scoped to the sidebar focus zone", () => {
    expect(SIDEBAR_SELECTED_SESSION_SELECTOR.startsWith("[data-focus-zone='sidebar']")).toBe(true);
  });
});

describe("clearChatsPlan choose options", () => {
  const never = () => false;

  it("gives each option a unique id: the conversation key, and all for the aggregate", () => {
    const plan = clearChatsPlan("A", [conv(["A", "B"]), conv(["A", "C"])], (id) => `n-${id}`, never);

    if (plan.kind !== "choose") throw new Error("expected choose");
    expect(plan.options.map((o) => o.id)).toEqual(["A|B", "A|C", "all"]);
  });

  it("flags only the aggregate option as destructive", () => {
    const plan = clearChatsPlan("A", [conv(["A", "B"]), conv(["A", "C"])], (id) => `n-${id}`, never);

    if (plan.kind !== "choose") throw new Error("expected choose");
    expect(plan.options.map((o) => o.destructive === true)).toEqual([false, false, true]);
  });

  it("disambiguates two peers with the same name", () => {
    const plan = clearChatsPlan("A", [conv(["A", "B"]), conv(["A", "C"])], () => "worker", never);

    if (plan.kind !== "choose") throw new Error("expected choose");
    const labels = plan.options.map((o) => o.label);
    expect(new Set(labels).size).toBe(labels.length);
    expect(labels[0]).toContain("worker");
    expect(labels[1]).toContain("worker");
  });

  it("does not collide a peer named All conversations with the aggregate", () => {
    const names: Record<string, string> = { B: "All conversations", C: "other" };
    const plan = clearChatsPlan("A", [conv(["A", "B"]), conv(["A", "C"])], (id) => names[id], never);

    if (plan.kind !== "choose") throw new Error("expected choose");
    const ids = plan.options.map((o) => o.id);
    expect(new Set(ids).size).toBe(ids.length);
    const aggregate = plan.options.find((o) => o.id === "all");
    const peer = plan.options.find((o) => o.id === "A|B");
    expect(aggregate?.conversations).toHaveLength(2);
    expect(peer?.conversations).toHaveLength(1);
    expect(aggregate?.label).not.toBe(peer?.label);
  });

  it("carries a toast on the none plan", () => {
    const plan = clearChatsPlan("D", [conv(["A", "B"])], (id) => id, never);

    expect(plan).toEqual({ kind: "none", toast: "No conversations to clear" });
  });
});

describe("blinkingKeys", () => {
  it("returns only keys whose expiry is after now", () => {
    const keys = blinkingKeys({ "A|B": 5000, "A|C": 3000, "A|D": 3001 }, 3000);

    expect([...keys].sort()).toEqual(["A|B", "A|D"]);
  });

  it("returns an empty set for an empty map", () => {
    expect(blinkingKeys({}, 1).size).toBe(0);
  });
});

describe("rowConversationIcons stable order", () => {
  it("does not reorder icons when one starts blinking", () => {
    const convs = [
      conv(["A", "B"], { last_message_at: 100 }),
      conv(["A", "C"], { last_message_at: 50, unread_by: { A: 2 } }),
      conv(["A", "D"], { last_message_at: 10 }),
    ];
    const nameOf = (id: string) => id;

    const calm = rowConversationIcons("A", convs, colors, new Set(), nameOf);
    const blinking = rowConversationIcons("A", convs, colors, new Set(["A|D"]), nameOf);

    expect(calm.icons.map((i) => i.key)).toEqual(["A|C", "A|B", "A|D"]);
    expect(blinking.icons.map((i) => i.key)).toEqual(["A|C", "A|B", "A|D"]);
    expect(blinking.icons[2].blinking).toBe(true);
  });
});
