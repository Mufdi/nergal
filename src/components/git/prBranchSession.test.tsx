// @vitest-environment happy-dom
import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { Provider, useAtomValue } from "jotai";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { PrViewer } from "@/components/git/PrViewer";
import { PrsChip } from "@/components/git/chips/PrsChip";
import { GitFullView } from "@/components/zen/ZenMode";
import { getActiveConfirm, resolveConfirm } from "@/lib/confirm";
import {
  activePrInChipMapAtom,
  gitChipModeAtom,
  gitInfoMapAtom,
  prAnnotationsMapAtom,
  prsCacheMapAtom,
} from "@/stores/git";
import { appStore } from "@/stores/jotaiStore";
import { rightPanelCollapsedMapAtom } from "@/stores/panelCollapse";
import { activePanelViewMapAtom, tabStateMapAtom, type Tab } from "@/stores/rightPanel";
import {
  activeSessionIdAtom,
  sessionLaunchModeAtom,
  workspacesAtom,
  type Session,
} from "@/stores/workspace";
import { closeZenModeAtom, prZenAtom } from "@/stores/zenMode";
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

function prData() {
  return {
    workspaceId: ws,
    prNumber: 12,
    title: "Toast",
    state: "OPEN",
    url: "https://example.invalid/pr/12",
    baseRefName: "main",
    headRefName: head,
    updatedAt: "2026-12-26T00:00:00Z",
  };
}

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

