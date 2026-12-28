// @vitest-environment happy-dom
import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { Provider, useAtomValue } from "jotai";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { PrsChip } from "@/components/git/chips/PrsChip";
import { getActiveConfirm, resolveConfirm } from "@/lib/confirm";
import {
  activePrInChipMapAtom,
  gitChipModeAtom,
  gitInfoMapAtom,
  prsCacheMapAtom,
} from "@/stores/git";
import { appStore } from "@/stores/jotaiStore";
import { rightPanelCollapsedMapAtom } from "@/stores/panelCollapse";
import { focusZoneAtom } from "@/stores/shortcuts";
import { activeSessionIdAtom, workspacesAtom, type Session } from "@/stores/workspace";
import { closeZenModeAtom } from "@/stores/zenMode";
import { fakeToast } from "@/test/fakeToast";

const HANG = "!hang";
const FAIL = "!fail";

const backend = vi.hoisted(() => ({
  calls: [] as { cmd: string; args: Record<string, unknown> }[],
  branches: {} as Record<string, string>,
  hanging: {} as Record<string, (branch: string) => void>,
  open: null as null | (() => Promise<unknown>),
}));

vi.mock("@/lib/tauri", () => ({
  invoke: async (cmd: string, args: Record<string, unknown> = {}) => {
    backend.calls.push({ cmd, args });
    if (cmd === "get_pr_diff") return "";
    if (cmd === "get_pr_checks") return null;
    if (cmd === "get_session_git_info") {
      const id = args.sessionId as string;
      const info = (branch: string) => ({ branch, dirty: false, ahead: 0, lines_added: 0, lines_removed: 0 });
      const branch = backend.branches[id] ?? "main";
      if (branch === "!fail") throw new Error("not a repository");
      if (branch === "!hang") {
        return new Promise((ok) => {
          backend.hanging[id] = (late) => ok(info(late));
        });
      }
      return info(branch);
    }
    if (cmd === "open_pr_branch_session") return backend.open?.();
    return undefined;
  },
  listen: async () => () => {},
  subscribe: () => () => {},
  generateId: (prefix = "id") => `${prefix}-test`,
}));
vi.mock("@tauri-apps/plugin-shell", () => ({ open: async () => {} }));
vi.mock("@/stores/toast", () => import("@/test/fakeToast"));
vi.mock("@/components/terminal/terminalService", () => ({
  hasTerminal: () => false,
  focusActive: () => {},
  destroy: () => {},
}));

const BRANCHES: Record<number, string> = { 12: "nergal/toast", 13: "nergal/search" };

let run = 0;
let ws = "";
let wsB = "";

const sid = (name: string) => `${name}-${run}`;

function session(name: string, workspaceId = ws): Session {
  return {
    id: sid(name),
    name,
    workspace_id: workspaceId,
    worktree_path: `/work/${name}`,
    worktree_branch: null,
    merge_target: null,
    status: "idle",
    created_at: 0,
    updated_at: 0,
  };
}

interface Spec {
  name: string;
  /// Branch the app last read; omitted for a session not read since the app started.
  cached?: string;
  /// What a read answers now; defaults to the cached branch.
  now?: string;
}

function seed(specs: Spec[]) {
  for (const { name, cached, now } of specs) {
    backend.branches[sid(name)] = now ?? cached ?? "main";
    if (cached === undefined) continue;
    appStore.set(gitInfoMapAtom, (prev) => ({
      ...prev,
      [sid(name)]: { branch: cached, dirty: false, ahead: 0, lines_added: 0, lines_removed: 0 },
    }));
  }
}

function prCache(numbers: number[]) {
  return {
    fetchedAt: Date.now(),
    data: numbers.map((number) => ({
      number,
      title: `PR ${number}`,
      state: "OPEN",
      url: `https://example.invalid/pr/${number}`,
      base_ref_name: "main",
      head_ref_name: BRANCHES[number],
      updated_at: "2026-12-26T00:00:00Z",
    })),
  };
}

