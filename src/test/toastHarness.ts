// @vitest-environment happy-dom
import { act, createElement, type ComponentType, type ReactNode } from "react";
import { createRoot, type Root } from "react-dom/client";
import { expect, vi } from "vitest";
import type { ToasterPosition } from "@/lib/browser/toasterPosition";

Object.assign(globalThis, {
  IS_REACT_ACT_ENVIRONMENT: true,
  // Base UI's own test switch: without it a closed toast stays in the DOM until the next frame.
  BASE_UI_ANIMATIONS_DISABLED: true,
});

export interface ToastInput {
  id?: string;
  message: string;
  description?: ReactNode;
  type: "success" | "error" | "info";
  action?: { label: string; onClick: () => void };
  duration?: number | null;
  onClose?: () => void;
  skipHistory?: boolean;
}

export const CLOSE = "Close notification";

// A glob, so that a module which is not built yet fails as an assertion instead of an import error.
const modules = import.meta.glob([
  "../stores/toast.ts",
  "../stores/jotaiStore.ts",
  "../components/ui/toaster.tsx",
  "../lib/toastKeyGuard.ts",
]);

async function load(path: string, names: string[]): Promise<Record<string, unknown>> {
  const loader = modules[path];
  expect(loader, `module src/${path.slice(3)} does not exist`).toBeDefined();
  const loaded = (await loader()) as Record<string, unknown>;
  for (const name of names) {
    expect(loaded[name], `src/${path.slice(3)} has no export "${name}"`).toBeDefined();
  }
  return loaded;
}

export interface ToastApp {
  raise: (toast: ToastInput) => Promise<string>;
  dismiss: (id: string) => Promise<void>;
  show: (position?: ToasterPosition) => Promise<void>;
  store: { get: <T>(atom: unknown) => T; set: (atom: unknown, value: unknown) => unknown };
}

let root: Root | null = null;
let host: HTMLElement | null = null;
let uninstallGuard: (() => void) | null = null;

/// A fresh copy of the app's toast modules. The region is not on screen until `show()`.
export async function loadToastApp(): Promise<ToastApp> {
  vi.resetModules();
  const facade = await load("../stores/toast.ts", ["toastsAtom", "dismissToast"]);
  const { appStore } = await load("../stores/jotaiStore.ts", ["appStore"]);
  const store = appStore as ToastApp["store"];
  const { Toaster } = await load("../components/ui/toaster.tsx", ["Toaster"]);
  const region = Toaster as ComponentType<{ position: ToasterPosition }>;

  return {
    store,
    raise: async (toast) => {
      let id: unknown;
      await act(async () => {
        id = store.set(facade.toastsAtom, toast);
      });
      await settle();
      return id as string;
    },
    dismiss: async (id) => {
      await act(async () => (facade.dismissToast as (id: string) => void)(id));
      await settle();
    },
    show: async (position = "bottom-right") => {
      if (!root) {
        host = document.body.appendChild(document.createElement("div"));
        root = createRoot(host);
      }
      const mounted = root;
      await act(async () => mounted.render(createElement(region, { position })));
      await settle();
    },
  };
}

/// The key guard, installed the way `main.tsx` does it: before anything else listens.
export async function installGuard(): Promise<void> {
  const guard = await load("../lib/toastKeyGuard.ts", ["installToastKeyGuard"]);
  uninstallGuard = (guard.installToastKeyGuard as () => () => void)();
}

export async function unmountToasts(): Promise<void> {
  const mounted = root;
  if (mounted) await act(async () => mounted.unmount());
  uninstallGuard?.();
  uninstallGuard = null;
  root = null;
  host?.remove();
  host = null;
  document.body.innerHTML = "";
}

export async function advance(ms: number): Promise<void> {
  await act(async () => {
    await vi.advanceTimersByTimeAsync(ms);
  });
}

/// Lets effects, microtasks and zero-delay work run without moving the clock a toast counts with.
export async function settle(): Promise<void> {
  await advance(0);
}

export function toasts(): HTMLElement[] {
  return Array.from(document.querySelectorAll<HTMLElement>("[data-toast-id]"));
}

function referenced(toast: HTMLElement, attribute: string): string | null {
  const id = toast.getAttribute(attribute);
  return (id && document.getElementById(id)?.textContent) || null;
}

