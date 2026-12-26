// @vitest-environment happy-dom
import { act, fireEvent } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

vi.mock("@tauri-apps/api/core", async (importOriginal) =>
  (await import("@/test/specTabsBackend")).mockCore(await importOriginal<object>()),
);
vi.mock("@tauri-apps/api/event", () => ({
  listen: () => Promise.resolve(() => {}),
  emit: () => Promise.resolve(),
}));

import { change, createWorld, settle } from "@/test/specTabsWorld";

const TABS = ["proposal", "specs", "tasks"];
const list = () => [change("lean", TABS, ["alpha"])];

describe("spec panel after the review", () => {
  it("never shows the tab bar over an empty body while the change opens", async () => {
    const world = createWorld({ list });
    await settle();
    const root = world.view.container.querySelector<HTMLElement>("[data-focus-zone='panel']")!;
    const empty: string[] = [];
    let commits = 0;
    const observer = new MutationObserver(() => {
      const text = root.textContent ?? "";
      if (!text.includes("Tasks")) return;
      commits += 1;
      if (!text.includes("Loading...") && !text.includes("proposal.md")) empty.push(text);
    });
    observer.observe(root, { childList: true, subtree: true, characterData: true });

    await world.openChange("lean");
    observer.disconnect();

    expect(commits).toBeGreaterThan(0);
    expect(empty).toEqual([]);
  });

  it("keeps an unsent global comment across a session switch, apart per session", async () => {
    const world = createWorld({ list });
    const box = () => world.panel().queryByPlaceholderText(/General comment/) as HTMLTextAreaElement | null;
    const openBox = async () => {
      act(() => void document.dispatchEvent(new CustomEvent("nergal:toggle-annotation-mode")));
      await settle();
      act(() => void document.dispatchEvent(new CustomEvent("nergal:toggle-global-comment")));
      await settle();
    };
    await world.openChange("lean");
    await world.switchSession("B");
    await world.openChange("lean");
    await world.switchSession("A");
    await openBox();
    act(() => void fireEvent.change(box()!, { target: { value: "my draft" } }));

    await world.switchSession("B");
    await openBox();
    expect(box()!.value).toBe("");
    await world.switchSession("A");
    await openBox();

    expect(box()!.value).toBe("my draft");
  });

  it("returns to the opened spec when a single-spec panel goes back to Specs", async () => {
    const world = createWorld({ list });
    await world.openSpec("lean", "alpha");

    await world.choose("Tasks");
    await world.choose("Specs");

    expect(world.text("lean", "specs/alpha/spec.md")).not.toBeNull();
  });
});
