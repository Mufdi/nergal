// @vitest-environment happy-dom
import { act, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@/lib/tauri", () => import("@/test/onboardingTauri"));
vi.mock("@tauri-apps/api/event", () => import("@/test/onboardingTauri"));
vi.mock("@tauri-apps/api/window", () => import("@/test/onboardingTauri"));
vi.mock("@tauri-apps/api/app", () => import("@/test/onboardingTauri"));
vi.mock("@/stores/toast", () => import("@/test/fakeToast"));
vi.mock("@/components/terminal/terminalService", () => import("@/test/onboardingTerminal"));
vi.mock("@/components/terminal/paneRoom", () => ({ measurePaneCapacity: () => 1 }));

import {
  expectDone,
  launch,
  openGettingStarted,
  press,
  resetWorld,
  settingsDialog,
  tryButton,
  type World,
} from "@/test/onboardingHarness";

async function runFromPalette(world: World, label: RegExp) {
  act(() => {
    world.appStore.set(world.shortcuts.paletteArmedAtom, true);
    world.appStore.set(world.shortcuts.commandPaletteOpenAtom, true);
  });
  await world.user.click(await screen.findByRole("button", { name: label }));
}

beforeEach(resetWorld);

describe("A gesture that only shows a notice marks nothing", () => {
  it("Obsidian, ClickUp and Cross-session without their configuration", async () => {
    const world = await launch({ palette: true });
    const { clickupSyncStatusAtom } = await import("@/stores/clickup");
    act(() => world.appStore.set(clickupSyncStatusAtom, { state: "no_token" } as never));

    for (const label of [/Open Obsidian Panel/, /Quick Capture/, /Search the Vault/, /Open ClickUp Panel/, /Open Cross-session/]) {
      await runFromPalette(world, label);
    }
    await openGettingStarted(world);

    expectDone(0, []);
  });

  it("Quake without a session", async () => {
    const world = await launch({ agentId: null, keyboard: true });

    act(() => press("BracketRight", { ctrlKey: true, shiftKey: true }));
    await openGettingStarted(world);

    expectDone(0, []);
  });

  it("A shell pane with no room for it", async () => {
    const world = await launch({ topBar: true, palette: true });

    await world.user.click(await screen.findByRole("button", { name: "Shell Pane" }));
    await runFromPalette(world, /Open Shell Pane/);
    await openGettingStarted(world);

    expectDone(0, []);
  });
});

describe("Gestures that reach a feature", () => {
  it("Ctrl+K and the quake button of the top bar", async () => {
    const world = await launch({ keyboard: true, topBar: true });

    await world.user.click(await screen.findByRole("button", { name: "Quake Terminal" }));
    act(() => press("KeyK", { ctrlKey: true }));
    await openGettingStarted(world);

    expectDone(2, ["Quake terminal", "Command palette"]);
  });
});

describe("Try it shows a feature that something covers", () => {
  it.each(["Git", "Quake terminal", "Split panes"])("%s leaves terminal fullscreen and Zen", async (title) => {
    const world = await launch();
    const { terminalFullscreenAtom } = await import("@/stores/layout");
    const { zenModeAtom } = await import("@/stores/zenMode");
    const { conflictsZenOpenAtom } = await import("@/stores/conflict");
    act(() => {
      world.appStore.set(terminalFullscreenAtom, true);
      world.appStore.set(zenModeAtom, (prev) => ({ ...prev, open: true, sessionId: "s1", filePath: "a.ts" }));
      world.appStore.set(conflictsZenOpenAtom, true);
    });
    await openGettingStarted(world);

    await world.user.click(tryButton(title));

    await waitFor(() => expect(settingsDialog()).toBeNull());
    await waitFor(() => expect(world.appStore.get(terminalFullscreenAtom)).toBe(false));
    expect(world.appStore.get(zenModeAtom).open).toBe(false);
    expect(world.appStore.get(conflictsZenOpenAtom)).toBe(false);
  });
});
