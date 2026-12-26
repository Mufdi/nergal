import { createStore } from "jotai";
import { describe, expect, it, vi } from "vitest";

const listeners = vi.hoisted(() => new Map<string, (payload: unknown) => void>());

vi.mock("@/lib/tauri", () => ({
  invoke: vi.fn(async () => undefined),
  listen: (event: string, handler: (payload: unknown) => void) => {
    listeners.set(event, handler);
    return Promise.resolve(() => {});
  },
  subscribe: () => () => {},
  generateId: (prefix = "id") => `${prefix}-test`,
}));

import { setupObsidianListeners } from "@/stores/obsidian";
import { notificationHistoryAtom } from "@/stores/notifications";
import { liveSessionIdsAtom } from "@/stores/sessionColors";
import { workspacesAtom, type Workspace } from "@/stores/workspace";

describe("pinned note offers", () => {
  it("Only a running session gets the offer", async () => {
    const store = createStore();
    store.set(workspacesAtom, [
      {
        id: "w",
        name: "Project",
        repo_path: "/repo",
        sessions: [
          { id: "S1", name: "alpha", workspace_id: "w" },
          { id: "S2", name: "beta", workspace_id: "w" },
        ],
      } as unknown as Workspace,
    ]);
    await setupObsidianListeners(store as Parameters<typeof setupObsidianListeners>[0]);
    // Set after setup: the running set changes during the app's life, so it is read per event.
    store.set(liveSessionIdsAtom, new Set(["S2"]));
    store.set(notificationHistoryAtom, []);

    const changed = listeners.get("vault:pinned-note-changed")!;
    changed({ session_id: "S1", path: "/vault/Std.md" });
    changed({ session_id: "S2", path: "/vault/Std.md" });

    expect(store.get(notificationHistoryAtom).map((n) => n.description)).toEqual([
      'Std changed in Obsidian. Session "beta".',
    ]);
  });
});
