// @vitest-environment happy-dom
import { Provider } from "jotai";
import { act, createElement, type ComponentType } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { shouldPassThrough } from "@/components/terminal/passThrough";
import {
  advance,
  button,
  CLOSE,
  click,
  focus,
  focusInRegion,
  hover,
  installGuard,
  loadToastApp,
  mountTerminal,
  nameOf,
  pointerPress,
  press,
  regionElement,
  row,
  titleOf,
  titles,
  toastTitled,
  toasts,
  unhover,
  unmountToasts,
  type TerminalStandIn,
  type ToastApp,
} from "@/test/toastHarness";

const terminal = vi.hoisted(() => ({ element: null, sent: [], onScreen: true }) as {
  element: HTMLTextAreaElement | null;
  sent: string[];
  onScreen: boolean;
});
vi.mock("@/components/terminal/terminalService", () => ({
  hasActiveTerminal: () => terminal.onScreen,
  focusActive: () => terminal.element?.focus(),
}));
vi.mock("@/lib/tauri", () => ({ invoke: vi.fn(), listen: () => Promise.resolve(() => {}) }));
vi.mock("@/components/plan/DiffView", () => ({ DiffView: () => null }));
vi.mock("@/components/git/ConflictsPanel", () => ({ ConflictsPanel: () => null }));
vi.mock("@/components/git/PrViewer", () => ({ PrViewer: () => null }));

let app: ToastApp;
let listeners = new AbortController();

// `passThrough` must read the same facade instance the region renders, so it is loaded after the reset.
const passThroughModule = import.meta.glob<{ shouldPassThrough: typeof shouldPassThrough }>(
  "../components/terminal/passThrough.ts",
);

beforeEach(async () => {
  vi.useFakeTimers();
  app = await loadToastApp();
  await installGuard();
  await app.show();
  const loaded = await Object.values(passThroughModule)[0]();
  mountTerminal(terminal as TerminalStandIn, loaded.shouldPassThrough);
  terminal.onScreen = true;
  listeners = new AbortController();
});

afterEach(async () => {
  listeners.abort();
  await unmountToasts();
  vi.useRealTimers();
});

const terminalElement = () => terminal.element as HTMLTextAreaElement;

/// A panel key handler of the app, in both phases, registered after the guard like the real ones.
function appListener(): string[] {
  const seen: string[] = [];
  for (const capture of [true, false]) {
    window.addEventListener("keydown", (event) => seen.push(event.key), { capture, signal: listeners.signal });
  }
  return seen;
}

const withUndo = (message: string, onClick = () => {}) => ({
  message,
  type: "info" as const,
  duration: null,
  action: { label: "Undo", onClick },
});

/// Frames a terminal refocus waits for.
const nextFrame = () => advance(50);

async function toRegion(from: HTMLElement | null): Promise<void> {
  if (from) await focus(from);
  await press("F6");
  expect(focusInRegion(), "F6 did not move the focus to the toast region").toBe(true);
}

