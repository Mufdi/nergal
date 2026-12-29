// @vitest-environment happy-dom
import "@/test/markdownPreviewHarness";
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { Provider } from "jotai";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { ClickUpPanel } from "@/components/clickup/ClickUpPanel";
import {
  clickupAssignedToMeAtom,
  clickupDetailTaskIdAtom,
  clickupGroupByAtom,
  clickupShowClosedAtom,
  clickupSyncStatusAtom,
  clickupTasksAtom,
  type ClickUpTask,
} from "@/stores/clickup";
import { appStore } from "@/stores/jotaiStore";
import { focusZoneAtom } from "@/stores/shortcuts";
import { fake } from "@/test/fakeFileBackend";

function task(id: string, name: string, extra: Partial<ClickUpTask> = {}): ClickUpTask {
  return {
    id,
    custom_id: null,
    name,
    list_id: "list",
    list_name: "List",
    space_id: "space",
    parent_id: null,
    status_name: "Todo",
    status_color: null,
    status_type: "open",
    priority: null,
    assignees: [],
    tags: [],
    due_date: null,
    start_date: null,
    date_created: null,
    date_updated: null,
    url: null,
    archived: false,
    has_description: false,
    subtask_count: 0,
    checklist_count: 0,
    attachment_count: 0,
    stale: false,
    ...extra,
  };
}

const THREE = [task("CU-1", "Búsqueda en el panel"), task("CU-2", "Panel de tasks"), task("CU-3", "Freeze")];

const tick = async (ms = 100) => {
  await act(async () => {
    await vi.advanceTimersByTimeAsync(ms);
  });
};

async function open(tasks: ClickUpTask[] = THREE) {
  appStore.set(clickupTasksAtom, tasks);
  render(
    <Provider store={appStore}>
      <div data-focus-zone="terminal">
        <textarea aria-label="terminal input" />
      </div>
      <div data-focus-zone="panel" tabIndex={-1}>
        <ClickUpPanel />
      </div>
    </Provider>,
  );
  await tick();
}

const field = () => screen.getByRole<HTMLInputElement>("textbox", { name: "Search tasks" });
const root = () => document.querySelector<HTMLElement>("[data-focus-zone='clickup']")!;
const rows = () =>
  Array.from(document.querySelectorAll<HTMLElement>("[data-nav-item][data-task-id]")).map((el) => el.dataset.taskId);
const headers = () =>
  Array.from(document.querySelectorAll<HTMLElement>("[data-group-key]")).map(
    (el) => `${el.dataset.groupKey}:${el.dataset.navExpanded}`,
  );
const header = (key: string) => document.querySelector<HTMLElement>(`[data-group-key='${key}']`)!;
const cursor = () => document.querySelector<HTMLElement>("[data-nav-selected='true']");

async function type(value: string) {
  await act(async () => void fireEvent.change(field(), { target: { value } }));
  await tick();
}

async function press(code: string, init: KeyboardEventInit = {}) {
  await act(async () => void fireEvent.keyDown(document.activeElement!, { code, key: code, ...init }));
  await tick();
}

const ctrlF = () => press("KeyF", { key: "f", ctrlKey: true });

async function focus(el: HTMLElement) {
  await act(async () => el.focus());
}

beforeEach(() => {
  vi.useFakeTimers();
  fake.reset();
  fake.handlers.set("clickup_read_all_list_statuses", () => ({}));
  fake.handlers.set("clickup_read_list_statuses", () => []);
  appStore.set(focusZoneAtom, "panel");
  appStore.set(clickupSyncStatusAtom, {
    state: "ok",
    teams: [],
    team_id: "team",
    user_id: 1,
    last_sync: 1,
    baseline_done: true,
    error: null,
  });
  appStore.set(clickupAssignedToMeAtom, false);
  appStore.set(clickupShowClosedAtom, false);
  appStore.set(clickupGroupByAtom, "status");
  appStore.set(clickupDetailTaskIdAtom, null);
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

describe("Text search in the ClickUp panel", () => {
  it("Words match in any order without accents", async () => {
    await open();

    await type("panel busqueda");
    expect(rows()).toEqual(["CU-1"]);

    await type("cu-3");
    expect(rows()).toEqual(["CU-3"]);
  });

  it("A match in a folded group shows", async () => {
    await open([task("CU-1", "One"), task("CU-2", "Two", { status_name: "Doing" })]);
    await act(async () => void fireEvent.click(header("status:Todo")));
    expect(rows()).toEqual(["CU-2"]);

    await type("CU-1");
    expect(headers()).toEqual(["status:Todo:true"]);
    expect(rows()).toEqual(["CU-1"]);

    await type("");
    expect(headers()).toContain("status:Todo:false");
    expect(rows()).toEqual(["CU-2"]);
  });

  it("A matching sub-task shows on its own", async () => {
    await open([task("CU-2", "Panel de tasks"), task("CU-3", "Freeze", { parent_id: "CU-2" })]);
    expect(rows()).toEqual(["CU-2"]);

    await type("freeze");
    expect(rows()).toEqual(["CU-3"]);
  });

  it("No match", async () => {
    await open();

    await type("zzz");
    expect(rows()).toEqual([]);
    expect(screen.queryByText('No tasks match "zzz"')).not.toBeNull();
  });
});

describe("Keyboard access to the ClickUp search", () => {
  it("Ctrl+F only answers in the panel", async () => {
    await open();
    await type("abc");
    await focus(root());

    await ctrlF();
    expect(document.activeElement).toBe(field());
    expect([field().selectionStart, field().selectionEnd]).toEqual([0, 3]);

    const terminal = screen.getByRole("textbox", { name: "terminal input" });
    await focus(terminal);
    await ctrlF();
    expect(document.activeElement).toBe(terminal);
  });

  it("The arrows pass through the search", async () => {
    await open();
    await focus(root());
    const first = header("status:Todo");
    expect(cursor()).toBe(first);

    await press("ArrowUp");
    expect(document.activeElement).toBe(field());
    expect(cursor()).toBeNull();
    await press("ArrowUp");
    expect(document.activeElement).toBe(root().querySelector("[role='combobox']"));
    await press("ArrowDown");
    expect(document.activeElement).toBe(field());
    await press("ArrowDown");
    expect(cursor()).toBe(first);
    expect(document.activeElement).not.toBe(field());
  });

  it("Enter opens the first match", async () => {
    await open();
    await focus(field());
    await type("cu-2");

    await press("Enter");
    expect(appStore.get(clickupDetailTaskIdAtom)).toBe("CU-2");
  });

  it("Escape clears and then leaves", async () => {
    await open();
    await focus(field());
    await type("abc");

    await press("Escape");
    expect(field().value).toBe("");
    expect(document.activeElement).toBe(field());

    await press("Escape");
    expect(document.activeElement).toBe(root());
  });
});
