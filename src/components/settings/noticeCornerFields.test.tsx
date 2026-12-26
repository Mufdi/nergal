// @vitest-environment happy-dom
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { createElement, useState } from "react";
import { createStore, Provider } from "jotai";
import { describe, expect, it, vi } from "vitest";
import { NotificationsSection } from "@/components/settings/SettingsPanel";
import { configAtom } from "@/stores/config";
import type { Config } from "@/lib/types";

vi.mock("@/lib/tauri", () => ({
  invoke: vi.fn(async () => undefined),
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));
vi.mock("@/components/terminal/terminalService", () => ({ destroy: () => {}, focusActive: () => {} }));

function renderSection(values: Partial<Config>) {
  const store = createStore();
  let latest: Config = { ...store.get(configAtom), ...values };
  function Section() {
    const [config, setConfig] = useState(latest);
    latest = config;
    return createElement(NotificationsSection, { config, setConfig });
  }
  render(createElement(Provider, { store }, createElement(Section)));
  return { config: () => latest, user: userEvent.setup() };
}

const field = (name: string) => screen.getByRole("combobox", { name });

describe("notice corner settings", () => {
  it("Settings changes a corner", async () => {
    const { config, user } = renderSection({ notice_corner: "bottom-right", notice_corner_browser: "bottom-left" });

    await user.click(field("Toasts and requests"));
    await user.click(await screen.findByRole("option", { name: "Top left" }));

    expect(config().notice_corner).toBe("top-left");
    expect(config().notice_corner_browser).toBe("bottom-left");
    expect(field("Toasts and requests").textContent).toContain("Top left");
  });

  it("Settings shows the default for an unknown corner value", () => {
    renderSection({ notice_corner: "middle", notice_corner_browser: "" });

    expect(field("Toasts and requests").textContent).toContain("Bottom right");
    expect(field("While a browser page is visible").textContent).toContain("Bottom left");
  });
});
