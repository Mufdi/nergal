// @vitest-environment happy-dom
import { render, screen } from "@testing-library/react";
import { Provider } from "jotai";
import { describe, expect, it, vi } from "vitest";

vi.mock("@/lib/tauri", () => ({
  invoke: vi.fn(async () => null),
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));

import { BrowserFloating } from "@/components/browser/BrowserFloating";
import { browserSetModeAction } from "@/stores/browser";
import { appStore } from "@/stores/jotaiStore";
import { activeSessionIdAtom } from "@/stores/workspace";

describe("floating browser", () => {
  it("keeps its title bar inside the right panel text scope", async () => {
    appStore.set(activeSessionIdAtom, "s1");
    appStore.set(browserSetModeAction, { sessionId: "s1", mode: "floating" });

    render(
      <Provider store={appStore}>
        <BrowserFloating />
      </Provider>,
    );

    const title = await screen.findByText("Browser");
    expect(title.closest("[data-text-scope='panel']")).not.toBeNull();
    expect(screen.getByRole("button", { name: "Close" }).closest("[data-text-scope='panel']")).not.toBeNull();
  });
});
