// @vitest-environment happy-dom
import { launch, type World } from "@/test/autosaveMocks";
import { fake } from "@/test/fakeFileBackend";
import { fakeToast, resetFakeToast } from "@/test/fakeToast";
import { act, cloneElement, createElement, type ReactElement, type ReactNode } from "react";
import { createRoot, type Root } from "react-dom/client";
import { Provider } from "jotai";
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@/components/git/chips/ChipStrip", () => ({ ChipStrip: () => null }));
vi.mock("@/components/git/chips/FilesChip", () => ({ FilesChip: () => null }));
vi.mock("@/components/ui/tooltip", () => ({
  Tooltip: ({ children }: { children: ReactNode }) => createElement("span", null, children),
  TooltipTrigger: ({ render, children }: { render: ReactElement; children: ReactNode }) =>
    cloneElement(render, {}, children),
  TooltipContent: () => null,
}));

const CHANGED = "This file changed on disk. Autosave is paused.";
const DISCARD_TITLE = "Discard unsaved changes?";
const LOAD_FAILED = "Could not load the disk version: ";

let w: World;
const extraRoots: { root: Root; host: HTMLElement }[] = [];

beforeAll(async () => {
  await import("@/components/git/GitPanel");
  await import("@/components/git/PrViewer");
}, 60_000);

beforeEach(async () => {
  fake.reset();
  w = await launch();
});

afterEach(async () => {
  for (const { root, host } of extraRoots.splice(0)) {
    await act(async () => root.unmount());
    host.remove();
  }
  await w.dispose();
});

async function mount(node: ReactNode): Promise<HTMLElement> {
  const host = document.createElement("div");
  document.body.appendChild(host);
  const root = createRoot(host);
  extraRoots.push({ root, host });
  await act(async () => root.render(createElement(Provider, { store: w.store }, node)));
  await w.tick();
  return host;
}

async function click(host: HTMLElement, label: string): Promise<void> {
  const button = [...host.querySelectorAll("button")].find((b) => b.textContent?.includes(label));
  if (!button) throw new Error(`no button "${label}"`);
  await w.run(() => button.click());
}

async function backendRemovesS1(): Promise<void> {
  const { workspacesAtom } = await import("@/stores/workspace");
  const after = w.store
    .get(workspacesAtom)
    .map((ws) => ({ ...ws, sessions: ws.sessions.filter((s) => s.id !== "s1") }));
  fake.handlers.set("get_workspaces", () => after);
}

/// Returns what the disk held each time the backend was asked to clean up.
function onCleanup(refusal?: string): (string | undefined)[] {
  const seen: (string | undefined)[] = [];
  fake.handlers.set("cleanup_merged_session", () => {
    seen.push(w.disk("s1", "foo.ts"));
    if (refusal) throw refusal;
    return { deleted: true, warnings: [], archived_plans_path: null };
  });
  return seen;
}

async function cleanupFromGitPanel(): Promise<void> {
  const { GitPanel } = await import("@/components/git/GitPanel");
  const { prInfoMapAtom } = await import("@/stores/git");
  const pr = { number: 12, title: "t", state: "MERGED", url: "u12" };
  fake.handlers.set("get_pr_status", () => pr);
  fake.handlers.set("get_session_git_info", () => ({ branch: "feat", dirty: false, ahead: 0 }));
  fake.handlers.set("has_pending_merge", () => false);
  fake.handlers.set("git_stash_list", () => []);
  fake.handlers.set("list_prs", () => []);
  w.store.set(prInfoMapAtom, { s1: { data: pr, fetchedAt: Date.now() } });
  const host = await mount(createElement(GitPanel, { sessionId: "s1" }));
  await click(host, "Cleanup session");
  await w.tick();
}

async function cleanupFromPrViewer(): Promise<void> {
  const { PrViewer } = await import("@/components/git/PrViewer");
  const { gitInfoMapAtom } = await import("@/stores/git");
  fake.handlers.set("get_pr_diff", () => "");
  fake.handlers.set("get_pr_checks", () => null);
  fake.handlers.set("get_session_git_info", () => ({ branch: "feat", dirty: false, ahead: 0 }));
  const info = { branch: "feat", dirty: false, ahead: 0, lines_added: 0, lines_removed: 0 };
  w.store.set(gitInfoMapAtom, (prev) => ({ ...prev, s1: info }));
  const data = {
    workspaceId: "w1",
    prNumber: 12,
    title: "t",
    state: "OPEN",
    url: "u12",
    baseRefName: "main",
    headRefName: "feat",
    updatedAt: "2026-03-01T00:00:00Z",
  };
  const host = await mount(createElement(PrViewer, { data }));
  await click(host, "Merge into");
  await w.answer(true);
  await w.tick();
}

const entryPoints = [
  { from: "the Git panel", cleanup: cleanupFromGitPanel },
  { from: "the PR viewer", cleanup: cleanupFromPrViewer },
];

async function tabStateOf(sessionId: string): Promise<unknown> {
  const { tabStateMapAtom } = await import("@/stores/rightPanel");
  return w.store.get(tabStateMapAtom)[sessionId];
}

const recoveredToasts = () => fakeToast.raised.filter((t) => t.id === "recovery-saved");

async function expectOneCopyAndPrunedTabs(): Promise<void> {
  await w.tick(10_000);
  expect(fake.copies.map((c) => c.content)).toEqual(["A EDITX"]);
  expect(w.lastToast("recovery-saved")?.message).toBe("Unsaved text recovered");
  expect(w.lastToast("recovery-saved")?.description).toContain("foo.ts");
  expect(await tabStateOf("s1")).toBeUndefined();
}

