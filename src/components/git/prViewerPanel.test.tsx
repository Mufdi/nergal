// @vitest-environment happy-dom
// The world goes first: loading a store before the app components leaves a shortcut without keys.
import {
  activeChunk,
  chunk,
  diff,
  diffAt,
  file,
  generated,
  later,
  open,
  pickerShown,
  press,
  rightPanel,
  sectionTitles,
  shownChunks,
  useClock,
} from "@/test/prGuideWorld";
import { act, fireEvent } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { PR_DIFF_TTL_MS } from "@/stores/git";
import { appStore } from "@/stores/jotaiStore";
import { focusZoneAtom, type FocusZone } from "@/stores/shortcuts";
import { closeFullView, openFullView, resetNextWorld, setAuto } from "@/test/prGuideNextWorld";
import { backend, callsOf } from "@/test/prGuideTauri";

vi.mock("@/lib/tauri", () => import("@/test/prGuideNextTauri"));
vi.mock("@tauri-apps/plugin-shell", () => ({ open: async () => {} }));
vi.mock("@/stores/toast", () => import("@/test/fakeToast"));

let outside: HTMLButtonElement;

beforeEach(() => {
  useClock();
  resetNextWorld();
  const sidebar = document.createElement("div");
  sidebar.dataset.focusZone = "sidebar";
  outside = document.createElement("button");
  sidebar.append(outside);
  document.body.append(sidebar);
});
afterEach(() => {
  outside.parentElement?.remove();
  vi.useRealTimers();
});

async function focusOutside(zone: FocusZone = "sidebar") {
  await act(async () => {
    outside.focus();
    appStore.set(focusZoneAtom, zone);
  });
}

describe("The viewer takes its keys only from the panel", () => {
  it("G on a sidebar row neither switches the view nor starts a run", async () => {
    setAuto(true);
    await open();
    await focusOutside();

    await press("KeyG");

    expect(diffAt()).toBe("a.ts 1/2");
    expect(generated()).toEqual([]);
  });

  it.each(["KeyJ", "KeyV", "KeyA", "KeyM"])("%s on a sidebar row is left alone", async (code) => {
    await open();
    await focusOutside();
    const calls = backend.calls.length;
    const before = rightPanel().textContent;

    let untouched = false;
    await act(async () => {
      untouched = fireEvent.keyDown(outside, { code, key: code });
    });

    expect(untouched).toBe(true);
    expect(diffAt()).toBe("a.ts 1/2");
    expect(rightPanel().textContent).toBe(before);
    expect(backend.calls).toHaveLength(calls);
  });

  it("A focus inside the panel is enough, and so is the panel zone", async () => {
    setAuto(true);
    await open();
    await act(async () => {
      appStore.set(focusZoneAtom, "sidebar");
      rightPanel().querySelector<HTMLElement>("[tabindex='-1']")!.focus();
    });
    await press("KeyG");
    expect(sectionTitles()).toEqual(["All changes"]);
    expect(generated()).toHaveLength(1);

    await focusOutside("panel");
    await press("KeyJ");
    expect(activeChunk()).toBe(2);
  });

  it("The full view keeps its keys whatever the zone below it", async () => {
    await open();
    await focusOutside();
    const view = await openFullView();

    await press("KeyG");

    expect(sectionTitles(view)).toEqual(["All changes"]);
  });

  it("The file picker opened from outside the panel takes the keys", async () => {
    await open();
    await focusOutside("terminal");

    await act(async () => void document.dispatchEvent(new CustomEvent("nergal:toggle-file-picker")));
    expect(pickerShown()).toBe(true);
    await press("KeyJ");
    await press("Enter");

    expect(pickerShown()).toBe(false);
    expect(diffAt()).toBe("b.ts 1/1");
  });
});

describe("The panel takes the newer diff that the full view read", () => {
  const NEWER = diff(
    file("0new.ts", chunk("zero")),
    file("a.ts", chunk("one"), chunk("two", 20), chunk("late", 40)),
    file("b.ts", chunk("three")),
  );

  async function readInFullView() {
    await open();
    await press("KeyG");
    await press("KeyJ");
    expect(activeChunk()).toBe(2);
    backend.diffs[12] = NEWER;
    later(PR_DIFF_TTL_MS + 1);
    await openFullView();
    await closeFullView();
  }

  it("shows it in its place, without another read", async () => {
    await readInFullView();

    expect(shownChunks()).toEqual([1, 2, 3, 4, 5]);
    expect(rightPanel().textContent).toContain("zero-new");
    expect(activeChunk()).toBe(3);
    expect(callsOf("get_pr_diff")).toHaveLength(2);
  });

  it("V marks the text that is on the screen", async () => {
    await readInFullView();
    await press("KeyG");
    expect(diffAt()).toBe("a.ts 2/3");

    await press("KeyV");

    const saved = callsOf("set_pr_file_viewed");
    expect(saved).toHaveLength(1);
    expect(JSON.stringify(saved[0])).toContain("late-new");
  });
});
