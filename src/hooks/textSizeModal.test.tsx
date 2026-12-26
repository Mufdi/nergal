// @vitest-environment happy-dom
import { act, render, screen } from "@testing-library/react";
import { Provider } from "jotai";
import { describe, expect, it, vi } from "vitest";

vi.mock("@/lib/tauri", () => ({
  invoke: vi.fn(async () => undefined),
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));

import { VaultSearchModal } from "@/components/search/VaultSearchModal";
import { useKeyboardShortcuts } from "@/hooks/useKeyboardShortcuts";
import { invoke } from "@/lib/tauri";
import { configAtom, configLoadedAtom } from "@/stores/config";
import { appStore } from "@/stores/jotaiStore";
import { terminalFullscreenAtom } from "@/stores/layout";
import { searchModalOpenAtom } from "@/stores/search";
import { focusZoneAtom } from "@/stores/shortcuts";
import { zenModeAtom } from "@/stores/zenMode";

function Harness() {
  useKeyboardShortcuts();
  return (
    <>
      <div data-zen-view role="dialog" data-text-scope="panel" aria-label="Diff full view">
        <button type="button">Full view</button>
      </div>
      <VaultSearchModal />
    </>
  );
}

function press() {
  const event = new KeyboardEvent("keydown", { key: "+", code: "BracketRight", ctrlKey: true, bubbles: true, cancelable: true });
  (document.activeElement ?? document.body).dispatchEvent(event);
}

function sizes() {
  const cfg = appStore.get(configAtom);
  return [cfg.terminal_font_size ?? 13, cfg.panel_text_scale ?? 100];
}

describe("chords under a modal", () => {
  it("do nothing while the vault search is open, and act again on a full view without it", async () => {
    appStore.set(configLoadedAtom, true);
    appStore.set(terminalFullscreenAtom, true);
    appStore.set(focusZoneAtom, "terminal");
    render(
      <Provider store={appStore}>
        <Harness />
      </Provider>,
    );
    act(() => appStore.set(searchModalOpenAtom, true));

    act(() => screen.getByRole("textbox", { name: "Search the vault" }).focus());
    press();
    expect(sizes()).toEqual([13, 100]);

    // A click on a part of the modal that takes no focus leaves the body focused.
    act(() => (document.activeElement as HTMLElement).blur());
    press();
    expect(sizes()).toEqual([13, 100]);
    expect(invoke).not.toHaveBeenCalledWith("save_config", expect.anything());

    act(() => {
      appStore.set(searchModalOpenAtom, false);
      appStore.set(terminalFullscreenAtom, false);
      appStore.set(zenModeAtom, { open: true, filePath: "a.ts", sessionId: "s1", files: ["a.ts"], currentIndex: 0, commit: null });
    });
    act(() => screen.getByRole("button", { name: "Full view" }).focus());
    press();
    expect(sizes()).toEqual([13, 110]);
  });
});
