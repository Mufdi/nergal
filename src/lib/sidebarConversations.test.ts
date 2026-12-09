import { describe, it, expect } from "vitest";
import {
  clearChatsPlan,
  isClearChatsKey,
  rowConversationIcons,
} from "@/lib/sidebarConversations";
import type { CrossSessionConversation } from "@/stores/crossSession";
import { NEUTRAL_SESSION_COLOR, SESSION_PALETTE, type SessionColor } from "@/stores/sessionColors";

const colors: Record<string, SessionColor> = {
  A: SESSION_PALETTE[0],
  B: SESSION_PALETTE[1],
  C: SESSION_PALETTE[2],
  D: SESSION_PALETTE[3],
  E: SESSION_PALETTE[4],
  F: SESSION_PALETTE[5],
  OFF: NEUTRAL_SESSION_COLOR,
};

const nameOf = (id: string) => `name-${id}`;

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

describe("rowConversationIcons", () => {
  it("shows one icon per conversation in the other session's color", () => {
    const result = rowConversationIcons("A", [conv(["A", "B"]), conv(["A", "C"])], colors, new Set(), nameOf);

    expect(result.overflow).toBe(0);
    expect(result.icons).toHaveLength(2);
    const byKey = Object.fromEntries(result.icons.map((i) => [i.key, i]));
    expect(byKey["A|B"].color).toBe(colors.B);
    expect(byKey["A|C"].color).toBe(colors.C);
  });

  it("ignores conversations the session is not part of", () => {
    const result = rowConversationIcons("A", [conv(["B", "C"])], colors, new Set(), nameOf);

    expect(result).toEqual({ icons: [], overflow: 0 });
  });

  it("collapses more than three conversations into three icons and +N", () => {
    const all = ["B", "C", "D", "E", "F"].map((p, i) => conv(["A", p], { last_message_at: i }));

    const result = rowConversationIcons("A", all, colors, new Set(), nameOf);

    expect(result.icons).toHaveLength(3);
    expect(result.overflow).toBe(2);
  });

  it("orders unread first, then last message descending, ignoring blinking", () => {
    const convs = [
      conv(["A", "B"], { last_message_at: 100 }),
      conv(["A", "C"], { last_message_at: 50, unread_by: { A: 2 } }),
      conv(["A", "D"], { last_message_at: 10 }),
      conv(["A", "E"], { last_message_at: 90 }),
      conv(["A", "F"], { last_message_at: 5 }),
    ];

    const result = rowConversationIcons("A", convs, colors, new Set(["A|F"]), nameOf);

    expect(result.icons.map((i) => i.key)).toEqual(["A|C", "A|B", "A|E"]);
  });

  it("flags blinking icons", () => {
    const result = rowConversationIcons("A", [conv(["A", "B"]), conv(["A", "C"])], colors, new Set(["A|C"]), nameOf);

    const byKey = Object.fromEntries(result.icons.map((i) => [i.key, i]));
    expect(byKey["A|C"].blinking).toBe(true);
    expect(byKey["A|B"].blinking).toBe(false);
  });

  it("uses unread_by for the session, so the sender sees 0", () => {
    const c = conv(["A", "B"], { unread: true, unread_by: { B: 3 } });

    expect(rowConversationIcons("A", [c], colors, new Set(), nameOf).icons[0].unread).toBe(0);
    expect(rowConversationIcons("B", [c], colors, new Set(), nameOf).icons[0].unread).toBe(3);
  });

  it("uses the neutral color for a non-live peer", () => {
    const result = rowConversationIcons("A", [conv(["A", "OFF"])], colors, new Set(), nameOf);

    expect(result.icons[0].color).toBe(NEUTRAL_SESSION_COLOR);
  });

  it("falls back to the neutral color when the peer has no assigned color", () => {
    const result = rowConversationIcons("A", [conv(["A", "GHOST"])], colors, new Set(), nameOf);

    expect(result.icons[0].color).toBe(NEUTRAL_SESSION_COLOR);
  });

  it("with 3+ participants uses the newest other author's color", () => {
    const c = conv(["A", "B", "C"], { last_from: "C" });

    expect(rowConversationIcons("A", [c], colors, new Set(), nameOf).icons[0].color).toBe(colors.C);
  });

  it("with 3+ participants falls back to the first other sorted when the newest author is the session", () => {
    const c = conv(["A", "B", "C"], { last_from: "A" });

    expect(rowConversationIcons("A", [c], colors, new Set(), nameOf).icons[0].color).toBe(colors.B);
  });

  it("with 3+ participants and no last author uses the first other sorted", () => {
    const c = conv(["A", "B", "C"], { last_from: null });

    expect(rowConversationIcons("A", [c], colors, new Set(), nameOf).icons[0].color).toBe(colors.B);
  });

  it("dims a closed conversation only", () => {
    const result = rowConversationIcons(
      "A",
      [conv(["A", "B"], { status: "closed" }), conv(["A", "C"])],
      colors,
      new Set(),
      nameOf,
    );

    const byKey = Object.fromEntries(result.icons.map((i) => [i.key, i]));
    expect(byKey["A|B"].dimmed).toBe(true);
    expect(byKey["A|C"].dimmed).toBe(false);
  });

  it("labels the icon with the other session's name", () => {
    const result = rowConversationIcons("A", [conv(["A", "B"])], colors, new Set(), nameOf);

    expect(result.icons[0].label).toBe("name-B");
  });

  it("no longer lists a conversation that a reload dropped", () => {
    const before = [conv(["A", "B"]), conv(["A", "C"])];
    const after = before.filter((c) => c.key !== "A|B");

    const peerRow = rowConversationIcons("B", after, colors, new Set(), nameOf);

    expect(peerRow.icons).toEqual([]);
  });
});

