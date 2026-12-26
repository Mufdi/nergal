// @vitest-environment happy-dom
import { readFileSync } from "node:fs";
import { act, cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { createStore, Provider } from "jotai";
import { afterEach, describe, expect, it, vi } from "vitest";
import { NoticeStack } from "@/components/notices/NoticeStack";
import { Dialog, DialogContent, DialogTitle } from "@/components/ui/dialog";
import { worktreeRequestsAtom } from "@/stores/worktreeGate";

const calls = vi.hoisted(() => [] as string[]);

vi.mock("@/lib/tauri", () => ({
  invoke: vi.fn(async (command: string) => {
    calls.push(command);
    return [];
  }),
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));
vi.mock("@/components/terminal/terminalService", () => ({ focusActive: () => {} }));

const request = {
  id: "req-1",
  kind: { type: "create" },
  requesting_session: "session-1",
  workspace_id: "ws-1",
  repo_path: "/repo",
  branch_name: "feature",
  prompt: "fix it",
  agent: null,
  permission_preset: null,
  startup_command: null,
  allow_skip_in_cycle: false,
  created_at: 0,
  timeout_secs: 600,
  resources: { worktree_count: 1, free_disk_bytes: 1024, soft_cap: 8, over_soft_cap: false },
};

// happy-dom does not load the stylesheet, so the rule is read from it and applied by hand.
const css = readFileSync(`${process.cwd()}/src/styles/globals.css`, "utf8");
const rule = /:root:has\(([^{]+)\)\s*\[data-focus-zone="worktree-gate"\]\s*\{\s*z-index:\s*(\d+);/.exec(css);

const zOf = (element: Element) =>
  Number([...element.classList].map((name) => /^z-\[?(\d+)\]?$/.exec(name)?.[1]).find(Boolean) ?? NaN);
const card = () => document.querySelector<HTMLElement>('[data-focus-zone="worktree-gate"]')!;
const cardLevel = () => (document.querySelector(rule![1]) ? Number(rule![2]) : zOf(card()));
const toastLevel = () => zOf(document.querySelector("[data-toast-region]")!);

function mount(open: boolean, extra?: React.ReactNode) {
  const store = createStore();
  store.set(worktreeRequestsAtom, [request] as never);
  const view = (isOpen: boolean) => (
    <Provider store={store}>
      <NoticeStack />
      <Dialog open={isOpen}>
        <DialogContent>
          <DialogTitle>Settings</DialogTitle>
        </DialogContent>
      </Dialog>
      {extra}
    </Provider>
  );
  const { rerender } = render(view(open));
  return (isOpen: boolean) => act(async () => rerender(view(isOpen)));
}

afterEach(() => {
  cleanup();
  calls.length = 0;
});

describe("the request card and an open dialog", () => {
  it("An open dialog shows in front of the request card", async () => {
    const setOpen = mount(false);
    const shown = card();
    expect(cardLevel()).toBeGreaterThan(56);

    await setOpen(true);

    const dialogLevel = zOf(document.querySelector('[data-slot="dialog-content"]')!);
    expect(cardLevel()).toBeLessThan(dialogLevel);
    expect(toastLevel()).toBeGreaterThan(dialogLevel);
    expect(card()).toBe(shown);
  });

  it("keeps the stack itself without a level, or both would move together", () => {
    mount(false);
    const stack = card().parentElement!;

    expect(stack.contains(document.querySelector("[data-toast-region]"))).toBe(true);
    expect(zOf(stack)).toBeNaN();
    expect(stack.classList.contains("fixed")).toBe(false);
  });

  it.each([
    ["the command palette", <div key="p" data-command-palette="" />],
    ["the vault search", <div key="v" role="dialog" aria-modal="true" />],
  ])("goes behind %s", (_name, overlay) => {
    mount(false, overlay);

    expect(cardLevel()).toBeLessThan(50);
  });

  it("stays in front of the full screen view, which is not a dialog", () => {
    mount(false, <div role="dialog" data-zen-view="" />);

    expect(cardLevel()).toBeGreaterThan(56);
  });

  it("The request card works again after the dialog closes: keyboard", async () => {
    const setOpen = mount(true);
    await setOpen(false);

    await userEvent.click(card());
    await vi.waitFor(() => expect(card().contains(document.activeElement)).toBe(true));
    await userEvent.keyboard("d");

    expect(calls).toContain("deny_worktree_request");
  });

  it("The request card works again after the dialog closes: mouse", async () => {
    const setOpen = mount(true);
    await setOpen(false);

    await userEvent.click(screen.getByRole("button", { name: /Approve/ }));

    expect(calls).toContain("approve_worktree_request");
  });
});
