// @vitest-environment happy-dom
import { describe, expect, it } from "vitest";
import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { BrowserIframeView } from "@/components/browser/BrowserIframeView";
import { chooseRender, colorToggleVisible } from "./renderBackend";

describe("chooseRender", () => {
  it("Non-Linux target uses the iframe", () => {
    expect(chooseRender({ supported: false, createFailed: false })).toBe("iframe");
  });

  it("Child creation failure falls back to the iframe", () => {
    expect(chooseRender({ supported: true, createFailed: true })).toBe("iframe");
  });

  it("Linux tab renders in a child webview", () => {
    expect(chooseRender({ supported: true, createFailed: false })).toBe("webview");
  });
});

describe("colorToggleVisible", () => {
  it("Color scheme toggle follows the render path", () => {
    expect(colorToggleVisible("webview")).toBe(false);
    expect(colorToggleVisible("iframe")).toBe(true);
  });
});

const TAB = {
  id: "bt-1",
  url: "http://localhost:5173",
  back: [],
  forward: [],
  reloadKey: 0,
  cacheBust: 0,
  label: ":5173",
};

describe("iframe fallback", () => {
  it("Iframe sandbox attributes are restrictive but functional", () => {
    const html = renderToStaticMarkup(createElement(BrowserIframeView, { tab: TAB, colorScheme: "dark" }));

    expect(html).toContain('sandbox="allow-scripts allow-same-origin allow-forms allow-popups allow-modals"');
    expect(html).not.toContain("allow-top-navigation");
    expect(html).not.toContain("allow-pointer-lock");
  });

  it("React modals render above iframe", () => {
    const html = renderToStaticMarkup(createElement(BrowserIframeView, { tab: TAB, colorScheme: "dark" }));

    expect(html).not.toMatch(/class="[^"]*\bz-/);
    expect(html).not.toContain("z-index");
  });

  it("nergal shortcuts continue to function", () => {
    const element = BrowserIframeView({ tab: TAB, colorScheme: "dark" });
    const host = document.createElement("div");
    host.setAttribute("data-browser-host", "");
    host.tabIndex = -1;
    const frame = document.createElement("div");
    frame.tabIndex = 0;
    host.appendChild(frame);
    document.body.appendChild(host);
    frame.focus();
    expect(document.activeElement).toBe(frame);

    element.props.onMouseLeave({ currentTarget: frame });

    expect(document.activeElement).toBe(host);
    host.remove();
  });
});
