// @vitest-environment happy-dom
import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { Provider, useAtomValue } from "jotai";
import { beforeEach, expect, it, vi } from "vitest";
import { PrsChip } from "@/components/git/chips/PrsChip";
import { getActiveConfirm, resolveConfirm } from "@/lib/confirm";
import {
  activePrInChipMapAtom,
  gitChipModeAtom,
  gitInfoMapAtom,
  prAnnotationsMapAtom,
  prsCacheMapAtom,
} from "@/stores/git";
import { appStore } from "@/stores/jotaiStore";
import {
  activeSessionIdAtom,
  workspacesAtom,
  type Session,
} from "@/stores/workspace";
import { focusZoneAtom } from "@/stores/shortcuts";
import { closeZenModeAtom } from "@/stores/zenMode";
import { fakeToast } from "@/test/fakeToast";

const backend = vi.hoisted(() => ({
  calls: [] as { cmd: string; args: Record<string, unknown> }[],
  branches: {} as Record<string, string>,
  open: null as null | (() => Promise<unknown>),
  diff: "",
}));

vi.mock("@/lib/tauri", () => ({
  invoke: async (cmd: string, args: Record<string, unknown> = {}) => {
    backend.calls.push({ cmd, args });
    if (cmd === "get_pr_diff") return backend.diff;
    if (cmd === "get_pr_checks") return null;
    if (cmd === "get_session_git_info") {
      const branch = backend.branches[args.sessionId as string] ?? "main";
      return { branch, dirty: false, ahead: 0, lines_added: 0, lines_removed: 0 };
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

const DIFF = [
  "diff --git a/a.ts b/a.ts",
  "@@ -1,1 +1,1 @@ one",
  "-a",
  "+A",
  "@@ -10,1 +10,1 @@ two",
  "-b",
  "+B",
  "diff --git a/b.ts b/b.ts",
  "@@ -1,1 +1,1 @@ three",
  "-c",
  "+C",
].join("\n");

const DRAFT = /What should change/;
let run = 0;
let ws = "";

const sid = (name: string) => `${name}-${run}`;

function session(name: string, updatedAt = 0): Session {
  return {
    id: sid(name),
    name,
    workspace_id: ws,
    worktree_path: `/work/${name}`,
    worktree_branch: null,
    merge_target: null,
    status: "idle",
    created_at: 0,
    updated_at: updatedAt,
  };
}

let head = "nergal/toast";

interface World {
  head?: string;
  /// Session name and the branch it was last read on, in workspace order.
  sessions?: [string, string][];
  active?: string;
  annotations?: number;
}

function world({ head: branch = "nergal/toast", sessions = [], active = "S0", annotations = 0 }: World = {}) {
  head = branch;
  const all: [string, string][] = sessions.some(([name]) => name === "S0")
    ? sessions
    : [["S0", "main"], ...sessions];
  appStore.set(workspacesAtom, [
    { id: ws, name: "proj", repo_path: "/work/proj", sessions: all.map(([n]) => session(n)), created_at: 0, is_git: true },
  ]);
  appStore.set(activeSessionIdAtom, sid(active));
  for (const [name, on] of all) {
    backend.branches[sid(name)] = on;
    appStore.set(gitInfoMapAtom, (prev) => ({
      ...prev,
      [sid(name)]: { branch: on, dirty: false, ahead: 0, lines_added: 0, lines_removed: 0 },
    }));
  }
  appStore.set(prsCacheMapAtom, {
    [ws]: {
      fetchedAt: Date.now(),
      data: [
        {
          number: 12,
          title: "Toast",
          state: "OPEN",
          url: "https://example.invalid/pr/12",
          base_ref_name: "main",
          head_ref_name: branch,
          updated_at: "2026-12-26T00:00:00Z",
        },
      ],
    },
  });
  appStore.set(gitChipModeAtom, (prev) => ({ ...prev, [sid(active)]: "prs" }));
  appStore.set(
    prAnnotationsMapAtom,
    annotations ? { [`${ws}:12`]: [{ id: "x", hunkIndex: 0, text: "saved note" }] } : {},
  );
}

function RightSide() {
  const sessionId = useAtomValue(activeSessionIdAtom);
  const chips = useAtomValue(gitChipModeAtom);
  if (!sessionId || chips[sessionId] !== "prs") return null;
  return (
    <section aria-label="right panel">
      <PrsChip sessionId={sessionId} workspaceId={ws} />
    </section>
  );
}

function mountPanel() {
  appStore.set(activePrInChipMapAtom, { [ws]: 12 });
  return render(
    <Provider store={appStore}>
      <RightSide />
    </Provider>,
  );
}

function deferred() {
  let resolve: (value: unknown) => void = () => {};
  let reject: (reason: unknown) => void = () => {};
  const promise = new Promise((ok, no) => {
    resolve = ok;
    reject = no;
  });
  backend.open = () => promise;
  return {
    /// The new session is on the pull request branch from now on.
    succeed: async (name = "S2", created = true) => {
      backend.branches[sid(name)] = head;
      await act(async () => resolve({ session: session(name, 5), created }));
    },
    fail: async (reason: string) => {
      await act(async () => reject(reason));
    },
  };
}

const openButton = () => screen.getByRole("button", { name: /Open session on branch|Opening…/ }) as HTMLButtonElement;
const draft = () => screen.getByPlaceholderText(DRAFT) as HTMLTextAreaElement;
const openCalls = () => backend.calls.filter((c) => c.cmd === "open_pr_branch_session");
const diffShown = () => screen.findByText("1/2");

beforeEach(() => {
  run += 1;
  ws = `w-${run}`;
  backend.calls.length = 0;
  backend.branches = {};
  backend.open = null;
  backend.diff = DIFF;
  appStore.set(closeZenModeAtom);
  if (getActiveConfirm()) resolveConfirm(false);
});

it("An open on a session that is being deleted fails with a message", async () => {
  const user = userEvent.setup();
  world({ annotations: 1 });
  const open = deferred();
  mountPanel();
  await diffShown();

  await user.click(openButton());
  await open.succeed("S1", false);

  expect(appStore.get(activeSessionIdAtom)).toBe(sid("S0"));
  expect(fakeToast.raised[fakeToast.raised.length - 1]?.description).toContain("is being deleted");
});

it("Backspace on a button of the draft stays in the viewer", async () => {
  const user = userEvent.setup();
  world();
  appStore.set(focusZoneAtom, "panel");
  mountPanel();
  await diffShown();
  await user.keyboard("a");
  await user.type(await screen.findByPlaceholderText(DRAFT), "keep me");

  screen.getByRole("button", { name: /Save/ }).focus();
  await user.keyboard("{Backspace}");

  expect(draft().value).toBe("keep me");
});

const ASK = { branch: "nergal/toast", commit: "c1", files: [".claude/<b>x</b>.json"] };

it("A branch with launch files opens only after the user accepts them", async () => {
  const user = userEvent.setup();
  world();
  const answers: unknown[] = [ASK, { ...ASK, commit: "c2" }, { session: session("S2", 5), created: true }];
  backend.open = async () => answers.shift();
  mountPanel();
  await diffShown();

  await user.click(openButton());
  expect(getActiveConfirm()?.opts.body).toContain(".claude/&lt;b&gt;x&lt;/b&gt;.json");
  await act(async () => resolveConfirm(true));
  expect(openCalls().map((c) => c.args.acceptedCommit)).toEqual([undefined, "c1"]);
  await act(async () => resolveConfirm(true));

  expect(openCalls().map((c) => c.args.acceptedCommit)).toEqual([undefined, "c1", "c2"]);
  expect(appStore.get(activeSessionIdAtom)).toBe(sid("S2"));
});

it("Declining the launch files opens nothing and frees the button", async () => {
  const user = userEvent.setup();
  world();
  backend.open = async () => ASK;
  mountPanel();
  await diffShown();

  await user.click(openButton());
  await act(async () => resolveConfirm(false));

  expect(openCalls()).toHaveLength(1);
  expect(appStore.get(activeSessionIdAtom)).toBe(sid("S0"));
  expect(openButton().disabled).toBe(false);
});