describe("Cleaning up a merged session keeps unsaved text", () => {
  it.each(entryPoints)("Saves pending text before the cleanup from $from", async ({ cleanup }) => {
    const atCleanup = onCleanup();
    await backendRemovesS1();
    await w.open("s1", "foo.ts", "A");
    await w.type(" EDITX");

    await cleanup();

    expect(atCleanup).toEqual(["A EDITX"]);
  });

  it.each(entryPoints)("Leaves one copy of a tab in conflict, cleaned from $from", async ({ cleanup }) => {
    onCleanup();
    await backendRemovesS1();
    await w.conflict("s1", "foo.ts");

    await cleanup();

    await expectOneCopyAndPrunedTabs();
  });

  it("leaves one copy when only the transition runs, as on the ctl path", async () => {
    const { transitionAfterCleanupAction } = await import("@/stores/git");
    await backendRemovesS1();
    await w.conflict("s1", "foo.ts");

    await w.run(() => {
      void w.store.set(transitionAfterCleanupAction, { deletedSessionId: "s1", workspaceId: "w1", warnings: [] });
    });

    await expectOneCopyAndPrunedTabs();
  });

  it.each(entryPoints)("Leaves one copy of a tab in conflict: none when the backend refuses the cleanup from $from", async ({ cleanup }) => {
    const atCleanup = onCleanup("the worktree has uncommitted changes");
    await w.conflict("s1", "foo.ts");

    await cleanup();
    await w.tick(10_000);

    expect(atCleanup).toHaveLength(1);
    expect(fake.copies).toEqual([]);
    expect(recoveredToasts()).toEqual([]);
    expect(w.text()).toBe("A EDITX");
    expect(w.screen()).toContain(CHANGED);
    expect(await tabStateOf("s1")).toBeDefined();
  });
});

async function typeIntoAStuckSave() {
  await w.open("s1", "foo.ts", "A");
  const gate = fake.hold("save_file_if_unchanged", "foo.ts");
  await w.type(" EDITX");
  await w.tick(1000);
  expect(gate.started).toBe(true);
  return gate;
}

describe("Closing a tab whose save never returns", () => {
  it("asks after at most 2 s, keeps the tab on Cancel and closes it on Discard", async () => {
    const gate = await typeIntoAStuckSave();

    await w.closeTab("foo.ts");
    await w.tick(2000);

    expect(w.dialog()?.title).toBe(DISCARD_TITLE);
    await w.answer(false);
    expect(w.isOpen("s1", "foo.ts")).toBe(true);
    expect(w.text()).toBe("A EDITX");

    await w.closeTab("foo.ts");
    await w.tick(2000);
    expect(w.dialog()?.title).toBe(DISCARD_TITLE);
    await w.answer(true);
    expect(w.isOpen("s1", "foo.ts")).toBe(false);

    const toasts = fakeToast.raised.length;
    gate.release();
    await w.tick(10_000);

    expect(w.isOpen("s1", "foo.ts")).toBe(false);
    expect(w.dialog()).toBeNull();
    expect(fake.called("save_file_if_unchanged")).toHaveLength(1);
    expect(fake.copies).toEqual([]);
    expect(fakeToast.raised).toHaveLength(toasts);
  });

  it("shows one dialog for two close requests", async () => {
    await typeIntoAStuckSave();

    await w.closeTab("foo.ts");
    await w.tick(100);
    await w.closeTab("foo.ts");
    await w.tick(2000);

    expect(w.dialog()?.title).toBe(DISCARD_TITLE);
    await w.answer(false);
    await w.tick(5000);
    expect(w.dialog()).toBeNull();
    expect(w.isOpen("s1", "foo.ts")).toBe(true);
  });
});

describe("A failed Load disk version", () => {
  it("says that the load failed, keeps text and conflict, and clears on a later load", async () => {
    await w.conflict("s1", "foo.ts");
    fake.disk.delete(fake.key("s1", "foo.ts"));

    await w.press("Load disk version");

    expect(w.screen()).toContain(`${LOAD_FAILED}No such file or directory (os error 2)`);
    expect(w.screen()).not.toContain("Not saved:");
    expect(w.text()).toBe("A EDITX");
    expect(w.screen()).toContain(CHANGED);

    w.writeDisk("s1", "foo.ts", "C");
    await w.press("Load disk version");

    expect(w.text()).toBe("C");
    expect(w.screen()).not.toContain(LOAD_FAILED);
    expect(w.screen()).not.toContain(CHANGED);
  });
});

describe("A recovery copy retried at exit", () => {
  it("is announced by the next launch when the session had a pending delete", async () => {
    await w.mountApp();
    await w.conflict("s1", "foo.ts");
    await w.switchSession("s2");
    await w.deleteSession("s1");
    await w.tick(1000);
    let attempts = 0;
    fake.refuseCopies = () => ++attempts === 1;

    const end = await w.quit();

    expect(attempts).toBe(2);
    expect(end.copies.map((c) => [c.content, c.announcedAt])).toEqual([["A EDITX", null]]);

    await w.dispose();
    resetFakeToast();
    w = await launch();
    await w.mountApp();

    expect(recoveredToasts()).toHaveLength(1);
    expect(w.lastToast("recovery-saved")?.description).toContain("foo.ts");
  });
});
