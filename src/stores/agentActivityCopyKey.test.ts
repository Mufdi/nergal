import { describe, expect, it, vi } from "vitest";

vi.mock("@/lib/tauri", () => ({
  invoke: vi.fn(),
  listen: () => Promise.resolve(() => {}),
}));

import { activityCopyKey } from "./agentActivity";

const ev = (code: string, over: Partial<Parameters<typeof activityCopyKey>[0]> = {}) => ({
  code,
  repeat: false,
  ctrlKey: false,
  altKey: false,
  metaKey: false,
  shiftKey: false,
  ...over,
});

describe("Enter copies the selected activity row: key guard", () => {
  it("Enter copies", () => expect(activityCopyKey(ev("Enter"), false)).toBe(true));
  it("Space copies", () => expect(activityCopyKey(ev("Space"), false)).toBe(true));
  it("NumpadEnter copies", () => expect(activityCopyKey(ev("NumpadEnter"), false)).toBe(true));
  it("a held Enter does not repeat the copy", () => expect(activityCopyKey(ev("Enter", { repeat: true }), false)).toBe(false));
  it("Enter while typing in an editable target does not copy", () => expect(activityCopyKey(ev("Enter"), true)).toBe(false));
  it("Ctrl+Enter does not copy", () => expect(activityCopyKey(ev("Enter", { ctrlKey: true }), false)).toBe(false));
  it("other keys do not copy", () => expect(activityCopyKey(ev("KeyA"), false)).toBe(false));
});
