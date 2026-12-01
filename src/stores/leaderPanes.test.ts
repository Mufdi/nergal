import { describe, expect, it, vi } from "vitest";

vi.mock("@/lib/tauri", () => ({
  invoke: vi.fn(),
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));

import { appStore } from "@/stores/jotaiStore";
import { resolveContinuation } from "@/stores/leader";
import { shortcutRegistryAtom } from "@/stores/shortcuts";

const LEADER_BINDING = { ctrl: true, shift: false, alt: false, code: "Space" };

function resolve(code: string) {
  const chords = appStore.get(shortcutRegistryAtom).filter((a) => a.keys.startsWith("leader "));
  return resolveContinuation(
    { code, ctrlKey: false, shiftKey: false, altKey: false },
    LEADER_BINDING,
    chords,
  );
}

describe("leader arrow continuations", () => {
  it("resolves ArrowRight to focus-pane-right", () => {
    const result = resolve("ArrowRight");
    expect(result.kind).toBe("continuation");
    expect(result.kind === "continuation" && result.action.id).toBe("focus-pane-right");
  });

  it("resolves ArrowLeft to focus-pane-left", () => {
    const result = resolve("ArrowLeft");
    expect(result.kind).toBe("continuation");
    expect(result.kind === "continuation" && result.action.id).toBe("focus-pane-left");
  });

  it("resolves KeyI to open-tab-in-pane and KeyU to close-pane", () => {
    const open = resolve("KeyI");
    const close = resolve("KeyU");
    expect(open.kind === "continuation" && open.action.id).toBe("open-tab-in-pane");
    expect(close.kind === "continuation" && close.action.id).toBe("close-pane");
  });
});