describe("clearChatsPlan", () => {
  const never = () => false;

  it("returns none when the session has no conversation", () => {
    expect(clearChatsPlan("D", [conv(["A", "B"])], nameOf, never)).toEqual({ kind: "none", toast: "No conversations to clear" });
  });

  it("returns a simple confirm for one conversation", () => {
    const c = conv(["A", "B"]);

    const plan = clearChatsPlan("A", [c, conv(["B", "C"])], nameOf, never);

    expect(plan.kind).toBe("confirm");
    if (plan.kind !== "confirm") return;
    expect(plan.conversation).toBe(c);
    expect(plan.html).toContain("name-B");
  });

  it("escapes the other session's name in the html", () => {
    const plan = clearChatsPlan("A", [conv(["A", "B"])], () => `<b>&"x`, never);

    expect(plan.kind).toBe("confirm");
    if (plan.kind !== "confirm") return;
    expect(plan.html).not.toContain("<b>");
    expect(plan.html).toContain("&lt;b&gt;");
    expect(plan.html).toContain("&amp;");
    expect(plan.html).toContain("&quot;");
  });

  it("adds a sentence only when a delivery is pending", () => {
    const c = conv(["A", "B"]);

    const plain = clearChatsPlan("A", [c], nameOf, never);
    const pending = clearChatsPlan("A", [c], nameOf, (x) => x === c);

    if (plain.kind !== "confirm" || pending.kind !== "confirm") throw new Error("expected confirm");
    expect(pending.html.length).toBeGreaterThan(plain.html.length);
    expect(pending.html).toMatch(/pending|waiting/i);
    expect(plain.html).not.toMatch(/pending|waiting/i);
  });

  it("returns one option per conversation plus All conversations for several", () => {
    const plan = clearChatsPlan("A", [conv(["A", "B"]), conv(["A", "C"])], nameOf, never);

    expect(plan.kind).toBe("choose");
    if (plan.kind !== "choose") return;
    expect(plan.options).toHaveLength(3);
    expect(plan.options.map((o) => o.label)).toEqual(["name-B", "name-C", "All conversations"]);
    expect(plan.options[0].conversations.map((c) => c.key)).toEqual(["A|B"]);
    expect(plan.options[1].conversations.map((c) => c.key)).toEqual(["A|C"]);
    expect(plan.options[2].conversations.map((c) => c.key)).toEqual(["A|B", "A|C"]);
  });
});

describe("isClearChatsKey", () => {
  const base = {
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
  const ctx = { focusZone: "sidebar", leaderPending: false, dialogOpen: false, selectedSessionId: "A" as string | null };

  it("accepts KeyX in the sidebar with a selected row", () => {
    expect(isClearChatsKey(base, ctx)).toBe(true);
  });

  it("accepts key x without code", () => {
    expect(isClearChatsKey({ ...base, code: "" }, ctx)).toBe(true);
  });

  it("accepts code KeyX with another layout key", () => {
    expect(isClearChatsKey({ ...base, key: "b" }, ctx)).toBe(true);
  });

  it("rejects other keys", () => {
    expect(isClearChatsKey({ ...base, code: "KeyY", key: "y" }, ctx)).toBe(false);
  });

  it.each(["ctrlKey", "altKey", "metaKey", "shiftKey"] as const)("rejects %s", (mod) => {
    expect(isClearChatsKey({ ...base, [mod]: true }, ctx)).toBe(false);
  });

  it("rejects key repeat", () => {
    expect(isClearChatsKey({ ...base, repeat: true }, ctx)).toBe(false);
  });

  it("rejects typing in a field", () => {
    expect(isClearChatsKey({ ...base, targetIsField: true }, ctx)).toBe(false);
  });

  it("rejects a defaultPrevented event", () => {
    expect(isClearChatsKey({ ...base, defaultPrevented: true }, ctx)).toBe(false);
  });

  it("ignores a hovered row when another zone has focus", () => {
    expect(isClearChatsKey(base, { ...ctx, focusZone: "panel" })).toBe(false);
  });

  it("lets the leader chord win", () => {
    expect(isClearChatsKey(base, { ...ctx, leaderPending: true })).toBe(false);
  });

  it("rejects while a dialog is open", () => {
    expect(isClearChatsKey(base, { ...ctx, dialogOpen: true })).toBe(false);
  });

  it("rejects without a selected row", () => {
    expect(isClearChatsKey(base, { ...ctx, selectedSessionId: null })).toBe(false);
  });
});