function world({
  prs = [12],
  sessions = [{ name: "S0", cached: "main" }],
  others,
}: { prs?: number[]; sessions?: Spec[]; others?: Spec[] } = {}) {
  seed(sessions);
  seed(others ?? []);
  const workspace = (id: string, specs: Spec[]) => ({
    id,
    name: id,
    repo_path: `/work/${id}`,
    sessions: specs.map((s) => session(s.name, id)),
    created_at: 0,
    is_git: true,
  });
  appStore.set(workspacesAtom, [workspace(ws, sessions), ...(others ? [workspace(wsB, others)] : [])]);
  appStore.set(activeSessionIdAtom, sid(sessions[0].name));
  appStore.set(gitChipModeAtom, (prev) => ({ ...prev, [sid(sessions[0].name)]: "prs" }));
  appStore.set(prsCacheMapAtom, { [ws]: prCache(prs), ...(others ? { [wsB]: prCache(prs) } : {}) });
}

function RightSide({ workspaceId }: { workspaceId: string }) {
  const sessionId = useAtomValue(activeSessionIdAtom);
  const chips = useAtomValue(gitChipModeAtom);
  if (!sessionId || chips[sessionId] !== "prs") return null;
  return <PrsChip sessionId={sessionId} workspaceId={workspaceId} />;
}

/// No key on the chip: `GitPanel` does not remount it on a workspace switch.
const panel = (workspaceId: string) => (
  <Provider store={appStore}>
    <RightSide workspaceId={workspaceId} />
  </Provider>
);

async function mountList() {
  const view = render(panel(ws));
  await act(async () => {});
  return {
    switchTo: async (workspaceId: string) => {
      view.rerender(panel(workspaceId));
      await act(async () => {});
    },
  };
}

async function join(name: string, branch: string) {
  backend.branches[sid(name)] = branch;
  await act(async () => {
    appStore.set(workspacesAtom, (prev) =>
      prev.map((w) => (w.id === ws ? { ...w, sessions: [...w.sessions, session(name)] } : w)),
    );
  });
}

async function press(code: string, init: KeyboardEventInit = {}) {
  await act(async () => void fireEvent.keyDown(document.body, { code, ...init }));
}

const row = (number: number) => screen.getByText(`#${number}`).closest("button") as HTMLButtonElement;
const label = (number: number) => within(row(number)).queryByText("No session");
const hint = () => screen.queryByText("open session");
const viewer = () => screen.queryByRole("button", { name: /All PRs/ });
const openCalls = () => backend.calls.filter((c) => c.cmd === "open_pr_branch_session");
const requested = () => openCalls().map((c) => c.args.prNumber);
const readsOf = (name: string) =>
  backend.calls.filter((c) => c.cmd === "get_session_git_info" && c.args.sessionId === sid(name)).length;
const reads = (...names: string[]) => Object.fromEntries(names.map((n) => [n, readsOf(n)]));

function deferred() {
  let resolve: (value: unknown) => void = () => {};
  let reject: (reason: unknown) => void = () => {};
  const promise = new Promise((ok, no) => {
    resolve = ok;
    reject = no;
  });
  // A request that is never made would leave a rejection unhandled.
  promise.catch(() => {});
  backend.open = () => promise;
  return {
    succeed: async (name: string) => {
      backend.branches[sid(name)] = BRANCHES[12];
      await act(async () => resolve({ session: session(name), created: true }));
    },
    fail: async (reason: string) => {
      await act(async () => reject(reason));
    },
  };
}

beforeEach(() => {
  run += 1;
  ws = `list-a-${run}`;
  wsB = `list-b-${run}`;
  backend.calls.length = 0;
  backend.branches = {};
  backend.hanging = {};
  backend.open = null;
  appStore.set(closeZenModeAtom);
  appStore.set(focusZoneAtom, "panel");
  appStore.set(activePrInChipMapAtom, {});
  if (getActiveConfirm()) resolveConfirm(false);
});

afterEach(() => {
  cleanup();
  document.body.innerHTML = "";
});

