// @vitest-environment happy-dom
import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import type { ReactNode } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const invokeMock = vi.hoisted(() => vi.fn());
const destroyMock = vi.hoisted(() => vi.fn());
vi.mock("@/lib/tauri", () => ({ invoke: invokeMock }));
vi.mock("@/components/terminal/terminalService", () => ({ destroy: destroyMock }));
vi.mock("@/stores/toast", () => import("@/test/fakeToast"));

import { closeToast, fakeToast, resetFakeToast, type RaisedToast } from "@/test/fakeToast";
import { appStore } from "./jotaiStore";
import { clearNotificationsAtom, notificationHistoryAtom } from "./notifications";
import { deleteSessionWithGraceAction, deleteWorkspaceWithGraceAction } from "./pendingDeletes";
import { softCloseSessionAction, undoSessionCloseAction } from "./sessionTabs";
import { toastsAtom } from "./toast";
import { activeSessionIdAtom, sessionTabIdsAtom, workspacesAtom, type Session, type Workspace } from "./workspace";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let seq = 0;
let session: Session;
let workspace: Workspace;

const destructions = {
  "Session closed": () => destroyMock.mock.calls.length,
  "Session deleted": () => invokeMock.mock.calls.filter(([cmd]) => cmd === "delete_session").length,
  "Workspace removed": () => invokeMock.mock.calls.filter(([cmd]) => cmd === "delete_workspace").length,
};

const starts = {
  "Session closed": () => appStore.set(softCloseSessionAction, session.id),
  "Session deleted": () => appStore.set(deleteSessionWithGraceAction, session),
  "Workspace removed": () => appStore.set(deleteWorkspaceWithGraceAction, workspace),
};

type Kind = keyof typeof starts;

const undoToasts = (): RaisedToast[] => fakeToast.live.filter((t) => t.action?.label.startsWith("Undo"));

function onlyUndoToast(): RaisedToast {
  expect(undoToasts()).toHaveLength(1);
  return undoToasts()[0];
}

const tick = (ms: number) => vi.advanceTimersByTimeAsync(ms);

beforeEach(() => {
  vi.useFakeTimers();
  invokeMock.mockReset();
  invokeMock.mockResolvedValue([]);
  destroyMock.mockClear();
  resetFakeToast();
  appStore.set(clearNotificationsAtom);
  seq += 1;
  session = {
    id: `undo-s${seq}`,
    name: "alpha",
    workspace_id: `undo-w${seq}`,
    worktree_path: null,
    worktree_branch: null,
    merge_target: null,
    status: "idle",
    created_at: 1,
    updated_at: 1,
  };
  workspace = { id: `undo-w${seq}`, name: "alpha", repo_path: "/repo", sessions: [session], created_at: 1, is_git: true };
  appStore.set(workspacesAtom, [workspace]);
  appStore.set(sessionTabIdsAtom, [session.id]);
  appStore.set(activeSessionIdAtom, session.id);
});

afterEach(async () => {
  await tick(10_000);
  vi.useRealTimers();
});

describe("An Undo toast lasts exactly as long as its action", () => {
  it.each<{ title: Kind }>([{ title: "Session deleted" }, { title: "Workspace removed" }])(
    "The Undo toast lives as long as the delete: $title",
    async ({ title }) => {
      starts[title]();
      await tick(6999);

      const toast = onlyUndoToast();
      expect(toast.message).toBe(title);
      expect(toast.action?.label).toBe("Undo");
      expect(toast.duration).toBeNull();
      expect(destructions[title]()).toBe(0);

      await tick(1);

      expect(undoToasts()).toEqual([]);
      expect(destructions[title]()).toBe(1);
    },
  );

  it("Hover does not keep an Undo alive", async () => {
    starts["Session closed"]();
    await tick(4999);
    expect(onlyUndoToast().message).toBe("Session closed");
    expect(onlyUndoToast().duration).toBeNull();

    await tick(1);

    expect(destructions["Session closed"]()).toBe(1);
    expect(undoToasts()).toEqual([]);
  });

  it("an Undo from the keyboard closes the close toast", () => {
    starts["Session closed"]();
    const { id } = onlyUndoToast();

    appStore.set(undoSessionCloseAction);

    expect(fakeToast.dismissed).toContain(id);
    expect(undoToasts()).toEqual([]);
  });

  it.each<{ title: Kind; grace: number }>([
    { title: "Session deleted", grace: 7000 },
    { title: "Workspace removed", grace: 7000 },
    { title: "Session closed", grace: 5000 },
  ])("Closing an Undo toast keeps the pending action: $title", async ({ title, grace }) => {
    starts[title]();
    await tick(1000);

    closeToast(onlyUndoToast().id);
    await tick(grace - 1001);
    expect(destructions[title]()).toBe(0);
    await tick(1);

    expect(destructions[title]()).toBe(1);
  });
});

describe("Toasts reach the notification history", () => {
  it.each<{ title: Kind }>([
    { title: "Session deleted" },
    { title: "Session closed" },
    { title: "Workspace removed" },
  ])("Delete toasts are recorded and Copied is not: $title", ({ title }) => {
    starts[title]();
    appStore.set(toastsAtom, { message: "Copied", type: "success", skipHistory: true });

    expect(appStore.get(notificationHistoryAtom).map((n) => [n.message, n.description])).toEqual([[title, "alpha"]]);
  });
});

describe("The countdown is not announced each second", () => {
  let root: Root | null = null;

  afterEach(async () => {
    await act(async () => root?.unmount());
    root = null;
  });

  it("The countdown is hidden from assistive technology", async () => {
    starts["Session closed"]();
    const host = document.createElement("div");
    root = createRoot(host);
    const description = onlyUndoToast().description as ReactNode;
    await act(async () => root?.render(description));

    const hidden = () => [...host.querySelectorAll('[aria-hidden="true"]')].map((el) => el.textContent).join("");
    const announced = () => {
      const copy = host.cloneNode(true) as HTMLElement;
      for (const el of copy.querySelectorAll('[aria-hidden="true"]')) el.remove();
      return copy.textContent;
    };
    const wait = (ms: number) => act(async () => void (await tick(ms)));

    await wait(2000);
    expect(hidden()).toBe('"alpha" — undo within 3s');
    expect(announced()).toBe('"alpha" — undo within 5 seconds');

    await wait(2000);
    expect(hidden()).toBe('"alpha" — undo within 1s');
    expect(announced()).toBe('"alpha" — undo within 5 seconds');
  });
});
