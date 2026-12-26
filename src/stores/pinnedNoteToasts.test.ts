import { beforeEach, describe, expect, it, vi } from "vitest";

const handlers = vi.hoisted(() => new Map<string, (payload: unknown) => void>());
const invokeMock = vi.hoisted(() => vi.fn());
vi.mock("@/lib/tauri", () => ({
  invoke: invokeMock,
  listen: (event: string, handler: (payload: unknown) => void) => {
    handlers.set(event, handler);
    return Promise.resolve(() => {});
  },
}));
vi.mock("@/stores/toast", () => import("@/test/fakeToast"));

import { fakeToast, pressToastAction, resetFakeToast } from "@/test/fakeToast";
import { appStore } from "./jotaiStore";
import { setupObsidianListeners } from "./obsidian";
import { liveSessionIdsAtom } from "./sessionColors";
import { toastsAtom } from "./toast";

const changed = (session_id: string, path: string) =>
  handlers.get("vault:pinned-note-changed")!({ session_id, path });

const noteToasts = () => fakeToast.live.filter((toast) => toast.message === "Pinned note updated");

beforeEach(async () => {
  handlers.clear();
  resetFakeToast();
  invokeMock.mockReset();
  invokeMock.mockResolvedValue(undefined);
  appStore.set(liveSessionIdsAtom, new Set(["s1", "s2"]));
  await setupObsidianListeners(appStore);
});

describe("The limit never removes a toast that needs the user", () => {
  it("A note that keeps changing shows one toast", () => {
    appStore.set(toastsAtom, {
      id: "recovery-failed",
      message: "Could not save a recovery copy",
      type: "error",
      duration: null,
    });

    for (let i = 0; i < 40; i += 1) changed("s1", "/vault/a.md");
    changed("s1", "/vault/b.md");

    expect(fakeToast.live.map((toast) => toast.message)).toEqual([
      "Could not save a recovery copy",
      "Pinned note updated",
      "Pinned note updated",
    ]);
    expect(noteToasts().map((toast) => toast.description)).toEqual([
      'a changed in Obsidian. Session "s1".',
      'b changed in Obsidian. Session "s1".',
    ]);

    changed("s2", "/vault/a.md");
    expect(noteToasts()).toHaveLength(3);

    const [first, , other] = noteToasts().map((toast) => toast.id);
    pressToastAction(first);
    pressToastAction(other);

    expect(invokeMock.mock.calls).toEqual([
      ["reinject_pinned_note", { sessionId: "s1", path: "/vault/a.md" }],
      ["reinject_pinned_note", { sessionId: "s2", path: "/vault/a.md" }],
    ]);
  });
});