function mountViewer(props: { defaultPickerOpen?: boolean } = {}) {
  return render(
    <Provider store={appStore}>
      <PrViewer data={prData()} {...props} />
    </Provider>,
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

function mountFullView() {
  appStore.set(prZenAtom, prData());
  return render(
    <Provider store={appStore}>
      <RightSide />
      <GitFullView />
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
const queryOpenButton = () => screen.queryByRole("button", { name: /Open session on branch|Opening…/ });
const applyButton = (scope = screen as Pick<typeof screen, "getByText">) =>
  scope.getByText(/Apply with Agent \(1\)/).closest("button") as HTMLButtonElement;
const draft = () => screen.getByPlaceholderText(DRAFT) as HTMLTextAreaElement;
const annotations = () =>
  (appStore.get(prAnnotationsMapAtom)[`${ws}:12`] ?? []).map((a) => [a.hunkIndex, a.text]);
const openCalls = () => backend.calls.filter((c) => c.cmd === "open_pr_branch_session");
const diffShown = () => screen.findByText("1/2");

/// Leaves a draft on chunk 1 and mounts the viewer again, so the draft is not focused.
async function viewerWithDraft(text: string, props: { defaultPickerOpen?: boolean } = {}) {
  const user = userEvent.setup();
  const first = mountViewer();
  await diffShown();
  await user.keyboard("a");
  await user.type(await screen.findByPlaceholderText(DRAFT), text);
  first.unmount();
  mountViewer(props);
  await diffShown();
  return user;
}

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

describe("the PR viewer offers a session on the pull request branch", () => {
  it("The button shows when no session has the branch", async () => {
    world({ annotations: 1 });
    mountViewer();
    await diffShown();

    expect(applyButton().disabled).toBe(true);
    expect(openButton().textContent).toContain("Open session on branch");
  });

  it("The button is absent when a session has the branch", async () => {
    world({ sessions: [["S1", "nergal/toast"]], annotations: 1 });
    mountViewer();
    await diffShown();

    expect(queryOpenButton()).toBeNull();
  });

  it("The active session wins among several on the branch", async () => {
    world({ sessions: [["S1", "nergal/toast"], ["S2", "nergal/toast"]], active: "S2", annotations: 1 });
    mountViewer();
    await diffShown();

    expect(applyButton().disabled).toBe(false);
  });

  it("A session whose folder is gone does not own the branch", async () => {
    world({ head: "feat/login", sessions: [["S1", "feat/login"]], annotations: 1 });
    backend.branches[sid("S1")] = "unknown";
    mountViewer();
    await diffShown();

    await waitFor(() => expect(queryOpenButton()).not.toBeNull());
  });
});

describe("the opened session is ready for Apply with Agent", () => {
  it("Apply with Agent is enabled when the open ends", async () => {
    const user = userEvent.setup();
    world({ annotations: 1 });
    const open = deferred();
    mountPanel();
    await diffShown();

    await user.click(openButton());
    await open.succeed();

    expect(openCalls()[0].args).toEqual({ workspaceId: ws, prNumber: 12, activeSessionId: sid("S0") });
    expect(appStore.get(activeSessionIdAtom)).toBe(sid("S2"));
    expect(appStore.get(activePanelViewMapAtom)[sid("S2")]).toBe("git");
    expect(appStore.get(rightPanelCollapsedMapAtom)[sid("S2")]).toBe(false);
    await waitFor(() => expect(applyButton().disabled).toBe(false));
  });

  it("An existing session with a hidden panel shows the pull request", async () => {
    const user = userEvent.setup();
    world({ sessions: [["S1", "main"]], annotations: 1 });
    const fileTab: Tab = { id: "file:x.ts", type: "file", label: "x.ts", pinned: false, dirty: false, category: "document", data: {} };
    appStore.set(rightPanelCollapsedMapAtom, (prev) => ({ ...prev, [sid("S1")]: true }));
    appStore.set(tabStateMapAtom, (prev) => ({
      ...prev,
      [sid("S1")]: { tabs: [fileTab], activeTabId: fileTab.id, previewTabId: null },
    }));
    const open = deferred();
    mountPanel();
    await diffShown();

    await user.click(openButton());
    await open.succeed("S1", false);

    expect(appStore.get(activeSessionIdAtom)).toBe(sid("S1"));
    expect(appStore.get(sessionLaunchModeAtom)[sid("S1")]).toBe("continue");
    expect(appStore.get(rightPanelCollapsedMapAtom)[sid("S1")]).toBe(false);
    expect(appStore.get(activePanelViewMapAtom)[sid("S1")]).toBe("git");
    expect(appStore.get(tabStateMapAtom)[sid("S1")].activeTabId).toBeNull();
    expect(appStore.get(tabStateMapAtom)[sid("S1")].tabs).toEqual([fileTab]);
    expect(appStore.get(activePrInChipMapAtom)[ws]).toBe(12);
    await waitFor(() => expect(applyButton().disabled).toBe(false));
  });

  it("A second click does nothing while the first runs", async () => {
    const user = userEvent.setup();
    world();
    deferred();
    const first = mountViewer();
    await diffShown();
    await user.click(openButton());

    first.unmount();
    mountViewer();
    await diffShown();

    expect(openButton().textContent).toContain("Opening…");
    expect(openButton().disabled).toBe(true);
    await user.click(openButton());
    expect(openCalls()).toHaveLength(1);
  });

  it("A failed open shows the reason", async () => {
    const user = userEvent.setup();
    world({ head: "feat/old" });
    const open = deferred();
    mountViewer();
    await diffShown();
    const reason = "Branch feat/old no longer exists on origin (PR #4 is merged).";

    await user.click(openButton());
    await open.fail(reason);

    expect(fakeToast.raised).toContainEqual(
      expect.objectContaining({ message: "Could not open session", description: reason, type: "error" }),
    );
    expect(openButton().disabled).toBe(false);
  });
});

describe("a full view closes before the session changes", () => {
  const fullView = () => screen.queryByRole("dialog", { name: "PR #12 full view" });

  it("An open from the full view closes it and shows the pull request", async () => {
    const user = userEvent.setup();
    world({ annotations: 1 });
    const open = deferred();
    mountFullView();
    await diffShown();

    await user.click(within(fullView()!).getByRole("button", { name: /Open session on branch/ }));
    expect(fullView()).not.toBeNull();
    expect(appStore.get(activeSessionIdAtom)).toBe(sid("S0"));
    await open.succeed();

    expect(fullView()).toBeNull();
    expect(appStore.get(activeSessionIdAtom)).toBe(sid("S2"));
    const panel = within(screen.getByRole("region", { name: "right panel" }));
    await waitFor(() => expect(applyButton(panel).disabled).toBe(false));
  });

  it("A failed open keeps the full view", async () => {
    const user = userEvent.setup();
    world();
    const open = deferred();
    mountFullView();
    await diffShown();

    await user.click(openButton());
    await open.fail("boom");

    expect(fullView()).not.toBeNull();
    expect(fakeToast.raised).toContainEqual(
      expect.objectContaining({ message: "Could not open session", description: "boom" }),
    );
    expect(openButton().disabled).toBe(false);
    expect(appStore.get(activeSessionIdAtom)).toBe(sid("S0"));
  });

  it("A draft typed while the open runs stays", async () => {
    const user = userEvent.setup();
    world({ annotations: 1 });
    const open = deferred();
    mountFullView();
    await diffShown();
    await user.click(openButton());

    await user.keyboard("j");
    await user.keyboard("a");
    await user.type(await screen.findByPlaceholderText(DRAFT), "rename the flag");
    await open.succeed();

    expect(fullView()).toBeNull();
    await screen.findByPlaceholderText(DRAFT);
    expect(draft().value).toBe("rename the flag");
    expect(screen.getByText("1 annotation")).toBeDefined();
  });

  it("Saving or cancelling a draft during the open keeps its result", async () => {
    const user = userEvent.setup();
    world();
    const open = deferred();
    mountPanel();
    await diffShown();
    await user.click(openButton());

    await user.keyboard("a");
    await user.type(await screen.findByPlaceholderText(DRAFT), "keep");
    await user.keyboard("{Control>}{Enter}{/Control}");
    await user.keyboard("j");
    await user.keyboard("a");
    await user.type(await screen.findByPlaceholderText(DRAFT), "discard");
    await user.keyboard("{Escape}");
    await open.succeed();

    expect(appStore.get(activeSessionIdAtom)).toBe(sid("S2"));
    await screen.findByText("1 annotation");
    expect(annotations()).toEqual([[0, "keep"]]);
    expect(screen.queryByPlaceholderText(DRAFT)).toBeNull();
  });
});

describe("an open draft does not take the keyboard", () => {
  it("The viewer keys work with an unfocused draft", async () => {
    world();
    const user = await viewerWithDraft("keep me");
    expect(draft().value).toBe("keep me");
    expect(document.activeElement).not.toBe(draft());

    await user.keyboard("j");
    expect(screen.getByText("2/2")).toBeDefined();
    await user.keyboard("{Escape}");
    await user.keyboard("{Control>}{ArrowRight}{/Control}");

    expect(screen.getByText("b.ts")).toBeDefined();
    expect(screen.queryByPlaceholderText(DRAFT)).toBeNull();
    await user.keyboard("{Control>}{ArrowLeft}{/Control}");
    expect(draft().value).toBe("keep me");
  });

  it("The file picker works with an open draft", async () => {
    world();
    const user = await viewerWithDraft("keep me", { defaultPickerOpen: true });

    await user.keyboard("j");
    await user.keyboard("{Enter}");

    expect(screen.queryByText("PR files (2)")).toBeNull();
    expect(screen.getByText("b.ts")).toBeDefined();
    await user.keyboard("{Control>}{ArrowLeft}{/Control}");
    expect(draft().value).toBe("keep me");
  });

  it("Annotate keeps the text of a draft", async () => {
    world();
    const user = await viewerWithDraft("keep me");

    await user.keyboard("a");
    await waitFor(() => expect(document.activeElement).toBe(draft()));
    expect(draft().value).toBe("keep me");
    act(() => draft().blur());
    await user.keyboard("j");
    await user.keyboard("a");

    expect(annotations()).toEqual([[0, "keep me"]]);
    expect(draft().value).toBe("");
    expect(screen.getByText("2/2")).toBeDefined();
  });

  it("annotate on another chunk drops an empty draft", async () => {
    world();
    const user = userEvent.setup();
    mountViewer();
    await diffShown();
    await user.keyboard("a");
    await screen.findByPlaceholderText(DRAFT);
    act(() => draft().blur());

    await user.keyboard("j");
    await user.keyboard("a");

    expect(screen.getByText("2/2")).toBeDefined();
    expect(screen.getAllByPlaceholderText(DRAFT)).toHaveLength(1);
    expect(annotations()).toEqual([]);
  });

  it("M does nothing while a draft is open", async () => {
    world();
    const user = await viewerWithDraft("keep me");
    expect(draft().value).toBe("keep me");

    await user.keyboard("m");

    expect(getActiveConfirm()).toBeFalsy();
    expect(draft().value).toBe("keep me");
    const merge = screen.getByText(/Merge into/).closest("button") as HTMLButtonElement;
    expect(merge.disabled).toBe(false);
  });

  it("Space on the Save button saves the draft", async () => {
    world();
    const user = userEvent.setup();
    mountViewer();
    await diffShown();
    await user.keyboard("a");
    await user.type(await screen.findByPlaceholderText(DRAFT), "keep me");
    act(() => screen.getByRole("button", { name: /^Save/ }).focus());

    await user.keyboard(" ");

    expect(annotations()).toEqual([[0, "keep me"]]);
    expect(screen.queryByText(/lines? hidden/)).toBeNull();
  });
});
