// @vitest-environment happy-dom
import { createPreviewWorld, type PreviewWorld } from "@/test/markdownPreviewHarness";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { runUiAction } from "@/lib/ctl/uiAction";
import { appStore } from "@/stores/jotaiStore";
import { cancelLeaderPending } from "@/stores/leader";
import { tabStateMapAtom } from "@/stores/rightPanel";
import { fake } from "@/test/fakeFileBackend";

const ID = "toggle-markdown-preview";

let w: PreviewWorld;

beforeEach(() => {
  vi.useFakeTimers();
  fake.reset();
  w = createPreviewWorld();
});

afterEach(() => {
  cancelLeaderPending();
  vi.useRealTimers();
});

async function agentToggles(): Promise<unknown> {
  let result: unknown;
  await w.run(() => {
    try {
      result = runUiAction({ id: ID });
    } catch (error) {
      result = error;
    }
  });
  return result;
}

const editorHasFocus = () => w.view().dom.contains(document.activeElement);
const focusedSurfaceWith = (heading: HTMLElement | null) =>
  heading !== null &&
  document.activeElement?.hasAttribute("data-scrollable") === true &&
  document.activeElement.contains(heading);

describe("Keyboard and focus", () => {
  it("The chord switches the mode and moves the focus", async () => {
    await w.open("a.md", "# A");
    await w.focusEditor();

    await w.leaderShiftM();
    expect(w.pressed("Preview")).toBe("true");
    expect(focusedSurfaceWith(w.heading("A"))).toBe(true);

    await w.leaderShiftM();
    expect(w.pressed("Source")).toBe("true");
    expect(editorHasFocus()).toBe(true);
  });

  it("An agent switch does not take the focus", async () => {
    await w.open("a.md", "# A");
    await w.focusEditor();

    await agentToggles();

    expect(w.pressed("Preview")).toBe("true");
    expect(editorHasFocus()).toBe(false);
    expect(focusedSurfaceWith(w.heading("A"))).toBe(false);
  });

  it("An agent is told whether the toggle did anything", async () => {
    await w.open("src/foo.ts", "const a = 1;");
    expect(await agentToggles()).toEqual({
      id: ID,
      ran: true,
      effect: false,
      reason: "the active tab is not a markdown file",
    });

    await w.open("a.md", "# A");
    expect(await agentToggles()).toEqual({ id: ID, ran: true, effect: true });
    expect(w.pressed("Preview")).toBe("true");
  });

  it("The chord ignores other tabs and other zones", async () => {
    await w.open("src/foo.ts", "const a = 1;");
    const before = appStore.get(tabStateMapAtom);
    await w.leaderShiftM();
    expect(appStore.get(tabStateMapAtom)).toEqual(before);

    await w.open("a.md", "# A");
    await w.zone("terminal");
    await w.run(() => w.terminalInput().focus());

    await w.leaderShiftM();

    expect(w.pressed("Preview")).toBe("true");
    expect(document.activeElement).toBe(w.terminalInput());
  });
});
