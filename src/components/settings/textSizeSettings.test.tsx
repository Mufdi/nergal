// @vitest-environment happy-dom
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { Provider } from "jotai";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@/lib/tauri", () => ({
  invoke: vi.fn(async (cmd: string) => (cmd === "detect_editors" || cmd === "list_available_agents" ? [] : undefined)),
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));
vi.mock("@tauri-apps/api/app", () => ({ getVersion: async () => "0.0.0" }));

import { SettingsPanel } from "@/components/settings/SettingsPanel";
import { invoke } from "@/lib/tauri";
import { configAtom, configBaselineAtom, configLoadedAtom, settingsSectionRequestAtom } from "@/stores/config";
import { appStore } from "@/stores/jotaiStore";
import { focusZoneAtom, shortcutRegistryAtom } from "@/stores/shortcuts";

const initialConfig = appStore.get(configAtom);

function openAppearance() {
  appStore.set(settingsSectionRequestAtom, "appearance");
  const view = (open: boolean) => (
    <Provider store={appStore}>
      <SettingsPanel open={open} onOpenChange={() => {}} />
    </Provider>
  );
  const { rerender } = render(view(true));
  return { user: userEvent.setup(), close: () => rerender(view(false)) };
}

function load(patch: { terminal_font_size?: number; panel_text_scale?: number }) {
  const cfg = { ...initialConfig, ...patch };
  appStore.set(configAtom, cfg);
  appStore.set(configBaselineAtom, cfg);
}

async function combobox(label: string) {
  await screen.findByText("Sidebar dot grid");
  const found = screen.queryByRole("combobox", { name: label });
  expect(found, `Settings shows "${label}"`).not.toBeNull();
  return found as HTMLElement;
}

function run(id: string) {
  appStore.set(focusZoneAtom, "panel");
  const action = appStore.get(shortcutRegistryAtom).find((a) => a.id === id);
  expect(action, `${id} is in the registry`).toBeDefined();
  action?.handler();
}

beforeEach(() => {
  appStore.set(configLoadedAtom, true);
  vi.mocked(invoke).mockClear();
});

describe("Settings > Appearance text sizes", () => {
  it("Settings changes both sizes", async () => {
    load({});
    const { user } = openAppearance();

    await user.click(await combobox("Terminal font size"));
    await user.click(await screen.findByRole("option", { name: /^16(\s*px)?$/ }));
    await user.click(await combobox("Right panel text size"));
    await user.click(await screen.findByRole("option", { name: /^120(\s*%)?$/ }));
    await user.click(screen.getByRole("button", { name: /^Save/ }));

    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("save_config", {
        config: { terminal_font_size: 16, panel_text_scale: 120 },
      }),
    );
  });

  it("A value between steps moves to the next multiple", async () => {
    load({ panel_text_scale: 95 });
    const { close } = openAppearance();

    expect((await combobox("Right panel text size")).textContent).toContain("95");
    close();

    run("text-size-increase");
    expect(appStore.get(configAtom).panel_text_scale).toBe(100);

    load({ panel_text_scale: 95 });
    run("text-size-decrease");
    expect(appStore.get(configAtom).panel_text_scale).toBe(90);
  });
});
