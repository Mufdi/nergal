// @vitest-environment happy-dom
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const openShell = vi.fn(async (_url: string) => {});

vi.mock("@tauri-apps/plugin-shell", () => ({ open: (url: string) => openShell(url) }));

import { ExternalMarkdownLink } from "@/components/ui/ExternalMarkdownLink";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let host: HTMLElement;
let root: Root;

beforeEach(() => {
  openShell.mockClear();
  host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);
});

afterEach(() => {
  act(() => root.unmount());
  host.remove();
});

function clickLink(href: string): MouseEvent {
  act(() => root.render(createElement(ExternalMarkdownLink, { href }, "notes")));
  const link = host.firstElementChild;
  if (!(link instanceof HTMLElement)) throw new Error("link not rendered");
  const click = new MouseEvent("click", { bubbles: true, cancelable: true });
  act(() => {
    link.dispatchEvent(click);
  });
  return click;
}

describe("ExternalMarkdownLink", () => {
  it("opens an https link in the system browser instead of navigating", () => {
    const click = clickLink("https://example.com/release");

    expect(openShell.mock.calls).toEqual([["https://example.com/release"]]);
    expect(click.defaultPrevented).toBe(true);
  });

  it("opens a mailto link with the system handler", () => {
    const click = clickLink("mailto:a@example.com");

    expect(openShell.mock.calls).toEqual([["mailto:a@example.com"]]);
    expect(click.defaultPrevented).toBe(true);
  });

  it.each(["javascript:alert(1)", "file:///etc/hosts"])("neither opens nor navigates to %s", (href) => {
    const click = clickLink(href);

    expect(openShell).not.toHaveBeenCalled();
    expect(click.defaultPrevented).toBe(true);
  });
});
