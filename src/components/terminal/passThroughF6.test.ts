// @vitest-environment happy-dom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { shouldPassThrough } from "@/components/terminal/passThrough";
import {
  focus,
  installGuard,
  loadToastApp,
  mountTerminal,
  press,
  unmountToasts,
  type TerminalStandIn,
} from "@/test/toastHarness";

vi.mock("@/lib/tauri", () => ({ invoke: vi.fn(), listen: () => Promise.resolve(() => {}) }));

const passThroughModule = import.meta.glob<{ shouldPassThrough: typeof shouldPassThrough }>("./passThrough.ts");

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(async () => {
  await unmountToasts();
  vi.useRealTimers();
});

describe("F6 in the terminal", () => {
  it("F6 without a toast goes to the terminal", async () => {
    const app = await loadToastApp();
    await installGuard();
    await app.show();
    const loaded = await Object.values(passThroughModule)[0]();
    const terminal: TerminalStandIn = { element: null, sent: [] };
    const element = mountTerminal(terminal, loaded.shouldPassThrough);
    await focus(element);

    await press("F6");
    expect(document.activeElement).toBe(element);
    await app.raise({ message: "Copied", type: "success", duration: null });
    await press("F6", { shiftKey: true });
    expect(document.activeElement).toBe(element);

    expect(terminal.sent).toEqual(["F6", "F6"]);
  });
});