describe("keyboard and focus of the toast region", () => {
  it("Toasts never take the focus", async () => {
    await focus(terminalElement());
    const toast = { ...withUndo("Agent: tabs.open"), id: "agent-activity" };
    const steps: (Element | null)[] = [];

    await app.raise(toast);
    steps.push(document.activeElement);
    await app.raise({ ...toast, message: "Agent: tabs.close", action: undefined });
    steps.push(document.activeElement);
    await app.dismiss("agent-activity");
    await nextFrame();
    steps.push(document.activeElement);

    expect(steps).toEqual([terminalElement(), terminalElement(), terminalElement()]);
  });

  it("Tab and Escape work inside the region", async () => {
    const onClick = vi.fn();
    await app.raise(withUndo("Session closed", onClick));
    await toRegion(terminalElement());
    const toast = toastTitled("Session closed");

    for (const next of [toast, button(toast, "Undo")]) {
      const tab = await press("Tab");
      expect(tab.defaultPrevented).toBe(false);
      await focus(next);
    }
    expect(document.activeElement?.closest("[data-native-tab]")).not.toBeNull();
    await press("Escape");
    await advance(100);

    expect(terminal.sent).toEqual([]);
    expect(toasts()).toEqual([]);
    expect(onClick).not.toHaveBeenCalled();
  });

  it("F6 from the terminal reaches the toasts", async () => {
    await app.raise({ message: "Copied", type: "success", duration: null });

    await toRegion(terminalElement());
    await press("F6");
    await nextFrame();

    expect(document.activeElement).toBe(terminalElement());
    expect(terminal.sent).toEqual([]);
  });

  it("Keys on a toast button do not reach the panel", async () => {
    const panel = row("Session row");
    await focus(panel);
    const undone: string[] = [];
    const seen = appListener();
    const onUndo = async (title: string) => {
      await app.raise(withUndo(title, () => undone.push(title)));
      const undo = button(toastTitled(title), "Undo");
      await focus(undo);
      return undo;
    };

    let undo = await onUndo("first");
    expect((await press("j")).defaultPrevented).toBe(true);
    expect((await press("Enter")).defaultPrevented).toBe(false);
    await click(undo);
    await advance(100);
    undo = await onUndo("second");
    expect((await press(" ")).defaultPrevented).toBe(false);
    await click(undo);
    await advance(100);
    await onUndo("third");
    await press("Escape");
    await advance(100);

    expect(undone).toEqual(["first", "second"]);
    expect(toasts()).toEqual([]);
    expect(seen).toEqual([]);
  });

  it("Tab reaches every toast, newest first", async () => {
    await app.raise(withUndo("Older"));
    await app.raise({ message: "Newer", type: "info", duration: null, action: { label: "Copy text", onClick: () => {} } });
    await toRegion(terminalElement());

    const stops = Array.from(regionElement().querySelectorAll<HTMLElement>("[data-toast-id], [data-toast-id] button"));
    const visited: string[] = [];
    for (const stop of stops) {
      expect((await press("Tab")).defaultPrevented).toBe(false);
      await focus(stop);
      expect(document.activeElement).toBe(stop);
      expect(stop.tabIndex).toBeGreaterThanOrEqual(0);
      visited.push(stop.hasAttribute("data-toast-id") ? `toast ${titleOf(stop)}` : nameOf(stop));
    }

    expect(visited).toEqual(["toast Newer", "Copy text", CLOSE, "toast Older", "Undo", CLOSE]);
  });

  it("F6 is ignored while a dialog is open", async () => {
    await app.raise({ message: "Copied", type: "success", duration: null });
    const dialog = document.body.appendChild(document.createElement("div"));
    dialog.setAttribute("role", "dialog");
    dialog.setAttribute("data-slot", "dialog-content");
    const confirm = dialog.appendChild(document.createElement("button"));
    await focus(confirm);

    await press("F6");

    expect(document.activeElement).toBe(confirm);
  });

  it("F6 reaches the toasts in a zen view", async () => {
    const zen = import.meta.glob<Record<string, unknown>>([
      "../components/zen/ZenMode.tsx",
      "../stores/zenMode.ts",
      "../stores/conflict.ts",
      "../stores/workspace.ts",
    ]);
    const { GitFullView } = await zen["../components/zen/ZenMode.tsx"]();
    const { zenModeAtom, prZenAtom } = await zen["../stores/zenMode.ts"]();
    const { conflictsZenOpenAtom } = await zen["../stores/conflict.ts"]();
    const { activeSessionIdAtom } = await zen["../stores/workspace.ts"]();
    await app.raise({ message: "Copied", type: "success", duration: null });
    const host = document.body.appendChild(document.createElement("div"));
    const view: Root = createRoot(host);
    await act(async () =>
      view.render(
        createElement(Provider, { store: app.store as never }, createElement(GitFullView as ComponentType)),
      ),
    );
    const closed = { open: false, filePath: null, sessionId: null, files: [], currentIndex: 0, commit: null };
    const open = { ...closed, open: true, filePath: "a.ts", sessionId: "s1", files: ["a.ts"] };
    const pr = { workspaceId: "w1", prNumber: 7, title: "t", state: "OPEN", url: "", baseRefName: "main", headRefName: "b", updatedAt: "" };
    const views: [string, () => void][] = [
      ["git", () => app.store.set(zenModeAtom, open)],
      [
        "conflicts",
        () => {
          app.store.set(zenModeAtom, closed);
          app.store.set(activeSessionIdAtom, "s1");
          app.store.set(conflictsZenOpenAtom, true);
        },
      ],
      [
        "pull request",
        () => {
          app.store.set(conflictsZenOpenAtom, false);
          app.store.set(prZenAtom, pr);
        },
      ],
    ];
    const reached: [string, boolean][] = [];

    for (const [name, openView] of views) {
      await act(async () => openView());
      const dialog = host.querySelector<HTMLElement>('[role="dialog"]');
      expect(dialog, `the ${name} view did not render`).not.toBeNull();
      const inside = dialog!.appendChild(document.createElement("button"));
      await focus(inside);
      await press("F6");
      reached.push([name, focusInRegion()]);
      inside.remove();
    }
    await act(async () => view.unmount());

    expect(reached).toEqual([
      ["git", true],
      ["conflicts", true],
      ["pull request", true],
    ]);
  });

  it("F6 with a modifier never moves the focus", async () => {
    await app.raise({ message: "Copied", type: "success", duration: null });
    const panel = row("Session row");
    await focus(panel);

    for (const mods of [{ shiftKey: true }, { ctrlKey: true }, { altKey: true }]) {
      await press("F6", mods);
      expect(document.activeElement, JSON.stringify(mods)).toBe(panel);
    }
  });

  it("A pointer press on a toast does not take the focus", async () => {
    await app.raise({ message: "Copied", type: "success" });
    await focus(terminalElement());
    await advance(1000);
    const toast = toastTitled("Copied");

    await hover(toast);
    const down = await pointerPress(document.getElementById(toast.getAttribute("aria-labelledby")!)!);
    await unhover(toast);
    await press("j");

    expect(down.defaultPrevented).toBe(true);
    expect(document.activeElement).toBe(terminalElement());
    expect(terminal.sent).toEqual(["j"]);
    await advance(4999);
    expect(titles()).toEqual(["Copied"]);
    await advance(1);
    expect(titles()).toEqual([]);
  });

  it("A pointer press on the region outside a toast does not take the focus", async () => {
    for (let n = 1; n <= 8; n += 1) await app.raise({ message: `P${n}`, type: "info", duration: null });
    await focus(terminalElement());
    // Gap, padding and scrollbar track belong to the elements between a toast and the region wrapper.
    const surfaces: HTMLElement[] = [];
    for (let el = toasts()[0].parentElement; el && el !== regionElement(); el = el.parentElement) surfaces.push(el);
    surfaces.push(regionElement());

    for (const surface of surfaces) {
      const down = await pointerPress(surface);
      expect(down.defaultPrevented, surface.outerHTML.slice(0, 80)).toBe(true);
      expect(document.activeElement).toBe(terminalElement());
    }
  });

  it("Leaving returns the keyboard when the focus started on nothing", async () => {
    await app.raise({ message: "Copied", type: "success", duration: null });
    const ways = [["F6", {}], ["Tab", { shiftKey: true }], ["Escape", {}]] as const;

    for (const [key, mods] of ways) {
      await focus(terminalElement());
      terminalElement().blur();
      expect(document.activeElement).toBe(document.body);
      await toRegion(null);

      await press(key, mods);
      await nextFrame();

      expect(document.activeElement, key).toBe(terminalElement());
    }
  });

  it("Leaving returns the keyboard when the previous element is gone", async () => {
    await app.raise({ message: "Copied", type: "success", duration: null });
    terminal.onScreen = false;
    const panel = row("Session row");
    await toRegion(panel);
    panel.remove();

    await press("F6");
    await nextFrame();

    expect(focusInRegion()).toBe(false);
    const seen = appListener();
    await press("j");
    expect(seen).toEqual(["j", "j"]);
  });

  it("Tab past the last button leaves the region", async () => {
    await app.raise(withUndo("Session closed"));
    await toRegion(terminalElement());
    await focus(button(toastTitled("Session closed"), CLOSE));

    const tab = await press("Tab");
    await nextFrame();

    expect(tab.defaultPrevented).toBe(true);
    expect(document.activeElement).toBe(terminalElement());
  });

  it("A replacement keeps the focus on its toast", async () => {
    const toast = { ...withUndo("Session closed"), id: "x" };
    await app.raise(toast);
    await focus(button(toastTitled("Session closed"), "Undo"));

    await app.raise({ ...toast, message: "Done", action: undefined });

    expect(titles()).toEqual(["Done"]);
    expect(document.activeElement).toBe(toastTitled("Done"));
  });

  it("A replacement that keeps the action keeps the focus on the button", async () => {
    const view = { label: "View", onClick: () => {} };
    for (const [id, name] of [["a", "View"], ["b", CLOSE]] as const) {
      const toast = { id, message: "Agent: tabs.open", type: "info" as const, duration: null, action: view };
      await app.raise(toast);
      await focus(button(toastTitled("Agent: tabs.open"), name));

      await app.raise({ ...toast, message: "Agent: tabs.close" });

      const replaced = toastTitled("Agent: tabs.close");
      expect(document.activeElement, name).toBe(button(replaced, name));
      await app.dismiss(id);
      await advance(100);
    }
  });
});
