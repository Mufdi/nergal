// @vitest-environment happy-dom
import { act, screen, waitFor } from "@testing-library/react";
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
  backend,
  doneBox,
  launch,
  openGettingStarted,
  press,
  resetWorld,
  row,
  settingsDialog,
  tryButton,
  type World,
} from "@/test/onboardingHarness";

async function settingsGone(world: World) {
  await waitFor(() => expect(world.appStore.get(world.config.settingsOpenAtom)).toBe(false));
  await waitFor(() => expect(settingsDialog()).toBeNull());
}

async function linearWithoutKey(world: World) {
  const { linearSyncStatusAtom } = await import("@/stores/linear");
  act(() => world.appStore.set(linearSyncStatusAtom, { state: "no_key" } as never));
}

function terminal(label: string) {
  return screen.getByRole("textbox", { name: label, hidden: true });
}

beforeEach(resetWorld);

describe("Try it takes the user to the feature without changing data", () => {
  it("Try opens the panel", async () => {
    const world = await launch();
    const { activePanelViewAtom, expandRightPanelAtom } = await import("@/stores/rightPanel");
    await openGettingStarted(world);
    const expanded = world.appStore.get(expandRightPanelAtom);

    await world.user.click(tryButton("Git"));

    await settingsGone(world);
    await waitFor(() => expect(world.appStore.get(activePanelViewAtom)).toBe("git"));
    expect(world.appStore.get(expandRightPanelAtom)).toBeGreaterThan(expanded);
    await openGettingStarted(world);
    expect(doneBox("Git").checked).toBe(false);
  });

  it("Try on agent control goes to the setting", async () => {
    const world = await launch();
    const before = { enabled: false, free_mode: false };
    act(() => world.appStore.set(world.config.configAtom, (prev) => ({ ...prev, agent_control: before })));
    await openGettingStarted(world);

    await world.user.click(tryButton("Free mode"));

    await waitFor(() => expect(activeSection()).toBe("agent-control"));
    expect(world.appStore.get(world.config.settingsOpenAtom)).toBe(true);
    expect(world.appStore.get(world.config.configAtom).agent_control).toEqual(before);
    expect(backend.calls.filter((c) => c.command === "agent_control_set")).toHaveLength(0);
  });

  it("Try on an unconfigured integration goes to its setting", async () => {
    const world = await launch();
    const { activePanelViewAtom } = await import("@/stores/rightPanel");
    await linearWithoutKey(world);
    await openGettingStarted(world);

    await world.user.click(tryButton("Linear"));

    await waitFor(() => expect(activeSection()).toBe("linear"));
    expect(world.appStore.get(world.config.settingsOpenAtom)).toBe(true);
    expect(world.appStore.get(activePanelViewAtom)).not.toBe("linear");
  });

  it("Try without a session is disabled", async () => {
    const world = await launch({ agentId: null });
    await linearWithoutKey(world);
    await openGettingStarted(world);

    expect(tryButton("Git").disabled).toBe(true);
    expect(row("Git").textContent).toContain("Open a session first");
    expect(tryButton("Command palette").disabled).toBe(false);
    expect(tryButton("Linear").disabled).toBe(false);
  });

  it("Try keeps an open Quake terminal open", async () => {
    const world = await launch();
    const { quakeOpenMapAtom, addAdHocShell } = await import("@/stores/quake");
    act(() => {
      addAdHocShell("s1");
      world.appStore.set(quakeOpenMapAtom, { s1: true });
      world.appStore.set(world.shortcuts.focusZoneAtom, "quake");
    });
    act(() => terminal("quake").focus());
    await openGettingStarted(world);
    await waitFor(() => expect(document.activeElement).not.toBe(terminal("quake")));

    await world.user.click(tryButton("Quake terminal"));

    await settingsGone(world);
    await waitFor(() => expect(document.activeElement).toBe(terminal("quake")));
    expect(world.appStore.get(quakeOpenMapAtom).s1).toBe(true);
  });

  it("Try focuses an open Scratchpad", async () => {
    const world = await launch({ scratchpad: true });
    const { scratchpadOpenAtom } = await import("@/stores/scratchpad");
    const editor = () => document.querySelector<HTMLElement>('[data-floating-panel-id="scratchpad"] .cm-content');
    act(() => world.appStore.set(scratchpadOpenAtom, true));
    await waitFor(() => expect(editor()).not.toBeNull());
    await openGettingStarted(world);
    await waitFor(() => expect(document.activeElement).not.toBe(editor()));

    await world.user.click(tryButton("Scratchpad"));

    await settingsGone(world);
    await waitFor(() => expect(document.activeElement).toBe(editor()));
    expect(world.appStore.get(scratchpadOpenAtom)).toBe(true);
  });

  it("A key pressed right after Try on the leader key is kept", async () => {
    const world = await launch({ keyboard: true });
    const { leaderPendingAtom } = await import("@/stores/leader");
    const { activePanelViewAtom } = await import("@/stores/rightPanel");
    await openGettingStarted(world);
    let dialogsWhenPending = -1;
    const unsubscribe = world.appStore.sub(leaderPendingAtom, () => {
      if (dialogsWhenPending >= 0 || world.appStore.get(leaderPendingAtom) === null) return;
      dialogsWhenPending = document.querySelectorAll('[data-slot="dialog-content"]').length;
      queueMicrotask(() => press("KeyB"));
    });

    await world.user.click(tryButton("Leader key"));

    await waitFor(() => expect(world.appStore.get(activePanelViewAtom)).toBe("browser"));
    expect(dialogsWhenPending).toBe(0);
    unsubscribe();
  });
});
