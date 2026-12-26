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
  doneBox,
  fakeToast,
  launch,
  openGettingStarted,
  press,
  resetWorld,
  row,
  settingsDialog,
  tryButton,
  writes,
} from "@/test/onboardingHarness";

const askButton = () => screen.getByRole("button", { name: "Ask my agent to teach me" });
const terminal = () => screen.getByRole("textbox", { name: "s1", hidden: true });

beforeEach(resetWorld);

describe("Getting started review round", () => {
  it("Escape after Try on the leader key leaves the keyboard in the terminal", async () => {
    const world = await launch({ keyboard: true });
    const { leaderPendingAtom } = await import("@/stores/leader");
    act(() => terminal().focus());
    await openGettingStarted(world);

    await world.user.click(tryButton("Leader key"));
    await waitFor(() => expect(world.appStore.get(leaderPendingAtom)).not.toBeNull());
    expect(settingsDialog()).toBeNull();
    act(() => press("Escape"));

    expect(world.appStore.get(leaderPendingAtom)).toBeNull();
    expect(document.activeElement).toBe(terminal());
  });

  it("A double click asks once", async () => {
    const world = await launch();
    await openGettingStarted(world);

    await world.user.dblClick(askButton());

    await waitFor(() => expect(settingsDialog()).toBeNull());
    expect(writes()).toHaveLength(1);
  });

  it("A failed paste says what is missing", async () => {
    backend.responses.terminal_paste = () => {
      throw "no PTY for session";
    };
    const world = await launch();
    await openGettingStarted(world);

    await world.user.click(askButton());

    await waitFor(() => expect(fakeToast.raised).toHaveLength(1));
    expect(String(fakeToast.raised[0].description)).toMatch(/skill is installed, but the request was not written/);
    expect(settingsDialog()).not.toBeNull();
    await world.user.click(askButton());
    await waitFor(() => expect(writes()).toHaveLength(2));
  });

  it("Items name every setting they need", async () => {
    const world = await launch();
    await openGettingStarted(world);

    expect(row("Worktree sessions").textContent).toMatch(/expose the session directory and turn on agent-spawned worktree sessions/);
    expect(row("Cross-session").textContent).toMatch(/expose the session directory and turn on cross-session messaging/);
  });

  it("Opening a tab beside the current one marks Split panes", async () => {
    const world = await launch({ topBar: true });
    act(() => {
      world.appStore.set(world.workspace.workspacesAtom, (all) =>
        all.map((w) => ({ ...w, sessions: [...w.sessions, { ...w.sessions[0], id: "s2", name: "two" }] })),
      );
      world.appStore.set(world.workspace.sessionTabIdsAtom, ["s1", "s2"]);
    });

    fireEvent.click(await screen.findByText("two"), { ctrlKey: true });
    await openGettingStarted(world);

    expect(doneBox("Split panes").checked).toBe(true);
  });
});
