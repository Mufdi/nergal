// @vitest-environment happy-dom
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { Provider } from "jotai";
import { expect, it, vi } from "vitest";

vi.mock("@/lib/tauri", () => ({
  invoke: vi.fn(async (command: string) => {
    if (command === "get_obsidian_config") {
      return {
        vault_root: null,
        vault_name: null,
        quick_capture_path: null,
        templates_path: null,
        render_wikilinks: true,
        search_subdir: null,
        default_pinned_note_paths: [],
      };
    }
    if (command === "obsidian_pre_bootstrap") {
      return { vault_root: "/srv/notes", expected_path: "/srv/notes/x.md", inherited: true };
    }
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
import { obsidianSettingsResolvedAtom } from "@/stores/obsidian";
import { workspacesAtom } from "@/stores/workspace";

it("Settings shows no vault of another workspace", async () => {
  appStore.set(workspacesAtom, [
    { id: "ws-b", name: "b", repo_path: "/srv/b", sessions: [] },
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

  await waitFor(() => expect(appStore.get(obsidianSettingsResolvedAtom)).not.toBeNull());
  expect(appStore.get(obsidianSettingsResolvedAtom)?.vault_root).toBeNull();
  expect(screen.queryByDisplayValue("/srv/notes")).toBeNull();
});
