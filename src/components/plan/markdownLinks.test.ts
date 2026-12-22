// @vitest-environment happy-dom
import { act, createElement, type ReactElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { Provider } from "jotai";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const openShell = vi.fn(async (_url: string) => {});
const { invoke } = vi.hoisted(() => ({ invoke: vi.fn(async (_command: string, _args?: unknown): Promise<unknown> => undefined) }));
let transcript = "";

vi.mock("@tauri-apps/plugin-shell", () => ({ open: (url: string) => openShell(url) }));
vi.mock("@/lib/tauri", () => ({
  invoke: (command: string, args?: unknown) => invoke(command, args),
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));

import { AnnotatableMarkdownView } from "@/components/plan/AnnotatableMarkdownView";
import { MarkdownView } from "@/components/plan/MarkdownView";
import { TranscriptViewer } from "@/components/session/TranscriptViewer";
import { appStore } from "@/stores/jotaiStore";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let host: HTMLElement;
let root: Root;
let preventedByApp: boolean | null;

// Runs after React's handlers: records their verdict, then stops happy-dom from navigating for real.
function captureClick(event: Event): void {
  preventedByApp = event.defaultPrevented;
  event.preventDefault();
}

beforeEach(() => {
  openShell.mockClear();
  invoke.mockReset();
  invoke.mockImplementation(async (command: string) =>
    command === "get_transcript" ? [{ role: "assistant", content: transcript }] : [],
  );
  preventedByApp = null;
  host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);
  window.addEventListener("click", captureClick);
});

afterEach(() => {
  window.removeEventListener("click", captureClick);
  act(() => root.unmount());
  document.body.innerHTML = "";
});

async function mount(element: ReactElement): Promise<void> {
  await act(async () => root.render(createElement(Provider, { store: appStore }, element)));
}

const SURFACES: [string, (content: string) => ReactElement][] = [
  ["MarkdownView", (content) => createElement(MarkdownView, { content })],
  ["AnnotatableMarkdownView", (content) => createElement(AnnotatableMarkdownView, { content, annotationsEnabled: false })],
  ["TranscriptViewer", () => createElement(TranscriptViewer, { sessionId: "s1" })],
];

async function clickLink(element: ReactElement): Promise<HTMLAnchorElement> {
  await mount(element);
  const link = host.querySelector("a");
  if (!link) throw new Error("link not rendered");
  invoke.mockClear();
  await act(async () => {
    link.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true }));
  });
  return link;
}

describe.each(SURFACES)("markdown links in %s", (_name, surface) => {
  const render = (content: string) => {
    transcript = content;
    return clickLink(surface(content));
  };

  it("opens an https link in the system browser", async () => {
    await render("[docs](https://example.com)");

    expect(openShell.mock.calls).toEqual([["https://example.com"]]);
    expect(preventedByApp).toBe(true);
  });

  it.each(["javascript:alert(1)", "file:///etc/hosts"])("neither opens nor navigates to %s", async (href) => {
    await render(`[bad](${href})`);

    expect(openShell).not.toHaveBeenCalled();
    expect(invoke).not.toHaveBeenCalled();
    expect(preventedByApp).toBe(true);
  });

  it("leaves an in-page link to the webview", async () => {
    const link = await render("[up](#section)");

    expect(link.getAttribute("href")).toBe("#section");
    expect(openShell).not.toHaveBeenCalled();
    expect(preventedByApp).toBe(false);
  });

  it("routes an obsidian link to the vault opener", async () => {
    await render("[note](obsidian://open?vault=v&file=n)");

    expect(invoke.mock.calls).toEqual([["obsidian_open_uri", { uri: "obsidian://open?vault=v&file=n" }]]);
    expect(openShell).not.toHaveBeenCalled();
    expect(preventedByApp).not.toBe(false);
  });
});

describe("wikilink navigation in MarkdownView", () => {
  it("hands an obsidian link to onWikilinkNavigate", async () => {
    const onWikilinkNavigate = vi.fn();

    await clickLink(
      createElement(MarkdownView, { content: "[note](obsidian://open?vault=v&file=n)", onWikilinkNavigate }),
    );

    expect(onWikilinkNavigate.mock.calls).toEqual([["obsidian://open?vault=v&file=n"]]);
    expect(invoke).not.toHaveBeenCalled();
  });
});
