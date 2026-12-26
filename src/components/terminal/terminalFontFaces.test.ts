// @vitest-environment happy-dom
import { describe, expect, it, vi } from "vitest";
import globalsCss from "@/styles/globals.css?raw";

vi.mock("@/lib/tauri", () => ({
  invoke: () => Promise.resolve(),
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));

describe("terminal font faces", () => {
  it("loads the special faces once, and again only when a font can have changed", async () => {
    const load = vi.fn((_font: string, _text?: string) => Promise.resolve([]));
    const check = vi.fn((_font: string, _text?: string) => true);
    Object.defineProperty(document, "fonts", { configurable: true, value: { load, check } });
    const root = document.documentElement;
    root.style.setProperty("--theme-font-terminal", "First");
    root.dataset.theme = "first";
    await import("@/components/terminal/terminalService");
    expect(load.mock.calls.map(([, text]) => text).join("")).toMatch(/\u2500.*\u2192/);

    const writeTheme = async () => {
      load.mockClear();
      root.dataset.theme = "first";
      await new Promise((resolve) => setTimeout(resolve, 0));
      return load.mock.calls.length;
    };
    await writeTheme();
    expect(await writeTheme()).toBe(0);

    check.mockReturnValue(false);
    expect(await writeTheme()).toBe(2);
    check.mockReturnValue(true);

    root.style.setProperty("--theme-font-terminal", "Second");
    expect(await writeTheme()).toBe(2);
  });
});

describe("markdown optical size", () => {
  it("keeps Source Serif at the text cut", () => {
    expect(globalsCss).toContain('@import "@fontsource-variable/source-serif-4/opsz.css";');
    expect(globalsCss).toMatch(/\.annotatable-plan \{[^}]*font-variation-settings: "opsz" 14;/);
  });
});