export const titleOf = (toast: HTMLElement) => referenced(toast, "aria-labelledby");
export const descriptionOf = (toast: HTMLElement) => referenced(toast, "aria-describedby");
export const titles = () => toasts().map(titleOf);

export function toastTitled(title: string): HTMLElement {
  const found = toasts().find((toast) => titleOf(toast) === title);
  expect(found, `no toast titled "${title}"; showing: ${titles().join(", ") || "none"}`).toBeDefined();
  return found as HTMLElement;
}

export const nameOf = (button: Element) => button.getAttribute("aria-label") ?? button.textContent?.trim() ?? "";

export const buttonNames = (toast: HTMLElement) => Array.from(toast.querySelectorAll("button"), nameOf);

export function button(toast: HTMLElement, name: string): HTMLButtonElement {
  const found = Array.from(toast.querySelectorAll("button")).find((el) => nameOf(el) === name);
  expect(found, `no button "${name}" in "${titleOf(toast)}"`).toBeDefined();
  return found as HTMLButtonElement;
}

export function regionElement(): HTMLElement {
  const found = document.querySelector<HTMLElement>("[data-toast-region]");
  expect(found, "no [data-toast-region]").not.toBeNull();
  return found as HTMLElement;
}

export const focusInRegion = () => regionElement().contains(document.activeElement);

export async function click(element: HTMLElement): Promise<void> {
  await act(async () => element.click());
  await settle();
}

export async function focus(element: HTMLElement): Promise<void> {
  await act(async () => element.focus());
  await settle();
}

export async function fire(target: EventTarget, event: Event): Promise<void> {
  await act(async () => {
    target.dispatchEvent(event);
  });
  await settle();
}

/// A focus or blur of the window itself. happy-dom reports another object as the target of an event
/// dispatched on `window`, which a listener that asks "was it the window?" would ignore.
export const fireOnWindow = (type: "blur" | "focus") => {
  const event = new FocusEvent(type);
  Object.defineProperty(event, "composedPath", { value: () => [window] });
  return fire(window, event);
};

const KEY_CODES: Record<string, string> = { " ": "Space", j: "KeyJ" };

/// happy-dom runs no default action: a caller asserts `defaultPrevented` and then acts itself.
export async function press(
  key: string,
  mods: { shiftKey?: boolean; ctrlKey?: boolean; altKey?: boolean } = {},
  target: EventTarget = document.activeElement ?? document.body,
): Promise<KeyboardEvent> {
  const event = new KeyboardEvent("keydown", {
    key,
    code: KEY_CODES[key] ?? key,
    bubbles: true,
    cancelable: true,
    ...mods,
  });
  await fire(target, event);
  return event;
}

export const hover = (toast: HTMLElement) =>
  fire(toast, new MouseEvent("mouseover", { bubbles: true, cancelable: true, relatedTarget: document.body }));

export const unhover = (toast: HTMLElement) =>
  fire(toast, new MouseEvent("mouseout", { bubbles: true, cancelable: true, relatedTarget: document.body }));

/// A real press is `pointerdown` then `mousedown`; returns the latter, whose default moves focus.
export async function pointerPress(target: HTMLElement): Promise<MouseEvent> {
  await fire(target, new PointerEvent("pointerdown", { bubbles: true, cancelable: true, pointerType: "mouse" }));
  const down = new MouseEvent("mousedown", { bubbles: true, cancelable: true });
  await fire(target, down);
  return down;
}

export function row(name: string): HTMLElement {
  const element = document.body.appendChild(document.createElement("div"));
  element.tabIndex = 0;
  element.textContent = name;
  return element;
}

export interface TerminalStandIn {
  element: HTMLTextAreaElement | null;
  /// Keys the terminal kept for the PTY.
  sent: string[];
}

/// Mirrors the terminal's keydown rule: a key that does not pass through is sent to the PTY.
export function mountTerminal(
  terminal: TerminalStandIn,
  passes: (event: KeyboardEvent) => boolean,
): HTMLTextAreaElement {
  const element = document.body.appendChild(document.createElement("textarea"));
  terminal.element = element;
  terminal.sent = [];
  element.addEventListener("keydown", (event) => {
    if (passes(event)) return;
    event.preventDefault();
    terminal.sent.push(event.key);
  });
  return element;
}
