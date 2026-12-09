import { describe, it, expect } from "vitest";
import { rowConversationIcons, rowGlowColor } from "@/lib/sidebarConversations";
import type { CrossSessionConversation } from "@/stores/crossSession";
import { SESSION_PALETTE, type SessionColor } from "@/stores/sessionColors";

const colors: Record<string, SessionColor> = {
  A: SESSION_PALETTE[0],
  B: SESSION_PALETTE[1],
  C: SESSION_PALETTE[2],
  D: SESSION_PALETTE[3],
};

function conv(participants: string[], lastAt: number): CrossSessionConversation {
  const sorted = [...participants].sort();
  return {
    key: sorted.join("|"),
    participants: sorted,
    thread_ids: [`t-${sorted.join("")}`],
    status: "active",
    last_message_at: lastAt,
    last_message_preview: "hi",
    last_from: sorted[1],
    summary: null,
    unread: false,
    unread_by: {},
  };
}

describe("rowGlowColor", () => {
  const ab = conv(["A", "B"], 10);
  const ac = conv(["A", "C"], 20);
  const bc = conv(["B", "C"], 30);
  const all = [ab, ac, bc];

  it("returns null when none of the session's conversations blinks", () => {
    expect(rowGlowColor("A", all, colors, new Set())).toBeNull();
  });

  it("ignores blinking conversations the session is not part of", () => {
    expect(rowGlowColor("A", all, colors, new Set([bc.key]))).toBeNull();
  });

  it("returns the icon color of the single blinking conversation", () => {
    const icon = rowConversationIcons("A", all, colors, new Set([ab.key]), (id) => id).icons.find(
      (i) => i.key === ab.key,
    );
    expect(rowGlowColor("A", all, colors, new Set([ab.key]))).toEqual(icon!.color);
  });

  it("picks the newest blinking conversation by last message time", () => {
    const blinking = new Set([ab.key, ac.key]);
    const icon = rowConversationIcons("A", all, colors, blinking, (id) => id).icons.find((i) => i.key === ac.key);
    expect(rowGlowColor("A", all, colors, blinking)).toEqual(icon!.color);
    expect(rowGlowColor("A", all, colors, blinking)).not.toEqual(colors.B);
  });
});
