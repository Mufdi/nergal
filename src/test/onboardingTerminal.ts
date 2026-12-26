import { vi } from "vitest";

/// Stand-in for the canvas terminal: "giving a terminal the keyboard" focuses the textarea that the
/// harness renders for the focused pane or for the Quake shell.

const holder = globalThis as typeof globalThis & { __focusedPaneKey?: () => string | null };

export const focusActive = vi.fn((region: "center" | "quake" = "center") => {
  const key = region === "quake" ? "quake" : (holder.__focusedPaneKey?.() ?? null);
  document.querySelector<HTMLElement>(`textarea[data-test-terminal="${key}"]`)?.focus();
});
export const hasTerminal = vi.fn(() => true);
export const hasFindEntry = vi.fn(() => false);
export const openTerminalFind = vi.fn();
export const fitActive = vi.fn();
export const sendSpecialKeyToActive = vi.fn();
export const destroy = vi.fn();
export const dropShellEntry = vi.fn();
export const setTheme = vi.fn();
