// @vitest-environment happy-dom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import {
  button,
  CLOSE,
  focus,
  installGuard,
  loadToastApp,
  press,
  titleOf,
  toasts,
  toastTitled,
  unmountToasts,
  type ToastApp,
} from "@/test/toastHarness";

vi.mock("@/components/terminal/terminalService", () => ({
  hasActiveTerminal: () => false,
  focusActive: () => {},
}));
vi.mock("@/lib/tauri", () => ({ invoke: vi.fn(), listen: () => Promise.resolve(() => {}) }));

let app: ToastApp;

beforeEach(async () => {
  vi.useFakeTimers();
  app = await loadToastApp();
  await installGuard();
  await app.show();
});

afterEach(async () => {
  await unmountToasts();
  vi.useRealTimers();
});

function exposedText(element: Element): string {
  const copy = element.cloneNode(true) as Element;
  for (const hidden of copy.querySelectorAll('[aria-hidden="true"]')) hidden.remove();
  return copy.textContent ?? "";
}

/// happy-dom has no layout: gives the description a height and a scroll position of its own.
function layOut(toast: HTMLElement, content: number, visible: number): () => number {
  const description = document.getElementById(toast.getAttribute("aria-describedby")!)!;
  let top = 0;
  const moveTo = (next: number) => (top = Math.min(Math.max(next, 0), content - visible));
  const by = (x: number | ScrollToOptions = 0, y = 0) => moveTo(top + (typeof x === "number" ? y : (x.top ?? 0)));
  const to = (x: number | ScrollToOptions = 0, y = 0) => moveTo(typeof x === "number" ? y : (x.top ?? top));
  Object.defineProperties(description, {
    scrollHeight: { value: content },
    clientHeight: { value: visible },
    scrollTop: { get: () => top, set: moveTo },
    scrollBy: { value: by },
    scrollTo: { value: to },
  });
  return () => top;
}

describe("toast region, frontend review", () => {
  it("An error toast says so to assistive technology", async () => {
    await app.raise({ message: "Agent: tab.focus", description: "by s1", type: "error" });
    await app.raise({ message: "Agent: tab.focus", description: "by s1", type: "info" });

    const [info, error] = toasts();
    expect(exposedText(error).startsWith("Error: "), exposedText(error)).toBe(true);
    expect(exposedText(info).startsWith("Error: ")).toBe(false);
    expect([titleOf(error), titleOf(info)]).toEqual(["Agent: tab.focus", "Agent: tab.focus"]);
  });

  it.each(["toast", "close button"])("The arrows scroll a long description: focus on the %s", async (target) => {
    await app.raise({ message: "Long", description: "many paths", type: "error", duration: null });
    await app.raise({ message: "Short", description: "one path", type: "error", duration: null });
    const stop = (title: string) => (target === "toast" ? toastTitled(title) : button(toastTitled(title), CLOSE));
    const longTop = layOut(toastTitled("Long"), 400, 120);
    const shortTop = layOut(toastTitled("Short"), 100, 120);

    await focus(stop("Long"));
    const tops = [longTop()];
    for (const key of ["ArrowDown", "PageDown", "ArrowUp"]) {
      await press(key);
      tops.push(longTop());
    }

    const [start, down, further, up] = tops;
    expect({ down: down > start, further: further > down, up: up < further }, `scroll positions ${tops}`).toEqual({
      down: true,
      further: true,
      up: true,
    });

    await focus(stop("Short"));
    for (const key of ["ArrowDown", "PageDown", "ArrowUp"]) {
      expect((await press(key)).defaultPrevented, key).toBe(false);
    }
    expect(shortTop()).toBe(0);
  });
});