describe("the PR list labels the rows without a session", () => {
  it("Rows without a session carry a label", async () => {
    world({ prs: [12, 13], sessions: [{ name: "S0", cached: "nergal/toast" }] });
    await mountList();

    expect(label(13)).not.toBeNull();
    expect(label(12)).toBeNull();
  });

  it("The label waits for the session branches", async () => {
    world({ sessions: [{ name: "S0", cached: "main" }, { name: "S1", now: HANG }] });
    await mountList();

    expect(readsOf("S1")).toBe(1);
    expect(screen.queryByText("No session")).toBeNull();
    await press("KeyO");
    expect(requested()).toEqual([]);

    await act(async () => backend.hanging[sid("S1")]("main"));
    expect(label(12)).not.toBeNull();
  });

  it("A failed branch read does not hide the label", async () => {
    world({ sessions: [{ name: "S1", now: FAIL }] });
    await mountList();

    expect(label(12)).not.toBeNull();
  });

  it("A session that joins while the list shows is read", async () => {
    world();
    await mountList();
    expect(label(12)).not.toBeNull();

    await join("S2", "nergal/toast");

    expect(readsOf("S2")).toBe(1);
    expect(label(12)).toBeNull();
    expect(appStore.get(activeSessionIdAtom)).toBe(sid("S0"));
  });

  it("A cached owner with a deleted folder loses the branch", async () => {
    world({
      sessions: [{ name: "S0", cached: "main" }, { name: "S1", cached: "nergal/toast", now: "unknown" }],
    });
    await mountList();

    expect(readsOf("S1")).toBe(1);
    expect(label(12)).not.toBeNull();
  });

  it("The list reads the branches again after the viewer", async () => {
    world({
      prs: [12, 13],
      sessions: [{ name: "S0", cached: "main" }, { name: "S1", cached: "nergal/toast", now: "unknown" }],
    });
    appStore.set(activePrInChipMapAtom, { [ws]: 13 });
    await mountList();
    expect(viewer()).not.toBeNull();
    backend.calls.length = 0;

    await press("Backspace");

    expect(readsOf("S1")).toBe(1);
    expect(label(12)).not.toBeNull();
  });

  it("The list reads the branches again after a workspace switch", async () => {
    world({
      sessions: [{ name: "S0", cached: "main" }, { name: "S1", cached: "nergal/toast" }],
      others: [{ name: "T0", cached: "main" }],
    });
    const list = await mountList();
    expect(label(12)).toBeNull();
    await list.switchTo(wsB);
    backend.branches[sid("S1")] = "unknown";
    backend.calls.length = 0;

    await list.switchTo(ws);

    expect(readsOf("S1")).toBe(1);
    expect(label(12)).not.toBeNull();
  });

  it("The cursor survives a visit to the viewer", async () => {
    world({ prs: [12, 13] });
    await mountList();
    await press("ArrowDown");

    await press("Enter");
    expect(viewer()).not.toBeNull();
    await press("Backspace");
    expect(viewer()).toBeNull();
    await press("Enter");

    expect(appStore.get(activePrInChipMapAtom)[ws]).toBe(13);
  });

  it("A failed second read keeps the known branch", async () => {
    world({
      prs: [12, 13],
      sessions: [{ name: "S0", cached: "main" }, { name: "S1", cached: "nergal/toast", now: FAIL }],
    });
    await mountList();

    expect(readsOf("S1")).toBe(1);
    expect(label(13)).not.toBeNull();
    expect(label(12)).toBeNull();
  });

  it("Each appearance of the PR list reads every session of the workspace exactly once", async () => {
    world({
      prs: [12, 13],
      sessions: [{ name: "S0", cached: "main" }, { name: "S1", cached: "nergal/toast" }, { name: "S2" }],
      others: [{ name: "T0", cached: "main" }, { name: "T1" }],
    });
    const all = () => reads("S0", "S1", "S2", "S3", "T0", "T1");
    const onlyA = { S0: 1, S1: 1, S2: 1, S3: 0, T0: 0, T1: 0 };

    const list = await mountList();
    await press("ArrowDown");
    expect(all()).toEqual(onlyA);

    await press("Enter");
    backend.calls.length = 0;
    await press("Backspace");
    await press("ArrowUp");
    expect(all()).toEqual(onlyA);

    backend.calls.length = 0;
    await list.switchTo(wsB);
    expect(all()).toEqual({ S0: 0, S1: 0, S2: 0, S3: 0, T0: 1, T1: 1 });

    backend.calls.length = 0;
    await list.switchTo(ws);
    expect(all()).toEqual(onlyA);

    backend.calls.length = 0;
    await join("S3", "main");
    await press("ArrowDown");
    expect(all()).toEqual({ S0: 0, S1: 0, S2: 0, S3: 1, T0: 0, T1: 0 });
  });
});

