// @vitest-environment happy-dom
import { act, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { Provider } from "jotai";
import { siClaude } from "simple-icons";
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@tauri-apps/api/core", async (importOriginal) =>
  (await import("@/test/artifactsBackend")).mockCore(await importOriginal<object>()),
);
vi.mock("@tauri-apps/api/event", async () => (await import("@/test/artifactsBackend")).mockEvent());
vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: () => ({
    isMaximized: async () => false,
    onResized: async () => () => {},
    setFullscreen: async () => {},
  }),
}));
vi.mock("@/components/terminal/terminalService", () => ({
  focusActive: vi.fn(),
  hasTerminal: vi.fn(() => true),
  fitActive: vi.fn(),
  sendSpecialKeyToActive: vi.fn(),
  destroy: vi.fn(),
}));

import { CommandPalette } from "@/components/command/CommandPalette";
import { RightPanel } from "@/components/layout/RightPanel";
import { TopBar } from "@/components/layout/TopBar";
import { linearSyncStatusAtom } from "@/stores/linear";
import { clickupSyncStatusAtom } from "@/stores/clickup";
import { configAtom } from "@/stores/config";
import { appStore } from "@/stores/jotaiStore";
import { obsidianConfigAtom, obsidianDefaultConfig } from "@/stores/obsidian";
import { planCapabilityMapAtom } from "@/stores/plan";
import { activePanelViewAtom, activeTabIdAtom, openTabAction } from "@/stores/rightPanel";
import { commandPaletteOpenAtom, focusZoneAtom, resolvedShortcutsAtom, runAgentInitiated } from "@/stores/shortcuts";
import { setArtifactsBackend } from "@/test/artifactsBackend";
import { seedSession } from "@/test/artifactsWorld";
import { settle } from "@/test/specTabsWorld";

const EMPTY = "No artifacts published in this conversation.";
const ACTION = "Open Artifacts Panel";

const panelZone = () => document.querySelector("[data-focus-zone='panel']");
const iconPath = (root: Element | null | undefined) => root?.querySelector("svg path")?.getAttribute("d");

function renderShell() {
  return render(
    <Provider store={appStore}>
      <TopBar onOpenSettings={() => {}} />
      <div data-focus-zone="terminal">
        <textarea aria-label="terminal input" />
      </div>
      <RightPanel collapsed={false} />
      <CommandPalette />
    </Provider>,
  );
}

beforeEach(() => {
  setArtifactsBackend({ list: () => ({ conversation: "c1", entries: [] }) });
  seedSession("s1");
  appStore.set(activePanelViewAtom, null);
  appStore.set(focusZoneAtom, "terminal");
});

describe("entry points", () => {
  it("Top bar and palette reach the panel", async () => {
    const user = userEvent.setup();
    // The panel only has a tab bar, and so a panel tab, while a document tab is open.
    appStore.set(openTabAction, { tab: { id: "file:a", type: "file", label: "a.ts" }, activate: false });
    appStore.set(activeTabIdAtom, null);
    renderShell();
    await settle();
    const button = screen.queryByRole("button", { name: "Claude Artifacts" });
    expect(button).not.toBeNull();

    act(() => appStore.set(commandPaletteOpenAtom, true));
    await settle();
    await user.click(screen.getByRole("button", { name: ACTION }));
    await settle();

    expect(screen.queryByText(EMPTY)).not.toBeNull();
    expect(panelZone()?.contains(document.activeElement)).toBe(true);

    act(() => {
      appStore.set(activePanelViewAtom, null);
      appStore.set(focusZoneAtom, "terminal");
    });
    await settle();
    expect(screen.queryByText(EMPTY)).toBeNull();
    await user.click(button!);
    await settle();
    const panel = within(panelZone() as HTMLElement);
    expect({
      button: iconPath(button),
      tab: iconPath(panel.getByText("Artifacts").closest("[data-tab-active]")),
      emptyState: iconPath(panel.getByText(EMPTY).parentElement),
    }).toEqual({ button: siClaude.path, tab: siClaude.path, emptyState: siClaude.path });
  });

  it("Each right panel has its own icon", async () => {
    appStore.set(planCapabilityMapAtom, { s1: { kind: "FileBased", dir: "/repo/.claude/plans", label: "Plans" } });
    appStore.set(obsidianConfigAtom, { ...obsidianDefaultConfig, vault_root: "/vault" });
    appStore.set(clickupSyncStatusAtom, { state: "ok" } as never);
    appStore.set(linearSyncStatusAtom, { state: "ok" } as never);
    const config = appStore.get(configAtom);
    appStore.set(configAtom, {
      ...config,
      cross_session: { ...config.cross_session, enabled: true },
      agent_control: { ...config.agent_control, enabled: true },
    } as typeof config);
    renderShell();
    await settle();

    const names = [
      "Plan",
      "Files",
      "Diff",
      "Spec",
      "Git",
      "Browser",
      "Claude Artifacts",
      "Obsidian",
      "ClickUp",
      "Linear",
      "Cross-session",
      "Agent activity",
    ];
    const buttons = names.map((name) => ({ name, button: screen.queryByRole("button", { name }) }));
    expect(buttons.filter((b) => !b.button).map((b) => b.name)).toEqual([]);
    expect(new Set(buttons.map((b) => b.button!.querySelector("svg")!.innerHTML)).size).toBe(12);
    expect(buttons.filter((b) => iconPath(b.button) === siClaude.path).map((b) => b.name)).toEqual([
      "Claude Artifacts",
    ]);
  });

  it("Holding the pointer shows one tooltip", async () => {
    appStore.set(openTabAction, { tab: { id: "file:a", type: "file", label: "a.ts" }, activate: false });
    appStore.set(activeTabIdAtom, null);
    renderShell();
    await settle();
    await userEvent.setup().click(screen.getByRole("button", { name: "Claude Artifacts" }));
    await settle();

    const marks = [...document.querySelectorAll("svg")].filter((svg) => iconPath(svg.parentElement) === siClaude.path);
    expect(marks.length).toBeGreaterThanOrEqual(3);
    // WebKitGTK draws an SVG title element as a native tooltip.
    expect(marks.filter((svg) => svg.querySelector("title"))).toEqual([]);
    expect(marks.map((svg) => svg.getAttribute("aria-label"))).toEqual(marks.map(() => "Claude"));
  });

  it("An agent opens the panel without taking focus", async () => {
    renderShell();
    await settle();
    const terminal = screen.getByLabelText("terminal input");
    act(() => terminal.focus());
    const action = appStore.get(resolvedShortcutsAtom).find((a) => a.label === ACTION);
    expect(action).toBeDefined();

    act(() => runAgentInitiated(() => action!.handler()));
    await settle();

    expect(screen.queryByText(EMPTY)).not.toBeNull();
    expect(document.activeElement).toBe(terminal);
  });
});
