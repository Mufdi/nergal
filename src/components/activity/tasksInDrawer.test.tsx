// @vitest-environment happy-dom
import { act, screen, within } from "@testing-library/react";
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
import { StatusBar } from "@/components/layout/StatusBar";
import type { ActivityEntry, Task } from "@/lib/types";
import { activityDrawerOpenAtom, activityMapAtom } from "@/stores/activity";
import { appStore } from "@/stores/jotaiStore";
import { focusZoneAtom } from "@/stores/shortcuts";
import { taskMapAtom } from "@/stores/tasks";
import { activeSessionIdAtom } from "@/stores/workspace";
import {
  backend,
  deferred,
  dialog,
  focusDialog,
  flush,
  key,
  mount,
  teardown,
  workspace,
  type Backend,
  type Handler,
} from "@/test/workspaceDeleteHarness";

let server: Backend;
let sid: string;

const task = (id: string, subject: string, status: Task["status"] = "pending") =>
  ({ id, subject, status }) as Task;

const event = (id: string, file?: string): ActivityEntry => ({
  id,
  type: file ? "tool_use" : "session",
  message: `event ${id}`,
  timestamp: 1_000,
  status: "done",
  files: file ? [file] : undefined,
});

interface World {
  tasks?: Task[];
  events?: ActivityEntry[];
  drawer?: boolean;
  get_tasks?: Handler;
}

async function open({ tasks = [], events = [], drawer = true, get_tasks }: World = {}) {
  const ws = workspace();
  sid = ws.sessions[0].id;
  server = backend([ws], {
    get_tasks: get_tasks ?? (() => tasks),
    get_git_info: () => null,
    refresh_git_info: () => null,
  });
  invokeMock.mockImplementation(server.invoke);
  appStore.set(activityMapAtom, { [sid]: events });
  appStore.set(activeSessionIdAtom, sid);
  appStore.set(activityDrawerOpenAtom, drawer);
  await mount(
    [ws],
    <>
      <StatusBar />
      <ActivityDrawer />
    </>,
  );
  await flush(100);
}

const region = () => screen.queryByRole("region", { name: "Tasks" });
const eventList = () => document.querySelector<HTMLElement>("[data-nav-list='events']");
const drawerRoot = () => document.querySelector<HTMLElement>("[data-focus-zone='activity']")!;
const activityButton = () => document.querySelector("footer")!;

beforeEach(() => {
  vi.useFakeTimers();
  invokeMock.mockReset();
});

afterEach(async () => {
  await teardown();
  appStore.set(activityDrawerOpenAtom, false);
  vi.restoreAllMocks();
  vi.useRealTimers();
});

describe("Task count in the status bar", () => {
  it("Tasks load with the drawer closed", async () => {
    await open({
      drawer: false,
      tasks: [task("1", "a"), task("2", "b"), task("3", "c", "completed")],
    });
    expect(within(activityButton()).getByText("2 tasks")).toBeTruthy();
  });

  it("One active task", async () => {
    await open({ drawer: false, tasks: [task("1", "a")] });
    expect(within(activityButton()).getByText("1 task")).toBeTruthy();
  });

  it("Only completed tasks", async () => {
    await open({
      drawer: false,
      tasks: [task("1", "a", "completed"), task("2", "b", "completed"), task("3", "c", "completed")],
    });
    expect(appStore.get(taskMapAtom)[sid]).toHaveLength(3);
    expect(within(activityButton()).queryByText(/\d+ tasks?$/)).toBeNull();
  });

  it("A load that answers after a live update does not overwrite it", async () => {
    const answer = deferred<Task[]>();
    await open({ drawer: false, get_tasks: () => answer.promise });
    await act(async () => appStore.set(taskMapAtom, (prev) => ({ ...prev, [sid]: [task("9", "live")] })));
    await act(async () => answer.resolve([task("1", "old"), task("2", "older")]));
    await flush();
    expect(appStore.get(taskMapAtom)[sid].map((t) => t.subject)).toEqual(["live"]);
    expect(server.count("get_tasks")).toBe(1);
  });
});

const two = () => [task("1", "Write spec", "in_progress"), task("2", "Run tests")];