describe("O in the PR list", () => {
  it("O in the PR list opens a session", async () => {
    world();
    deferred();
    await mountList();

    await press("KeyO");
    await press("KeyO");

    expect(openCalls().map((c) => c.args)).toEqual([
      { workspaceId: ws, prNumber: 12, activeSessionId: sid("S0") },
    ]);
    expect(within(row(12)).queryByText("Opening…")).not.toBeNull();
    expect(label(12)).toBeNull();
  });

  it("O in the PR list asks before launch files", async () => {
    world();
    backend.open = async () => ({ branch: "nergal/toast", commit: "c1", files: [".claude/settings.json"] });
    await mountList();

    await press("KeyO");
    expect(getActiveConfirm()?.opts.title).toBe("Open a session on this branch?");
    await act(async () => resolveConfirm(false));

    expect(openCalls()).toHaveLength(1);
    expect(appStore.get(workspacesAtom)[0].sessions.map((s) => s.id)).toEqual([sid("S0")]);
    expect(label(12)).not.toBeNull();
  });

  it("O in the PR list does nothing on an owned branch", async () => {
    world({ prs: [12, 13], sessions: [{ name: "S1", cached: "nergal/toast" }] });
    await mountList();
    await press("ArrowDown");
    expect(hint()).not.toBeNull();
    await press("ArrowUp");

    await press("KeyO");

    expect(requested()).toEqual([]);
    expect(hint()).toBeNull();
  });

  it("Held or modified O in the PR list", async () => {
    world();
    deferred();
    await mountList();

    await press("KeyO", { repeat: true });
    await press("KeyO", { ctrlKey: true });
    await press("KeyO", { altKey: true });
    await press("KeyO", { shiftKey: true });
    expect(requested()).toEqual([]);

    await press("KeyO");
    expect(requested()).toEqual([12]);
  });

  it("A successful open from the list shows the pull request", async () => {
    world();
    const open = deferred();
    await mountList();
    await press("KeyO");

    await open.succeed("S9");

    expect(appStore.get(activeSessionIdAtom)).toBe(sid("S9"));
    expect(appStore.get(activePrInChipMapAtom)[ws]).toBe(12);
    expect(appStore.get(rightPanelCollapsedMapAtom)[sid("S9")]).toBe(false);
    expect(viewer()).not.toBeNull();
  });

  it("A failed open from the list keeps the list", async () => {
    world();
    const open = deferred();
    await mountList();
    await press("KeyO");

    await open.fail("fetch failed");

    expect(fakeToast.raised).toContainEqual(
      expect.objectContaining({ message: "Could not open session", description: "fetch failed", type: "error" }),
    );
    expect(viewer()).toBeNull();
    expect(label(12)).not.toBeNull();
    expect(within(row(12)).queryByText("Opening…")).toBeNull();
  });

  it("Keys of the list wait behind a dialog", async () => {
    world({ prs: [12, 13] });
    deferred();
    await mountList();
    const dialog = document.body.appendChild(document.createElement("div"));
    dialog.setAttribute("data-slot", "dialog-content");

    await press("ArrowDown");
    await press("Enter");
    await press("KeyO");

    expect(viewer()).toBeNull();
    expect(requested()).toEqual([]);
    dialog.remove();
    await press("Enter");
    expect(appStore.get(activePrInChipMapAtom)[ws]).toBe(12);
  });
});
