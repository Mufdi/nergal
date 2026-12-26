// @vitest-environment happy-dom
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { Provider } from "jotai";
import { describe, expect, it, vi } from "vitest";

vi.mock("@/lib/tauri", () => ({
  invoke: vi.fn(async (command: string) => {
    if (command === "get_obsidian_config") {
      return {
        vault_root: "/srv/missing",
        vault_name: null,
        quick_capture_path: null,
        templates_path: null,
        render_wikilinks: true,
        search_subdir: null,
        default_pinned_note_paths: [],
      };
    }
    if (command === "validate_path") {
      return {
        exists: false,
        is_dir: false,
        is_file: false,
        is_executable: false,
        resolved_path: null,
        error: "Folder does not exist",
      };
    }
    // The dialog opens on another section, whose fields list what these commands return.
    return [];
  }),
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));
vi.mock("@tauri-apps/api/app", () => ({ getVersion: async () => "0.0.0" }));
vi.mock("@/stores/toast", () => import("@/test/fakeToast"));

import { SettingsPanel } from "@/components/settings/SettingsPanel";
import { settingsOpenAtom } from "@/stores/config";
import { appStore } from "@/stores/jotaiStore";
import { workspacesAtom } from "@/stores/workspace";

describe("the Obsidian section of Settings", () => {
  it("Open Settings → Obsidian Integration", async () => {
    appStore.set(workspacesAtom, [
      { id: "ws-alpha", name: "alpha", repo_path: "/srv/alpha", sessions: [] },
    ] as never);
    appStore.set(settingsOpenAtom, true);
    render(
      <Provider store={appStore}>
        <SettingsPanel open onOpenChange={() => {}} />
      </Provider>,
    );

    const rail = await waitFor(() => {
      const button = document.querySelector('[data-section-id="obsidian"]');
      if (!button) throw new Error("no Obsidian section in the rail");
      return button;
    });
    await userEvent.setup().click(rail);

    expect(await screen.findByText("Folder does not exist")).toBeTruthy();
    for (const control of [
      "Vault root",
      "Vault name (override)",
      "Quick capture channel",
      "Templates channel (directory)",
      "Search subdir (vault-relative)",
      "Default pinned notes",
      "Render wikilinks",
    ]) {
      expect(screen.queryAllByText(control).length, control).toBeGreaterThan(0);
    }
    for (const retired of ["Session log channel", "MOC channel (directory)", "Reverse backlinks"]) {
      expect(screen.queryByText(retired), retired).toBeNull();
    }
    expect(screen.getAllByText("Folder does not exist")).toHaveLength(1);
  });
});
