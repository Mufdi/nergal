// @vitest-environment happy-dom
import { act, fireEvent, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const invokeMock = vi.hoisted(() => vi.fn());
vi.mock("@/lib/tauri", () => ({
  invoke: invokeMock,
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));
vi.mock("@/stores/toast", () => import("@/test/fakeToast"));
vi.mock("@/components/terminal/terminalService", () => ({
  hasTerminal: () => false,
  destroy: vi.fn(),
  focusActive: vi.fn(),
  fitActive: vi.fn(),
  writeToSession: vi.fn(),
  sendSpecialKeyToActive: vi.fn(),
}));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn() }));
vi.mock("@tauri-apps/plugin-shell", () => ({ open: vi.fn() }));

import { ActivityDrawer } from "@/components/activity/ActivityDrawer";
import type { ActivityEntry, Task } from "@/lib/types";
import { activityDrawerOpenAtom, activityMapAtom } from "@/stores/activity";
import { configAtom } from "@/stores/config";
import { appStore } from "@/stores/jotaiStore";
import { focusZoneAtom, shortcutRegistryAtom } from "@/stores/shortcuts";
import { taskMapAtom } from "@/stores/tasks";
import { activeSessionIdAtom } from "@/stores/workspace";
import { backend, flush, key, mount, teardown, workspace } from "@/test/workspaceDeleteHarness";

let sid: string;
const events: ActivityEntry[] = ["e1", "e2"].map((id) => ({
  id,
  type: "session",
  message: `event ${id}`,
  timestamp: 1_000,
  status: "done",
}));
const tasks = [
  { id: "A", subject: "Old work", status: "completed" },
  { id: "B", subject: "New work", status: "pending" },
] as Task[];

const drawer = () => document.querySelector<HTMLElement>("[data-focus-zone='activity']")!;
const row = (text: string) => screen.getByText(text).closest<HTMLElement>("[data-nav-item]")!;
const toggle = () =>
  act(async () => {
    appStore.get(shortcutRegistryAtom).find((a) => a.id === "toggle-activity")!.handler();
  });
const press = (code: string) => key(code.replace(/^Key(.)$/, (_, l) => l.toLowerCase()), code);
const taskIds = () => appStore.get(taskMapAtom)[sid].map((t) => t.id);

async function open() {
  const ws = workspace();
  sid = ws.sessions[0].id;
  invokeMock.mockImplementation(backend([ws], { get_tasks: () => tasks }).invoke);
  appStore.set(configAtom, { ...appStore.get(configAtom), panel_focus_pulse: false });
  appStore.set(activityMapAtom, { [sid]: events });
  appStore.set(taskMapAtom, { [sid]: tasks });
  appStore.set(activeSessionIdAtom, sid);
  appStore.set(focusZoneAtom, "terminal");
  await mount([ws], <ActivityDrawer />);
  await toggle();
  await flush(100);
}

beforeEach(() => {
  vi.useFakeTimers();
  invokeMock.mockReset();
});

afterEach(async () => {
  await teardown();
  appStore.set(activityDrawerOpenAtom, false);
  appStore.set(focusZoneAtom, "terminal");
  vi.useRealTimers();
});

describe("The drawer is a focus zone", () => {
  it("takes the zone and the border when it opens, and gives the zone back when it closes", async () => {
    await open();
    expect(appStore.get(focusZoneAtom)).toBe("activity");
    expect(drawer().className).toContain("border-primary");
    await toggle();
    await flush(100);
    expect(appStore.get(activityDrawerOpenAtom)).toBe(false);
    expect(appStore.get(focusZoneAtom)).toBe("terminal");
  });

  it("Ctrl+W closes the drawer and not the session", async () => {
    await open();
    await act(async () => {
      appStore.get(shortcutRegistryAtom).find((a) => a.id === "close-tab")!.handler();
    });
    await flush(100);
    expect(appStore.get(activityDrawerOpenAtom)).toBe(false);
    expect(appStore.get(activeSessionIdAtom)).toBe(sid);
  });

  it("the shortcut brings the keys back to an open drawer before it closes it", async () => {
    await open();
    await act(async () => {
      (document.activeElement as HTMLElement).blur();
      appStore.set(focusZoneAtom, "panel");
    });
    expect(drawer().className).not.toContain("border-primary");
    await toggle();
    expect(appStore.get(activityDrawerOpenAtom)).toBe(true);
    expect(document.activeElement).toBe(drawer());
    expect(appStore.get(focusZoneAtom)).toBe("activity");
    expect(drawer().querySelectorAll("[data-nav-selected]")).toHaveLength(1);
    expect(row("event e2").dataset.navSelected).toBe("true");
    expect(drawer().textContent).toContain("clear timeline");
  });
});

describe("The list that holds the cursor is clear", () => {
  it("The hints follow the cursor", async () => {
    await open();
    expect(drawer().textContent).toContain("clear timeline");
    await press("ArrowLeft");
    expect(drawer().textContent).toContain("clear completed");
    expect(drawer().textContent).not.toContain("clear timeline");
    await press("ArrowRight");
    expect(drawer().textContent).toContain("clear timeline");
  });

  it("A click on a task moves the cursor there, so C clears tasks and not events", async () => {
    await open();
    await act(async () => void fireEvent.mouseDown(row("New work")));
    expect(row("New work").dataset.navSelected).toBe("true");
    await press("KeyC");
    expect(taskIds()).toEqual(["B"]);
    expect(appStore.get(activityMapAtom)[sid]).toHaveLength(2);
  });

  it("The left arrow still reaches the tasks after the timeline was cleared", async () => {
    await open();
    await press("KeyC");
    expect(appStore.get(activityMapAtom)[sid] ?? []).toHaveLength(0);
    await press("ArrowLeft");
    expect(row("Old work").dataset.navSelected).toBe("true");
  });

  it("A click on the head of the tasks panel goes to its first task", async () => {
    await open();
    await act(async () => void fireEvent.mouseDown(screen.getByText("Tasks")));
    expect(row("Old work").dataset.navSelected).toBe("true");
    await act(async () => void fireEvent.mouseDown(row("event e1")));
    expect(row("event e1").dataset.navSelected).toBe("true");
  });
});
