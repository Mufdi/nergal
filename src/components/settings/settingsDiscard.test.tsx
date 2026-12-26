// @vitest-environment happy-dom
import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { Provider, useAtom } from "jotai";
import { describe, expect, it, vi } from "vitest";

vi.mock("@/lib/tauri", () => ({
  invoke: vi.fn(async (command: string) => {
    if (command === "detect_editors") {
      return [
        { id: "code", name: "VS Code", command: "code", available: true },
        { id: "zed", name: "Zed", command: "zed", available: true },
      ];
    }
    if (command === "list_available_agents") return [];
    return undefined;
  }),
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));
vi.mock("@tauri-apps/api/app", () => ({ getVersion: async () => "0.0.0" }));

import { SettingsPanel } from "@/components/settings/SettingsPanel";
import {
  configAtom,
  configBaselineAtom,
  settingsOpenAtom,
  settingsSectionRequestAtom,
} from "@/stores/config";
import { appStore } from "@/stores/jotaiStore";

function Host() {
  const [open, setOpen] = useAtom(settingsOpenAtom);
  return <SettingsPanel open={open} onOpenChange={setOpen} />;
}

async function openOnEditorSection() {
  // The dialog saves through appStore, so the test renders against the same store as the app.
  const store = appStore;
  const saved = { ...store.get(configAtom), preferred_editor: "code" };
  store.set(configAtom, saved);
  store.set(configBaselineAtom, saved);
  store.set(settingsSectionRequestAtom, "editor");
  store.set(settingsOpenAtom, true);
  render(
    <Provider store={store}>
      <Host />
    </Provider>,
  );
  const user = userEvent.setup();
  await user.click(await screen.findByRole("combobox", { name: /Preferred Editor/ }));
  await user.click(await screen.findByRole("option", { name: "Zed" }));
  await waitFor(() => expect(screen.queryByRole("listbox")).toBeNull());
  expect(store.get(configAtom).preferred_editor).toBe("zed");
  return { store, saved, user };
}

type Ctx = Awaited<ReturnType<typeof openOnEditorSection>>;

const DISCARD_PATHS: { name: string; leave: (ctx: Ctx) => Promise<void> }[] = [
  { name: "Escape", leave: async ({ user }) => user.keyboard("{Escape}") },
  { name: "Cancel", leave: async ({ user }) => user.click(screen.getByRole("button", { name: /^Cancel/ })) },
  // The Ctrl+, shortcut flips the atom without going through the dialog's onOpenChange.
  { name: "the settings shortcut", leave: async ({ store }) => act(() => store.set(settingsOpenAtom, false)) },
];

describe("SettingsPanel unsaved changes", () => {
  it.each(DISCARD_PATHS)("returns every draft field to its saved value on $name", async ({ leave }) => {
    const ctx = await openOnEditorSection();
    act(() =>
      ctx.store.set(configAtom, (prev) => ({
        ...prev,
        theme_mode: "another-theme",
        panel_glow: true,
        keymap_overrides: { leader: "ctrl+." },
      })),
    );

    await leave(ctx);

    await waitFor(() => expect(ctx.store.get(settingsOpenAtom)).toBe(false));
    await waitFor(() => expect(ctx.store.get(configAtom)).toEqual(ctx.saved));
  });

  it("keeps a field that was saved at once while the dialog was open (guard)", async () => {
    const ctx = await openOnEditorSection();
    act(() => {
      ctx.store.set(configAtom, (prev) => ({ ...prev, mcp_server_enabled: true }));
      // config:changed moves the baseline once the backend has written the field.
      ctx.store.set(configBaselineAtom, (prev) => ({ ...prev, mcp_server_enabled: true }));
    });

    await ctx.user.keyboard("{Escape}");

    await waitFor(() => expect(ctx.store.get(settingsOpenAtom)).toBe(false));
    expect(ctx.store.get(configAtom).mcp_server_enabled).toBe(true);
  });

  it("keeps the chosen value on Save (guard)", async () => {
    const ctx = await openOnEditorSection();

    await ctx.user.click(screen.getByRole("button", { name: /^Save/ }));

    await waitFor(() => expect(ctx.store.get(configBaselineAtom).preferred_editor).toBe("zed"));
    expect(ctx.store.get(settingsOpenAtom)).toBe(false);
    expect(ctx.store.get(configAtom).preferred_editor).toBe("zed");
  });
});
