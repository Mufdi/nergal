import { describe, expect, it } from "vitest";
import { chooseRender, colorToggleVisible } from "./renderBackend";

describe("chooseRender", () => {
  it("Non-Linux target uses the iframe", () => {
    expect(chooseRender({ supported: false, createFailed: false })).toBe("iframe");
  });

  it("Child creation failure falls back to the iframe", () => {
    expect(chooseRender({ supported: true, createFailed: true })).toBe("iframe");
  });

  it("uses the webview when supported and creation worked", () => {
    expect(chooseRender({ supported: true, createFailed: false })).toBe("webview");
  });
});

describe("colorToggleVisible", () => {
  it("Color scheme toggle follows the render path", () => {
    expect(colorToggleVisible("webview")).toBe(false);
    expect(colorToggleVisible("iframe")).toBe(true);
  });
});
