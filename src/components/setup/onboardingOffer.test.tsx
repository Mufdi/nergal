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
  backend,
  launch,
  resetWorld,
  sectionShown,
  settingsDialog,
  type World,
} from "@/test/onboardingHarness";

async function skipWizard(world: World) {
  await world.user.click(await screen.findByRole("button", { name: /^Skip/ }));
}

beforeEach(() => {
  resetWorld();
  backend.responses.setup_hooks_status = {
    registered: false,
    settings_path: "/h/.claude/settings.json",
    binary_on_path: true,
  };
  backend.responses.setup_codex_hooks_status = {
    registered: false,
    hooks_path: "/h/.codex/hooks.json",
    binary_on_path: true,
    codex_installed: false,
    error: null,
  };
});

describe("Getting started opens after the setup wizard and on request", () => {
  it("Offered after the setup wizard", async () => {
    const world = await launch({ wizard: true });

    await skipWizard(world);

    await waitFor(() => expect(world.appStore.get(world.config.settingsOpenAtom)).toBe(true));
    await sectionShown();
    expect(activeSection()).toBe("getting-started");
  });

  it("Offered only once", async () => {
    const first = await launch({ wizard: true });
    await skipWizard(first);
    await waitFor(() => expect(first.appStore.get(first.config.settingsOpenAtom)).toBe(true));
    cleanup();

    const second = await launch({ wizard: true });
    await skipWizard(second);
    await waitFor(() => expect(screen.queryByRole("button", { name: /^Skip/ })).toBeNull());
    await act(() => new Promise((resolve) => setTimeout(resolve, 50)));

    expect(second.appStore.get(second.config.settingsOpenAtom)).toBe(false);
    expect(settingsDialog()).toBeNull();
  });

  it("The palette opens it", async () => {
    const world = await launch({ palette: true });
    act(() => {
      world.appStore.set(world.shortcuts.paletteArmedAtom, true);
      world.appStore.set(world.shortcuts.commandPaletteOpenAtom, true);
    });

    const entry = screen.queryByRole("button", { name: /Open Getting Started/ });
    expect(entry, "the palette lists Open Getting Started").not.toBeNull();
    await world.user.click(entry!);

    await sectionShown();
    expect(activeSection()).toBe("getting-started");
  });
});
