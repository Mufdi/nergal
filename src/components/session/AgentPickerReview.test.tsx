// @vitest-environment happy-dom
import { fireEvent, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

vi.mock("@/lib/tauri", async () => (await import("@/test/agentPickerBackend")).mockTauri());

import {
  chips,
  createWorld,
  issue,
  issueSearch,
  notesSearch,
  option,
  options,
  pickIssue,
  picker,
  settle,
} from "@/test/agentPickerWorld";
import { callsOf } from "@/test/agentPickerBackend";

// Most recent first, so the exact match of `fri-12` is the last one the mirror lists.
const ISSUES = [
  ...Array.from({ length: 10 }, (_, i) => issue(129 - i, `Task ${129 - i}`)),
  issue(12, "Old task"),
];

const envShellCommands = () => screen.queryAllByPlaceholderText(/^pnpm dev/);

async function composingEnter(init: KeyboardEventInit) {
  const target = document.activeElement as HTMLElement;
  const seen: Pick<KeyboardEvent, "isComposing" | "keyCode">[] = [];
  target.addEventListener("keydown", (e) => seen.push(e), { once: true });
  fireEvent.keyDown(target, { key: "Enter", code: "Enter", ...init });
  // Proves the DOM carried the composition marks, so a failure is not one of the event itself.
  expect(seen[0]).toMatchObject(init);
  await settle();
}

async function composingEnterDoesNotPick(init: KeyboardEventInit) {
  const world = createWorld({ issues: ISSUES });
  await world.openPicker();
  const linear = (await issueSearch()) as HTMLInputElement;
  await world.user.click(linear);
  await world.user.keyboard("fri");
  await option(/Task 129/);

  await composingEnter(init);

  expect(chips()).toEqual([]);
  expect(callsOf("create_session")).toHaveLength(0);

  await world.user.clear(linear);
  await composingEnter(init);

  expect(callsOf("create_session")).toHaveLength(0);
  expect(picker()).not.toBeNull();
}

describe("picking, review round 1", () => {
  it("The identifier of the picked issue keeps the pick", async () => {
    const world = createWorld({ issues: ISSUES });
    await world.openPicker();
    await pickIssue(world.user, "fri-12", /Old task/);
    await settle();
    expect(chips()).toEqual(["FRI-12 Old task"]);
    const linear = (await issueSearch()) as HTMLInputElement;
    await world.user.click(linear);
    await world.user.keyboard("fri-12");
    await option(/Task 129/);

    await world.user.keyboard("{Enter}");
    await settle();

    expect(chips()).toEqual(["FRI-12 Old task"]);
    expect(linear.value).toBe("");
    expect(callsOf("create_session")).toHaveLength(0);
  });

  it("A composing Enter does not pick", async () => {
    await composingEnterDoesNotPick({ isComposing: true });
  });

  it("A composing Enter does not pick (keyCode 229)", async () => {
    await composingEnterDoesNotPick({ keyCode: 229 });
  });

  it("A search with text opens its list again on focus", async () => {
    const world = createWorld({ issues: ISSUES });
    await world.openPicker();
    const linear = await issueSearch();
    await world.user.click(linear);
    await world.user.keyboard("fri-12");
    await option(/Old task/);

    await world.user.click(await notesSearch());
    await settle(200);
    expect(options()).toEqual([]);
    await world.user.click(linear);
    await settle(200);

    expect(options()[0]?.textContent ?? "no option").toContain("Old task");
    await world.user.keyboard("{Enter}");
    await settle();
    expect(chips()).toEqual(["FRI-12 Old task"]);
    expect(callsOf("create_session")).toHaveLength(0);
  });
});

describe("keyboard order, review round 1", () => {
  it("The add-shell button keeps the keyboard", async () => {
    const world = createWorld();
    await world.openPicker();
    const notes = await notesSearch();
    await world.user.click(notes);
    await world.user.tab({ shift: true });
    await settle();
    expect(document.activeElement).toBe(
      screen.getByRole("button", { name: /Add environment shell/ }),
    );

    await world.user.keyboard("{Enter}");
    await settle();

    expect(callsOf("create_session")).toHaveLength(0);
    expect(envShellCommands()).toHaveLength(1);
    expect(document.activeElement).toBe(envShellCommands()[0]);
  });

  it("The add-shell button keeps the keyboard (click)", async () => {
    const world = createWorld();
    await world.openPicker();
    await world.user.click(await issueSearch());
    await settle();

    await world.user.click(screen.getByRole("button", { name: /Add environment shell/ }));
    await settle();

    expect(envShellCommands()).toHaveLength(1);
    expect(document.activeElement).toBe(envShellCommands()[0]);
    expect(callsOf("create_session")).toHaveLength(0);
  });
});
