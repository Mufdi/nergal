// @vitest-environment happy-dom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { shouldPassThrough } from "@/components/terminal/passThrough";
import {
  advance,
  button,
  CLOSE,
  click,
  focus,
  focusInRegion,
  installGuard,
  loadToastApp,
  mountTerminal,
  pointerPress,
  press,
  row,
  titles,
  toastTitled,
  unmountToasts,
  type TerminalStandIn,
  type ToastApp,
} from "@/test/toastHarness";

// Base UI reads the user agent once at import and, under a test DOM, assumes a visible focus ring
// without asking the element. WebKitGTK often shows none after a script focus.
vi.hoisted(() => {
  Object.defineProperty(navigator, "userAgent", {
    configurable: true,
    get: () => "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.0 Safari/605.1.15",
  });
});

const terminal = vi.hoisted(() => ({ element: null, sent: [] }) as {
  element: HTMLTextAreaElement | null;
  sent: string[];
});
vi.mock("@/components/terminal/terminalService", () => ({
  hasActiveTerminal: () => true,
  focusActive: () => terminal.element?.focus(),
}));
vi.mock("@/lib/tauri", () => ({ invoke: vi.fn(), listen: () => Promise.resolve(() => {}) }));

let app: ToastApp;

const passThroughModule = import.meta.glob<{ shouldPassThrough: typeof shouldPassThrough }>(
  "../components/terminal/passThrough.ts",
);

beforeEach(async () => {
  vi.useFakeTimers();
  const matches = Element.prototype.matches;
  vi.spyOn(Element.prototype, "matches").mockImplementation(function (this: Element, selector: string) {
    return selector === ":focus-visible" ? false : matches.call(this, selector);
  });
  app = await loadToastApp();
  await installGuard();
  await app.show();
  const loaded = await Object.values(passThroughModule)[0]();
  mountTerminal(terminal as TerminalStandIn, loaded.shouldPassThrough);
});

afterEach(async () => {
  await unmountToasts();
  vi.restoreAllMocks();
  vi.useRealTimers();
});

const terminalElement = () => terminal.element as HTMLTextAreaElement;

async function f6ToToast(title: string): Promise<HTMLElement> {
  await press("F6");
  expect(focusInRegion(), "F6 did not move the focus to the toast region").toBe(true);
  const toast = toastTitled(title);
  await focus(toast);
  return toast;
}

describe("focus without a visible ring", () => {
  it("Keyboard focus stops the countdown without a focus ring", async () => {
    await app.raise({ message: "Copied", type: "success" });
    await focus(terminalElement());
    await advance(5000);
    await f6ToToast("Copied");

    await advance(10_000);
    expect(titles()).toEqual(["Copied"]);
    await focus(terminalElement());
    await advance(5999);
    expect(titles()).toEqual(["Copied"]);
    await advance(1);
    expect(titles()).toEqual([]);
  });

  it("An earlier pointer press does not decide where a closed toast returns the focus", async () => {
    await app.raise({ message: "Unsaved text recovered", type: "info", duration: null });
    await focus(terminalElement());
    await pointerPress(toastTitled("Unsaved text recovered"));
    const panel = row("Session row");
    await focus(panel);
    await f6ToToast("Unsaved text recovered");

    await press("Escape");
    await advance(100);

    expect(titles()).toEqual([]);
    expect(document.activeElement).toBe(panel);
  });

  it("Closing the focused toast after starting on nothing goes to the terminal", async () => {
    const ways: [string, (toast: HTMLElement) => Promise<unknown>][] = [
      ["Escape", () => press("Escape")],
      ["close button", (toast) => click(button(toast, CLOSE))],
      ["app", () => app.dismiss("only")],
    ];

    for (const [name, close] of ways) {
      await app.raise({ id: "only", message: "Only", type: "info", duration: null });
      await focus(terminalElement());
      terminalElement().blur();
      const toast = await f6ToToast("Only");

      await close(toast);
      await advance(100);

      expect(titles(), name).toEqual([]);
      expect(document.activeElement, name).toBe(terminalElement());
    }
  });
});
