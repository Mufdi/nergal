// @vitest-environment happy-dom
import { Provider } from "jotai";
import { act, createElement, type ComponentType } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import {
  advance,
  fire,
  focus,
  focusInRegion,
  installGuard,
  loadToastApp,
  press,
  row,
  titles,
  toastTitled,
  toasts,
  unmountToasts,
  type ToastApp,
} from "@/test/toastHarness";

vi.mock("@/components/terminal/terminalService", () => ({
  hasActiveTerminal: () => false,
  focusActive: () => {},
}));
vi.mock("@/lib/tauri", () => ({ invoke: vi.fn(), listen: () => Promise.resolve(() => {}) }));

let app: ToastApp;
let listeners = new AbortController();

beforeEach(async () => {
  vi.useFakeTimers();
  app = await loadToastApp();
  await installGuard();
  await app.show();
  listeners = new AbortController();
});

afterEach(async () => {
  listeners.abort();
  await unmountToasts();
  vi.restoreAllMocks();
  Object.assign(globalThis, { BASE_UI_ANIMATIONS_DISABLED: true });
  vi.useRealTimers();
});

/// Gives every toast an exit animation that runs until the returned function ends it.
function holdExitAnimations(): () => Promise<void> {
  Object.assign(globalThis, { BASE_UI_ANIMATIONS_DISABLED: false });
  let end = () => {};
  const finished = new Promise<void>((resolve) => (end = resolve));
  const animation = { finished, playState: "running", pending: false, effect: null } as unknown as Animation;
  const original = Element.prototype.getAnimations;
  vi.spyOn(Element.prototype, "getAnimations").mockImplementation(function (this: Element, options) {
    return this.hasAttribute("data-toast-id") ? [animation] : original.call(this, options);
  });
  return async () => {
    await act(async () => end());
    await advance(100);
  };
}

async function drag(toast: HTMLElement, dx: number, dy: number): Promise<void> {
  const text = document.getElementById(toast.getAttribute("aria-labelledby")!)!;
  const pointer = (type: string, step: number) =>
    fire(
      text,
      new PointerEvent(type, {
        bubbles: true,
        cancelable: true,
        pointerId: 1,
        pointerType: "mouse",
        button: 0,
        clientX: 100 + dx * step,
        clientY: 100 + dy * step,
      }),
    );
  await pointer("pointerdown", 0);
  // The library takes its start point from the first move, not from the press.
  for (const step of [0, 1 / 3, 2 / 3, 1]) await pointer("pointermove", step);
  await pointer("pointerup", 1);
  await advance(100);
}

describe("toast region, review round 1", () => {
  it("A drag across a toast does not close it", async () => {
    const onClick = vi.fn();
    await app.raise({ message: "Session deleted", type: "info", duration: null, action: { label: "Undo", onClick } });
    const showing: unknown[] = [];

    await drag(toastTitled("Session deleted"), 60, 0);
    showing.push(titles());
    if (toasts().length) await drag(toastTitled("Session deleted"), 0, 60);
    showing.push(titles());

    expect(showing).toEqual([["Session deleted"], ["Session deleted"]]);
    expect(onClick).not.toHaveBeenCalled();
  });

  it("F6 while the last toast is leaving does nothing", async () => {
    const endExit = holdExitAnimations();
    await app.raise({ id: "last", message: "Copied", type: "success", duration: null });
    const panel = row("Session row");
    await focus(panel);
    const received: string[] = [];
    window.addEventListener("keydown", (event) => event.key === "j" && received.push(event.key), {
      signal: listeners.signal,
    });
    await app.dismiss("last");
    await advance(50);
    expect(toasts(), "the exit animation is not holding the toast").toHaveLength(1);

    await press("F6");
    const afterF6 = document.activeElement === panel;
    await endExit();
    expect(toasts()).toEqual([]);
    const afterExit = document.activeElement === panel;
    await press("j");

    expect({ afterF6, afterExit, inRegion: focusInRegion(), received }).toEqual({
      afterF6: true,
      afterExit: true,
      inRegion: false,
      received: ["j"],
    });
  });

  it("F6 is ignored while the command palette is open", async () => {
    const modules = import.meta.glob<Record<string, unknown>>([
      "../components/command/CommandPalette.tsx",
      "../stores/shortcuts.ts",
    ]);
    const { CommandPalette } = await modules["../components/command/CommandPalette.tsx"]();
    const { commandPaletteOpenAtom } = await modules["../stores/shortcuts.ts"]();
    await app.raise({ message: "Copied", type: "success", duration: null });
    const host = document.body.appendChild(document.createElement("div"));
    const palette: Root = createRoot(host);
    await act(async () =>
      palette.render(
        createElement(Provider, { store: app.store as never }, createElement(CommandPalette as ComponentType)),
      ),
    );
    await act(async () => void app.store.set(commandPaletteOpenAtom, true));
    await advance(50);
    const search = host.querySelector("input");
    expect(document.activeElement, "the palette search field has no focus").toBe(search);

    await press("F6");

    const stayed = document.activeElement === search;
    await act(async () => palette.unmount());
    expect(stayed, "F6 moved the focus out of the palette").toBe(true);
  });
});
