// @vitest-environment happy-dom
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { Provider } from "jotai";
import { describe, expect, it, vi } from "vitest";

vi.mock("@/lib/tauri", () => ({
  invoke: vi.fn(async (cmd: string) => {
    if (cmd === "detect_editors" || cmd === "list_available_agents") return [];
    if (cmd === "get_obsidian_config") return { vault_root: "/work/V", vault_name: "V", render_wikilinks: true };
    if (cmd === "obsidian_open_uri") throw "refusing to open this address";
    return undefined;
  }),
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));
vi.mock("@tauri-apps/api/app", () => ({ getVersion: async () => "0.0.0" }));
vi.mock("@/stores/toast", () => import("@/test/fakeToast"));

import { SettingsPanel } from "@/components/settings/SettingsPanel";
import { configLoadedAtom, settingsSectionRequestAtom } from "@/stores/config";
import { appStore } from "@/stores/jotaiStore";
import { activeSessionIdAtom, workspacesAtom } from "@/stores/workspace";
import { fakeToast } from "@/test/fakeToast";

describe("Settings > Obsidian", () => {
  it("Open vault shows a notice when it fails", async () => {
    appStore.set(configLoadedAtom, true);
    appStore.set(workspacesAtom, [
      { id: "w1", name: "proj", repo_path: "/work/proj", sessions: [], created_at: 0, is_git: true },
    ]);
    appStore.set(activeSessionIdAtom, null);
    appStore.set(settingsSectionRequestAtom, "obsidian");
    render(
      <Provider store={appStore}>
        <SettingsPanel open onOpenChange={() => {}} />
      </Provider>,
    );

    await userEvent.setup().click(await screen.findByRole("button", { name: "Open vault in Obsidian" }));

    await vi.waitFor(() =>
      expect(fakeToast.raised.map(({ type, message }) => ({ type, message }))).toEqual([
        { type: "error", message: "Link not opened" },
      ]),
    );
  });
});
