// @vitest-environment happy-dom
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { Provider, useAtom } from "jotai";
import { describe, expect, it, vi } from "vitest";

const rejectSave = vi.hoisted(() => ({ run: (_: Error) => {} }));

vi.mock("@/lib/tauri", () => ({
  invoke: vi.fn(async (command: string) => {
    if (command === "detect_editors" || command === "list_available_agents") return [];
    if (command === "save_config") {
      return new Promise((_, reject) => {
        rejectSave.run = reject;
      });
    }
    return undefined;
  }),
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));
vi.mock("@tauri-apps/api/app", () => ({ getVersion: async () => "0.0.0" }));
vi.mock("@/stores/toast", () => import("@/test/fakeToast"));

import { SettingsPanel } from "@/components/settings/SettingsPanel";
import { configAtom, configBaselineAtom, settingsOpenAtom } from "@/stores/config";
import { appStore } from "@/stores/jotaiStore";
import { fakeToast } from "@/test/fakeToast";

function Host() {
  const [open, setOpen] = useAtom(settingsOpenAtom);
  return <SettingsPanel open={open} onOpenChange={setOpen} />;
}

describe("a rejected settings save", () => {
  it("returns the values still unsaved to the baseline and says so", async () => {
    const saved = { ...appStore.get(configAtom), preferred_editor: "code", theme_mode: "saved-theme" };
    appStore.set(configBaselineAtom, saved);
    appStore.set(configAtom, saved);
    appStore.set(settingsOpenAtom, true);
    render(
      <Provider store={appStore}>
        <Host />
      </Provider>,
    );
    appStore.set(configAtom, { ...saved, preferred_editor: "zed", theme_mode: "tried-theme" });

    await userEvent.setup().click(await screen.findByRole("button", { name: /^Save/ }));
    await waitFor(() => expect(appStore.get(settingsOpenAtom)).toBe(false));
    appStore.set(configAtom, (prev) => ({ ...prev, theme_mode: "later-theme" }));
    rejectSave.run(new Error("disk full"));

    await waitFor(() => expect(appStore.get(configAtom).preferred_editor).toBe("code"));
    expect(appStore.get(configAtom).theme_mode).toBe("later-theme");
    expect(JSON.stringify(fakeToast.raised)).toContain("Could not save settings");
  });
});
