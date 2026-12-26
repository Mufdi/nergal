// @vitest-environment happy-dom
import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { createStore, Provider } from "jotai";
import { describe, expect, it, vi } from "vitest";

vi.mock("@/lib/tauri", () => ({
  invoke: vi.fn(async () => undefined),
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));

import { KeymapSection } from "@/components/settings/KeymapSection";

function renderSection() {
  render(
    <Provider store={createStore()}>
      <KeymapSection />
    </Provider>,
  );
  return userEvent.setup();
}

function row(label: string) {
  return within(screen.getByText(label).closest("div")!);
}

describe("KeymapSection", () => {
  it("offers Rebind for a normal shortcut and not for a locked one", () => {
    renderSection();

    expect(row("Toggle Right Panel").queryByRole("button", { name: "Rebind" })).not.toBeNull();
    expect(row("Command Palette").queryByRole("button", { name: "Rebind" })).toBeNull();
  });

  it("reports a collision and keeps the old binding", async () => {
    const user = renderSection();
    const target = row("Toggle Right Panel");

    await user.click(target.getByRole("button", { name: "Rebind" }));
    await user.keyboard("{Control>}[KeyK]{/Control}");

    expect(screen.getByRole("alert").textContent).toContain('Already bound to "command-palette"');
    expect(target.queryByText("custom")).toBeNull();
  });
});
