// @vitest-environment happy-dom
import { cleanup, render, screen } from "@testing-library/react";
import { createStore, Provider } from "jotai";
import { afterEach, describe, expect, it, vi } from "vitest";

vi.mock("@/lib/tauri", () => ({
  invoke: vi.fn(async () => undefined),
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));

import { ProjectPickerModal } from "@/components/session/ProjectPickerModal";
import { configAtom } from "@/stores/config";

afterEach(cleanup);

describe("ProjectPickerModal empty hint", () => {
  it.each([
    { name: "the default binding", overrides: {}, text: "No projects. Add one with Ctrl+Space Shift+W." },
    { name: "an override", overrides: { "add-workspace": "ctrl+alt+w" }, text: "No projects. Add one with Ctrl+Alt+W." },
  ])("shows $name", async ({ overrides, text }) => {
    const store = createStore();
    store.set(configAtom, (prev) => ({ ...prev, keymap_overrides: overrides as Record<string, string> }));
    render(
      <Provider store={store}>
        <ProjectPickerModal open onOpenChange={() => {}} workspaces={[]} onPick={() => {}} />
      </Provider>,
    );

    expect((await screen.findByText(/^No projects/)).textContent).toBe(text);
  });
});
