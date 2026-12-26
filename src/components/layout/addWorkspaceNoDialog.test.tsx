// @vitest-environment happy-dom
import { act, renderHook } from "@testing-library/react";
import { Provider } from "jotai";
import type { ReactNode } from "react";
import { describe, expect, it, vi } from "vitest";

const calls = vi.hoisted(() => [] as string[]);

vi.mock("@/lib/tauri", () => ({
  invoke: vi.fn(async (command: string) => {
    calls.push(command);
    if (command === "create_workspace") {
      return { id: "ws-other", name: "other", repo_path: "/srv/other", sessions: [] };
    }
    if (command === "obsidian_pre_bootstrap") {
      return {
        vault_root: "/srv/notes",
        expected_path: "/srv/notes/Projects/other/index.md",
        inherited: true,
      };
    }
    return [];
  }),
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn(async () => "/srv/other") }));
vi.mock("@/stores/toast", () => import("@/test/fakeToast"));
vi.mock("@/lib/terminalService", () => ({}));

import { useSidebarController } from "@/components/layout/useSidebarController";
import { appStore } from "@/stores/jotaiStore";
import { workspacesAtom } from "@/stores/workspace";

describe("adding a workspace", () => {
  it("Adding a workspace shows no dialog", async () => {
    const wrapper = ({ children }: { children: ReactNode }) => (
      <Provider store={appStore}>{children}</Provider>
    );
    const { result } = renderHook(() => useSidebarController(false), { wrapper });

    await act(async () => {
      await result.current.handleAddWorkspace();
    });
    await act(async () => {
      await new Promise((resolve) => setTimeout(resolve, 0));
    });

    expect(appStore.get(workspacesAtom).map((w) => w.id)).toContain("ws-other");
    // The probe is what opens the project note dialog.
    expect(calls).not.toContain("obsidian_pre_bootstrap");
  });
});
