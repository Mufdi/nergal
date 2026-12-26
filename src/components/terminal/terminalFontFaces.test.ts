// @vitest-environment happy-dom
import { describe, expect, it, vi } from "vitest";
import globalsCss from "@/styles/globals.css?raw";

vi.mock("@/lib/tauri", () => ({
  invoke: () => Promise.resolve(),
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));

describe("terminal font faces", () => {
  it("asks for the box-drawing and arrow faces, which a space sample does not reach", async () => {
    const load = vi.fn((_font: string, _text?: string) => Promise.resolve([]));
    Object.defineProperty(document, "fonts", { configurable: true, value: { load } });
    await import("@/components/terminal/terminalService");
    expect(load.mock.calls.map(([, text]) => text).join("")).toMatch(/\u2500.*\u2192/);
  });
});

describe("markdown optical size", () => {
  it("keeps Source Serif at the text cut", () => {
    expect(globalsCss).toContain('@import "@fontsource-variable/source-serif-4/opsz.css";');
    expect(globalsCss).toMatch(/\.annotatable-plan \{[^}]*font-variation-settings: "opsz" 14;/);
  });
});
