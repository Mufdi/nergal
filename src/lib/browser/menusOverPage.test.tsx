// @vitest-environment happy-dom
import { act, cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import { OpenInEditorMenu } from "@/components/layout/OpenInEditorMenu";
import tabBarSrc from "@/components/ui/TabBar.tsx?raw";
import { blockingOverlays, OVERLAY_SELECTORS } from "./overlayBlock";

vi.mock("@/lib/tauri", () => ({
  invoke: vi.fn(async () => []),
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));
vi.mock("@/components/terminal/terminalService", () => ({ focusActive: () => {} }));

afterEach(cleanup);

describe("menus over the page", () => {
  it("Tab overflow and editors dropdown cover the page", async () => {
    render(
      <OpenInEditorMenu
        editors={[{ id: "code", name: "VS Code", command: "code", available: true }]}
        preferredId="code"
        onSelect={() => {}}
      />,
    );
    const matched = () => OVERLAY_SELECTORS.find((s) => document.querySelector(s));
    expect(matched()).toBeUndefined();

    await userEvent.setup().click(screen.getByRole("button"));
    await act(async () => {});

    const selector = matched();
    expect(selector).toBeDefined();
    const slot = { x: 600, y: 80, w: 500, h: 700 };
    const menu = { selector: selector!, rect: { x: 650, y: 100, w: 200, h: 150 }, insideSlot: false, floatingPanelId: null };
    expect(blockingOverlays([menu], slot)).toEqual([menu]);
    // The tab overflow uses the same menu component, so it matches the same selector.
    expect(tabBarSrc).toMatch(/aria-label="Show all tabs"[\s\S]*<MenuContent/);
  });
});
