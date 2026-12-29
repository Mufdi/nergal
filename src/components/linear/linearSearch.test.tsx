// @vitest-environment happy-dom
import "@/test/markdownPreviewHarness";
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { Provider } from "jotai";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { LinearPanel } from "@/components/linear/LinearPanel";
import { configAtom } from "@/stores/config";
import { appStore } from "@/stores/jotaiStore";
import {
  linearAssignedToMeAtom,
  linearDetailIssueIdAtom,
  linearGroupByAtom,
  linearIssuesAtom,
  linearSyncStatusAtom,
  linearVaultIssuesAtom,
  type IssueView,
} from "@/stores/linear";
import { focusZoneAtom } from "@/stores/shortcuts";
import { fake } from "@/test/fakeFileBackend";

function issue(identifier: string, title: string, extra: Partial<IssueView> = {}): IssueView {
  return {
    id: `id-${identifier}`,
    identifier,
    teamId: "team",
    title,
    priority: 0,
    stateId: "todo",
    stateName: "Todo",
    stateType: "unstarted",
    url: `https://linear.example/${identifier}`,
    stale: false,
    labels: [],
    ...extra,
  };
}

const THREE = [
  issue("FRI-1", "Búsqueda en el panel"),
  issue("FRI-2", "Panel de tasks"),
  issue("FRI-3", "Freeze"),
];

const tick = async (ms = 100) => {
  await act(async () => {
    await vi.advanceTimersByTimeAsync(ms);
  });
};

async function open(issues: IssueView[] = THREE) {
  appStore.set(linearIssuesAtom, issues);
  render(
    <Provider store={appStore}>
      <div data-focus-zone="terminal">
        <textarea aria-label="terminal input" />
      </div>
      <div data-focus-zone="panel" tabIndex={-1}>
        <LinearPanel />
      </div>
    </Provider>,
  );
  await tick();
}

const field = () => screen.getByRole<HTMLInputElement>("textbox", { name: "Search issues" });
const root = () => document.querySelector<HTMLElement>("[data-focus-zone='linear']")!;
const rows = () =>
  Array.from(document.querySelectorAll<HTMLElement>("[data-nav-item]:not([data-group-key])")).map(
    (el) => el.dataset.issueCopyId ?? el.dataset.vaultIssueId,
  );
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
  fake.handlers.set("linear_read_team_states", () => []);
  appStore.set(focusZoneAtom, "panel");
  appStore.set(linearSyncStatusAtom, {
    state: "ok",
    selectedTeamIds: ["team"],
    lastSync: 1,
    baselineDone: true,
    keyOnDisk: true,
  });
  appStore.set(configAtom, (cfg) => ({ ...cfg, linear_collapsed_groups: [], linear_show_vault: false }));
  appStore.set(linearAssignedToMeAtom, false);
  appStore.set(linearGroupByAtom, "state");
  appStore.set(linearDetailIssueIdAtom, null);
  appStore.set(linearVaultIssuesAtom, []);
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

describe("Text search in the Linear panel", () => {
  it("Words match in any order without accents", async () => {
    await open();

    await type("panel busqueda");
    expect(rows()).toEqual(["FRI-1"]);

    await type("fri-3");
    expect(rows()).toEqual(["FRI-3"]);
  });

  it("A match in a folded group shows", async () => {
    await open([
      issue("FRI-1", "One"),
      issue("FRI-2", "Two", { stateId: "doing", stateName: "Doing", stateType: "started" }),
    ]);
    await act(async () => void fireEvent.click(header("state:todo")));
    expect(rows()).toEqual(["FRI-2"]);

    await type("FRI-1");
    expect(headers()).toEqual(["state:todo:true"]);
    expect(rows()).toEqual(["FRI-1"]);

    await type("");
    expect(headers()).toContain("state:todo:false");
    expect(rows()).toEqual(["FRI-2"]);
  });

  it("A matching sub-issue shows on its own", async () => {
    await open([issue("FRI-2", "Panel de tasks"), issue("FRI-3", "Freeze", { parentId: "id-FRI-2" })]);
    expect(rows()).toEqual(["FRI-2"]);

    await type("freeze");
    expect(rows()).toEqual(["FRI-3"]);
  });

  it("No match", async () => {
    await open();

    await type("zzz");
    expect(rows()).toEqual([]);
    expect(screen.queryByText('No issues match "zzz"')).not.toBeNull();
  });

  it("Vault issues are searched while they show", async () => {
    appStore.set(configAtom, (cfg) => ({ ...cfg, linear_show_vault: true }));
    appStore.set(linearVaultIssuesAtom, [
      { id: "FRI-90", title: "Archivo viejo", projectDir: "proj", labels: [], hash: "h" },
    ]);
    await open();

    await type("archivo");
    expect(rows()).toEqual(["FRI-90"]);

    await act(async () => void fireEvent.click(screen.getByRole("button", { name: "Show vault issues" })));
    await tick();
    expect(rows()).toEqual([]);
    expect(screen.queryByText('No issues match "archivo"')).not.toBeNull();
  });
});

describe("Keyboard access to the Linear search", () => {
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
    const first = header("state:todo");
    expect(cursor()).toBe(first);

    await press("ArrowUp");
    expect(document.activeElement).toBe(field());
    expect(cursor()).toBeNull();
    await press("ArrowUp");
    expect(document.activeElement).toBe(document.querySelector("#linear-team-filter"));
    await press("ArrowDown");
    expect(document.activeElement).toBe(field());
    await press("ArrowDown");
    expect(cursor()).toBe(first);
    expect(document.activeElement).not.toBe(field());
  });

  it("Enter opens the first match", async () => {
    await open();
    await focus(field());
    await type("fri-2");

    await press("Enter");
    expect(appStore.get(linearDetailIssueIdAtom)).toBe("id-FRI-2");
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

  it("keeps the focus on the team select when Up has no step above", async () => {
    render(<button type="button">outside the panel</button>);
    await open();
    const team = document.querySelector<HTMLElement>("#linear-team-filter")!;
    await focus(team);
    await press("ArrowUp");
    expect(document.activeElement).toBe(team);
  });
});
