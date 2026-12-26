// @vitest-environment happy-dom
import { act, fireEvent, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@/lib/tauri", () => import("@/test/onboardingTauri"));
vi.mock("@tauri-apps/api/event", () => import("@/test/onboardingTauri"));
vi.mock("@tauri-apps/api/window", () => import("@/test/onboardingTauri"));
vi.mock("@tauri-apps/api/app", () => import("@/test/onboardingTauri"));
vi.mock("@/stores/toast", () => import("@/test/fakeToast"));
vi.mock("@/components/terminal/terminalService", () => import("@/test/onboardingTerminal"));
vi.mock("@/components/terminal/paneRoom", () => ({ measurePaneCapacity: () => 3 }));

import {
  backend,
  closeSettings,
  doneBox,
  expectDone,
  fakeToast,
  launch,
  openGettingStarted,
  press,
  resetWorld,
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

describe("Progress comes from real use or a manual mark", () => {
  it("A used shortcut marks the item", async () => {
    const world = await launch({ keyboard: true });

    act(() => press("KeyG", { ctrlKey: true, shiftKey: true }));
    act(() => press("Space", { ctrlKey: true }));
    act(() => press("KeyB"));
    await openGettingStarted(world);

    expectDone(3, ["Git", "Browser", "Leader key"]);
  });

  it("A top bar button marks the item", async () => {
    const world = await launch({ topBar: true });

    await world.user.click(await screen.findByRole("button", { name: "Files" }));
    await openGettingStarted(world);

    expectDone(1, ["Files"]);
  });

  it("An agent action marks nothing", async () => {
    backend.responses.get_pr_preview_data = { commits: [], staged_count: 1 };
    const world = await launch();
    const { runUiAction } = await import("@/lib/ctl/uiAction");
    const { triggerShipAtom } = await import("@/stores/ship");
    const before = world.appStore.get(triggerShipAtom);

    act(() => void runUiAction({ id: "open-git" }));
    act(() => void runUiAction({ id: "ship-session" }));
    await waitFor(() => expect(world.appStore.get(triggerShipAtom)).not.toBe(before));
    await openGettingStarted(world);

    expectDone(0, []);
  });

  it("A shortcut that cannot reach its feature marks nothing", async () => {
    const world = await launch({ palette: true });
    const { linearSyncStatusAtom } = await import("@/stores/linear");
    act(() => world.appStore.set(linearSyncStatusAtom, { state: "no_key" } as never));

    await runFromPalette(world, /Open Linear Panel/);
    expect(fakeToast.raised.map((t) => t.message)).toContain("Linear panel");
    await openGettingStarted(world);

    expectDone(0, []);
  });

  it("Only the leader press marks the leader key", async () => {
    const world = await launch({ keyboard: true, palette: true });
    const { cancelLeaderPending } = await import("@/stores/leader");

    await runFromPalette(world, /Leader key/);
    await openGettingStarted(world);
    expectDone(0, []);
    await closeSettings(world);

    act(() => press("Space", { ctrlKey: true }));
    act(() => cancelLeaderPending());
    await openGettingStarted(world);

    expectDone(1, ["Leader key"]);
  });

  it("Shipping from the Git panel marks Ship", async () => {
    backend.responses.get_git_status = { staged: [{ path: "a.ts", status: "Edit" }], unstaged: [], untracked: [] };
    const world = await launch({ keyboard: true, filesChip: true });
    await screen.findByText("Staged (1)");

    fireEvent.keyDown(screen.getByPlaceholderText("Commit message…"), {
      key: "Enter",
      code: "Enter",
      ctrlKey: true,
      shiftKey: true,
    });
    await openGettingStarted(world);
    expectDone(1, ["Ship"]);

    await world.user.click(doneBox("Ship"));
    expectDone(0, []);
    await closeSettings(world);
    await world.user.click(screen.getByRole("button", { name: /^Ship/ }));
    await openGettingStarted(world);

    expectDone(1, ["Ship"]);
  });
});