describe("Tasks mini panel in the drawer", () => {
  it("Tasks sit at the left of the timeline", async () => {
    await open({ tasks: two(), events: [event("e1")] });
    const tasks = region()!;
    expect(within(tasks).getByText("Write spec")).toBeTruthy();
    expect(within(tasks).getByText("Run tests")).toBeTruthy();
    expect(tasks.compareDocumentPosition(eventList()!) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  });

  it("No tasks, no mini panel", async () => {
    await open({ events: [event("e1")] });
    expect(region()).toBeNull();
    expect(within(eventList()!).getByText("event e1")).toBeTruthy();
  });

  it("The sidebar has no tasks", async () => {
    await open({ drawer: false, tasks: [task("1", "Write spec")] });
    expect(screen.queryByText("Write spec")).toBeNull();
  });
});

const cursor = () => {
  const marked = document.querySelectorAll<HTMLElement>("[data-nav-selected='true']");
  const inDrawer = Array.from(marked).filter((el) => drawerRoot().contains(el));
  expect(inDrawer.length).toBeLessThanOrEqual(1);
  const row = inDrawer[0];
  if (!row) return null;
  if (row.dataset.taskId) return `task ${row.dataset.taskId}`;
  return row.dataset.groupKey ? `group ${row.dataset.groupKey}` : row.textContent?.match(/event [a-z]\d/)?.[0];
};
// The sidebar listener reads `key` and the drawer reads `code`, so a letter carries both.
const press = (code: string, init: KeyboardEventInit = {}) => key(code.replace(/^Key(.)$/, (_, l) => l.toLowerCase()), code, init);
const events = () => [event("e1"), event("e2"), event("e3")];

describe("Keyboard access to the tasks mini panel: moving", () => {
  it("Left goes to the tasks and right comes back", async () => {
    await open({ tasks: two(), events: events() });
    await press("ArrowDown");
    expect(cursor()).toBe("event e2");
    await press("ArrowLeft");
    expect(cursor()).toBe("task 1");
    await press("ArrowRight");
    expect(cursor()).toBe("event e3");
  });

  it("Left closes an open group first", async () => {
    await open({ tasks: two(), events: [event("g1", "/r/a.ts"), event("g2", "/r/a.ts")] });
    const group = () => document.querySelector<HTMLElement>("[data-group-key]")!;
    await press("Enter");
    expect(group().dataset.navExpanded).toBe("true");
    await press("ArrowLeft");
    expect(group().dataset.navExpanded).toBe("false");
    expect(cursor()).toMatch(/^group/);
    await press("ArrowLeft");
    expect(cursor()).toBe("task 1");
  });

  it("Arrows stay inside the tasks", async () => {
    await open({ tasks: two(), events: events() });
    await press("ArrowLeft");
    await press("ArrowDown");
    expect(cursor()).toBe("task 2");
    await press("ArrowDown");
    expect(cursor()).toBe("task 1");
    await press("ArrowUp");
    expect(cursor()).toBe("task 2");
    expect(document.activeElement).toBe(drawerRoot());
  });

  it("The filter row drops to the events, not to the tasks", async () => {
    await open({ tasks: two(), events: events() });
    await press("ArrowUp");
    expect((document.activeElement as HTMLElement).tagName).toBe("INPUT");
    await press("ArrowDown");
    expect(cursor()).toBe("event e3");
  });
});

const abc = () => [task("A", "A"), task("B", "B"), task("C", "C")];
const subjects = () => (appStore.get(taskMapAtom)[sid] ?? []).map((t) => t.id);
const eventCount = () => appStore.get(activityMapAtom)[sid].length;
const taskButton = (id: string, name: string) =>
  within(document.querySelector<HTMLElement>(`[data-task-id='${id}']`)!).getByRole("button", { name, hidden: true });

async function activate(element: HTMLElement) {
  await act(async () => {
    element.focus();
    element.click();
  });
  await flush(100);
}

describe("Keyboard access to the tasks mini panel: acting", () => {
  it("D deletes the selected task", async () => {
    await open({ tasks: abc(), events: events() });
    await press("ArrowLeft");
    await press("ArrowDown");
    await press("KeyD");
    expect(subjects()).toEqual(["A", "C"]);
    expect(server.argsOf("delete_task")).toEqual([{ sessionId: sid, taskId: "B" }]);
    expect(cursor()).toBe("task C");
  });

  it("D on the last row of the list moves the cursor up", async () => {
    await open({ tasks: abc(), events: events() });
    await press("ArrowLeft");
    await press("ArrowUp");
    await press("KeyD");
    expect(cursor()).toBe("task B");
  });

  it("The last task goes", async () => {
    await open({ tasks: [task("A", "A")], events: events() });
    await press("ArrowLeft");
    await press("KeyD");
    expect(region()).toBeNull();
    expect(cursor()).toBe("event e3");
    await press("ArrowDown");
    expect(cursor()).toBe("event e2");
  });

  it("C clears by list", async () => {
    await open({ tasks: [task("A", "A", "completed"), task("B", "B")], events: events() });
    await press("ArrowLeft");
    await press("KeyC");
    expect(subjects()).toEqual(["B"]);
    expect(eventCount()).toBe(3);
    expect(cursor()).toBe("task B");
    await press("ArrowRight");
    await press("KeyC");
    expect(eventCount()).toBe(0);
    expect(subjects()).toEqual(["B"]);
  });

  it("A held C that empties the tasks leaves the timeline alone", async () => {
    await open({ tasks: [task("A", "A", "completed")], events: events() });
    await press("ArrowLeft");
    await press("KeyC");
    await press("KeyC", { repeat: true });
    expect(subjects()).toEqual([]);
    expect(eventCount()).toBe(3);
  });

  it("Tasks without events", async () => {
    await open({ tasks: two() });
    expect(cursor()).toBe("task 1");
    await press("ArrowDown");
    expect(cursor()).toBe("task 2");
    await press("ArrowRight");
    expect(cursor()).toBe("task 2");
  });

  it("Letters are text in the search field and do nothing with a modifier or a held key", async () => {
    await open({ tasks: [task("A", "A", "completed"), task("B", "B")], events: events() });
    await press("ArrowLeft");
    for (const init of [{ ctrlKey: true }, { altKey: true }, { metaKey: true }, { shiftKey: true }]) {
      await press("KeyD", init);
      await press("KeyC", init);
    }
    await press("KeyD", { repeat: true });
    await act(async () => drawerRoot().querySelector("input")!.focus());
    await press("KeyD");
    await press("KeyC");
    expect(subjects()).toEqual(["A", "B"]);
    expect(eventCount()).toBe(3);
  });

  it("D on an event deletes no task", async () => {
    await open({ tasks: two(), events: events() });
    await press("KeyD");
    expect(subjects()).toEqual(["1", "2"]);
  });

  it("D in the drawer leaves the selected sidebar session alone", async () => {
    await open({ tasks: two(), events: events() });
    const row = document.querySelector("[data-focus-zone='sidebar'] [data-nav-item][data-session-id$='-a']")!;
    row.setAttribute("data-nav-selected", "true");
    const sessionDelete = vi.fn();
    row.querySelector("[aria-label='Delete']")!.addEventListener("click", sessionDelete);
    appStore.set(focusZoneAtom, "sidebar");
    await press("ArrowLeft");
    await press("KeyD");
    expect(sessionDelete).not.toHaveBeenCalled();
    expect(subjects()).toEqual(["2"]);
  });

  it("The letters the drawer takes do not reach the listeners of other panels", async () => {
    await open({ tasks: two(), events: events() });
    const seen: string[] = [];
    const listener = (e: KeyboardEvent) => seen.push(e.code);
    window.addEventListener("keydown", listener);
    await press("ArrowLeft");
    await press("KeyD");
    await press("KeyC");
    window.removeEventListener("keydown", listener);
    expect(seen).toEqual(["ArrowLeft"]);
  });

  it("A keyboard delete from a focused row button leaves the focus in the drawer", async () => {
    await open({ tasks: two(), events: events() });
    await press("ArrowLeft");
    await act(async () => taskButton("1", "Delete").focus());
    await press("KeyD");
    expect(subjects()).toEqual(["2"]);
    expect(document.activeElement).toBe(drawerRoot());
  });

  it("A button of a row deletes its task and keeps the focus and the cursor", async () => {
    await open({ tasks: two(), events: events() });
    await press("ArrowLeft");
    await activate(taskButton("1", "Delete"));
    expect(subjects()).toEqual(["2"]);
    expect(document.activeElement).toBe(drawerRoot());
    expect(cursor()).toBe("task 2");
  });

  it("Enter on a button of the mini panel stays with the button", async () => {
    await open({ tasks: two(), events: events() });
    const all = within(region()!).getByRole("button", { name: "Delete all tasks" });
    await act(async () => all.focus());
    const enter = await press("Enter");
    expect(enter.defaultPrevented).toBe(false);
  });

  it("Delete all keeps the focus in the drawer", async () => {
    await open({ tasks: two(), events: events() });
    await press("ArrowLeft");
    await activate(within(region()!).getByRole("button", { name: "Delete all tasks" }));
    await focusDialog();
    await act(async () =>
      within(dialog()!).getByRole("button", { name: /^Delete all/ }).click(),
    );
    await flush(500);
    expect(region()).toBeNull();
    expect(document.activeElement).toBe(drawerRoot());
    expect(cursor()).toBe("event e3");
  });

  it("A task the agent removes hands its cursor to the next one", async () => {
    await open({ tasks: abc(), events: events() });
    await press("ArrowLeft");
    await press("ArrowDown");
    await act(async () => appStore.set(taskMapAtom, (prev) => ({ ...prev, [sid]: [task("A", "A"), task("C", "C")] })));
    expect(cursor()).toBe("task C");
  });

  it("A cancelled Delete all gives the focus back to the drawer", async () => {
    await open({ tasks: two(), events: events() });
    await activate(within(region()!).getByRole("button", { name: "Delete all tasks" }));
    await focusDialog();
    await act(async () => within(dialog()!).getByRole("button", { name: /^Cancel/ }).click());
    await flush(500);
    expect(subjects()).toEqual(["1", "2"]);
    expect(document.activeElement).toBe(drawerRoot());
  });
});
