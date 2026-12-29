// @vitest-environment happy-dom
import { act, cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { createStore, Provider } from "jotai";
import { useState } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { NoticeStack } from "@/components/notices/NoticeStack";
import { AppearanceSection } from "@/components/settings/SettingsPanel";
import type { Config } from "@/lib/types";
import { configAtom } from "@/stores/config";
import { appStore } from "@/stores/jotaiStore";
import { toastsAtom } from "@/stores/toast";

vi.mock("@/lib/tauri", () => ({
  invoke: vi.fn(async () => []),
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));
vi.mock("@/components/terminal/terminalService", () => ({ destroy: () => {}, focusActive: () => {} }));

const initial = appStore.get(configAtom);

afterEach(() => {
  cleanup();
  appStore.set(configAtom, initial);
});

async function showToast(message: string) {
  render(
    <Provider store={appStore}>
      <NoticeStack />
    </Provider>,
  );
  await act(async () => appStore.set(toastsAtom, { message, type: "info" }));
  return (await screen.findByText(message)).closest<HTMLElement>("[data-toast-id]")!;
}

const border = (el: HTMLElement) => [...el.classList].filter((name) => /^border(-|$)/.test(name)).sort();

describe("toast accent border", () => {
  it("A toast shows the focus colour by default", async () => {
    const { toast_accent_border: _, ...old } = initial;
    appStore.set(configAtom, old as Config);

    expect(border(await showToast("Saved"))).toEqual(["border-2", "border-primary"]);
  });

  it("The switch returns the neutral border", async () => {
    const toast = await showToast("Copied");
    expect(border(toast)).toEqual(["border-2", "border-primary"]);

    await act(async () => appStore.set(configAtom, { ...initial, toast_accent_border: false }));

    expect(toast.isConnected).toBe(true);
    expect(border(toast)).toEqual(["border", "border-border"]);
  });

  it("Settings turns the toast border off", async () => {
    let latest: Config = { ...initial, toast_accent_border: true };
    function Section() {
      const [config, setConfig] = useState(latest);
      latest = config;
      return (
        <AppearanceSection
          config={config}
          setConfig={setConfig}
          handleTextChange={() => {}}
          handleToggleChange={(key, value) => setConfig((prev) => ({ ...prev, [key]: value }))}
        />
      );
    }
    render(
      <Provider store={createStore()}>
        <Section />
      </Provider>,
    );

    await userEvent.setup().click(screen.getByRole("switch", { name: "Toast accent border" }));

    expect(latest.toast_accent_border).toBe(false);
  });
});
