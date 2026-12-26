// @vitest-environment happy-dom
import { act, cleanup, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@/lib/tauri", () => import("@/test/onboardingTauri"));
vi.mock("@tauri-apps/api/event", () => import("@/test/onboardingTauri"));
vi.mock("@tauri-apps/api/window", () => import("@/test/onboardingTauri"));
vi.mock("@tauri-apps/api/app", () => import("@/test/onboardingTauri"));
vi.mock("@/stores/toast", () => import("@/test/fakeToast"));
vi.mock("@/components/terminal/terminalService", () => import("@/test/onboardingTerminal"));
vi.mock("@/components/terminal/paneRoom", () => ({ measurePaneCapacity: () => 3 }));

import {
  activeSection,
  chips,
  doneBox,
  expectDone,
  launch,
  openGettingStarted,
  resetWorld,
  row,
  sectionShown,
  settingsDialog,
  type World,
} from "@/test/onboardingHarness";

const TITLES = [
  "Command palette",
  "Leader key",
  "Worktree sessions",
  "Split panes",
  "Quake terminal",
  "Scratchpad",
  "Plans",
  "Files",
  "Diff",
  "Spec",
  "Git",
  "Browser",
  "Artifacts",
  "Obsidian",
  "ClickUp",
  "Linear",
  "Cross-session",
  "Agent activity",
  "Ship",
  "Agent control",
  "Free mode",
];

function setConfig(world: World, patch: Record<string, unknown>) {
  act(() => world.appStore.set(world.config.configAtom, (prev) => ({ ...prev, ...patch })));
}

beforeEach(resetWorld);

describe("Getting started lists the features", () => {
  it("The section lists every feature with its shortcut", async () => {
    const world = await launch();
    await openGettingStarted(world);

    expectDone(0, []);
    expect(screen.getAllByRole("checkbox", { name: /^Done/ })).toHaveLength(21);
    for (const title of TITLES) row(title);
    expect(chips("Command palette")).toBe("Ctrl+K");
    expect(chips("Browser")).toBe("Ctrl+Space B");
  });

  it("A remap shows in the checklist", async () => {
    const world = await launch();
    setConfig(world, { keymap_overrides: { "open-git": "ctrl+alt+g", leader: "ctrl+shift+space" } });
    await openGettingStarted(world);

    expect(chips("Git")).toBe("Ctrl+Alt+G");
    expect(chips("Browser")).toBe("Ctrl+Shift+Space B");
  });

  it("Free mode states what runs without asking", async () => {
    const world = await launch();
    await openGettingStarted(world);

    const text =
      "Free mode lets agents run commands that normally ask you first. Examples: write files, delete branches, merge pull requests, approve plans and change settings. Turning on agent control or free mode itself still asks.";
    const found = [...row("Free mode").querySelectorAll("*")].filter((n) => n.textContent === text);
    expect(found.length).toBeGreaterThan(0);
  });
});

describe("Progress comes from real use or a manual mark", () => {
  it("A manual mark is kept after a restart", async () => {
    const first = await launch();
    await openGettingStarted(first);
    await first.user.click(doneBox("Worktree sessions"));
    cleanup();

    const second = await launch();
    await openGettingStarted(second);

    expectDone(1, ["Worktree sessions"]);
    await second.user.click(doneBox("Worktree sessions"));
    expectDone(0, []);
  });

  it("Damaged progress reads as empty", async () => {
    localStorage.setItem("nergal:onboarding", "{x");
    const world = await launch();
    await openGettingStarted(world);

    expectDone(0, []);
  });
});

describe("A switch that is on marks its item", () => {
  it("A switch that is on marks its item and locks the checkbox", async () => {
    const world = await launch();
    setConfig(world, { agent_control: { enabled: true, free_mode: false } });
    await openGettingStarted(world);

    await waitFor(() => expect(doneBox("Agent control").checked).toBe(true));
    expect(doneBox("Agent control").disabled).toBe(true);

    setConfig(world, { agent_control: { enabled: false, free_mode: false } });
    expect(doneBox("Agent control").checked).toBe(true);
    expect(doneBox("Agent control").disabled).toBe(false);
    expect(doneBox("Free mode").checked).toBe(false);

    await world.user.click(doneBox("Agent control"));
    expect(doneBox("Agent control").checked).toBe(false);
  });

  it("Free mode does not count while agent control is off", async () => {
    const world = await launch();
    setConfig(world, { agent_control: { enabled: false, free_mode: true } });
    await openGettingStarted(world);

    expectDone(0, []);
    expect(doneBox("Free mode").checked).toBe(false);
    expect(doneBox("Free mode").disabled).toBe(false);
  });
});

describe("agent-control: settings.open", () => {
  it("Settings opens on Getting started", async () => {
    const world = await launch();
    const { ctlHandlers } = await import("@/lib/ctl/handlers");

    await act(async () => {
      await ctlHandlers["settings.open"]({ section: "getting-started" });
    });
    await sectionShown();

    expect(activeSection()).toBe("getting-started");
    expect(world.appStore.get(world.config.settingsFocusOnOpenAtom)).toBe(false);
    expect(settingsDialog()?.contains(document.activeElement)).toBe(false);
  });
});
