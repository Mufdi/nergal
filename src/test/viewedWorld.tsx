import { act, fireEvent, screen, within } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { createStore } from "jotai";
import { expect, vi } from "vitest";
import { fileMapAtom } from "@/stores/files";
import { activeSessionIdAtom } from "@/stores/workspace";
import { added, fileDiff, newFileDiff } from "@/test/diffWorld";

export const SESSION = "s-viewed";
export const ROOT = "/repo/";

export const digestOf = (text: string) => `digest:${text}`;

export const relative = (path: string) => (path.startsWith(ROOT) ? path.slice(ROOT.length) : path);

export const edit = (path: string, line: string) =>
  fileDiff(path, { oldStart: 1, lines: ["-const x = 0;", `+${line}`] });

export const binaryDiff = (path: string) =>
  `diff --git a/${path} b/${path}\nindex 1111111..2222222 100644\nBinary files a/${path} and b/${path} differ\n`;

export const emptyNewDiff = (path: string) =>
  `diff --git a/${path} b/${path}\nnew file mode 100644\nindex 0000000..e69de29\n`;

export const deletedDiff = (path: string, lines: string[]) =>
  `diff --git a/${path} b/${path}\ndeleted file mode 100644\n--- a/${path}\n+++ /dev/null\n@@ -1,${lines.length} +0,0 @@\n${added(lines).join("\n").replaceAll("+", "-")}\n`;

interface Entry {
  text: string;
  clean: boolean;
}

type Args = Record<string, unknown>;

interface Held {
  command: string;
  args: Args;
  release: () => Promise<void>;
  fail: (error: string) => Promise<void>;
}

export function viewedBackend() {
  const disk = new Map<string, Entry>();
  const marks = new Map<string, string>();
  const prMarks = new Map<string, string>();
  const prDiffs = new Map<number, string>();
  const handlers = new Map<string, Set<(event: { payload: unknown }) => void>>();
  const holding = new Set<string>();
  const failing = new Set<string>();
  const held: Held[] = [];
  let status = { staged: [] as string[], unstaged: [] as string[] };
  let revision = 0;

  const markKey = (sessionId: unknown, path: string) => `${sessionId}|${path}`;
  const prKey = (args: Args, path: string) => `${args.workspaceId}|${args.prNumber}|${path}`;

  function sessionAnswer(sessionId: unknown, requested: string) {
    const path = relative(requested);
    const marked = marks.get(markKey(sessionId, path)) ?? null;
    const entry = disk.get(path);
    const current = marked !== null && entry && !entry.clean ? digestOf(entry.text) : null;
    return { requested, path, marked, current };
  }

  function respond(command: string, args: Args): unknown {
    switch (command) {
      case "get_file_diff": {
        const entry = disk.get(relative(args.filePath as string));
        const text = entry?.text ?? "";
        return { diff_text: text, digest: digestOf(text), unchanged: entry?.clean ?? true };
      }
      case "get_commit_file_diff":
        return { diff_text: edit(relative(args.filePath as string), "const x = 1;") };
      case "get_viewed_files":
        return (args.paths as string[]).map((path) => sessionAnswer(args.sessionId, path));
      case "set_file_viewed": {
        const requested = args.filePath as string;
        const key = markKey(args.sessionId, relative(requested));
        if (typeof args.diffText === "string") marks.set(key, digestOf(args.diffText));
        else marks.delete(key);
        return sessionAnswer(args.sessionId, requested);
      }
      case "get_git_status":
        return {
          staged: status.staged.map((path) => ({ path, status: "Edit" })),
          unstaged: status.unstaged.map((path) => ({ path, status: "Edit" })),
          untracked: [],
        };
      case "get_pr_diff":
        return prDiffs.get(args.prNumber as number) ?? "";
      case "get_viewed_pr_files":
        return (args.files as { path: string; diff_text: string }[]).map((file) => {
          const marked = prMarks.get(prKey(args, file.path)) ?? null;
          const current = marked === null ? null : digestOf(file.diff_text);
          return { requested: file.path, path: file.path, marked, current };
        });
      case "set_pr_file_viewed": {
        const path = args.path as string;
        const text = args.diffText;
        if (typeof text === "string") prMarks.set(prKey(args, path), digestOf(text));
        else prMarks.delete(prKey(args, path));
        const marked = prMarks.get(prKey(args, path)) ?? null;
        const current = typeof text === "string" ? digestOf(text) : null;
        return { requested: path, path, marked, current };
      }
      default:
        return null;
    }
  }

  vi.mocked(invoke).mockReset();
  vi.mocked(invoke).mockImplementation((command: string, raw?: unknown) => {
    const args = (raw ?? {}) as Args;
    if (failing.has(command)) return Promise.reject(`${command} failed`);
    if (!holding.has(command)) return Promise.resolve(respond(command, args));
    // The answer is taken when the call starts: a held one is stale by the time it lands.
    const answer = respond(command, args);
    return new Promise((resolve, reject) => {
      held.push({
        command,
        args,
        release: () => act(async () => resolve(answer)),
        fail: (error) => act(async () => reject(error)),
      });
    });
  });
  vi.mocked(listen).mockImplementation((async (
    event: string,
    handler: (payload: { payload: unknown }) => void,
  ) => {
    const set = handlers.get(event) ?? new Set();
    handlers.set(event, set.add(handler));
    return () => set.delete(handler);
  }) as never);

  const calls = (command: string) =>
    vi
      .mocked(invoke)
      .mock.calls.filter(([name]) => name === command)
      .map(([, args]) => args as Args);

  return {
    calls,
    marks,
    prMarks,
    prDiffs,
    held,
    holding,
    failing,
    changes(files: { staged?: string[]; unstaged?: string[] }) {
      status = { staged: files.staged ?? [], unstaged: files.unstaged ?? [] };
    },
    write(path: string, text: string) {
      disk.set(path, { text, clean: false });
    },
    commit(path: string) {
      disk.set(path, { text: newFileDiff(path, ["const x = 1;"]), clean: true });
    },
    mark(path: string, text = disk.get(path)!.text, sessionId = SESSION) {
      marks.set(markKey(sessionId, path), digestOf(text));
    },
    /// What the hook pipeline does for an edit by the agent.
    async agentEdit(
      store: ReturnType<typeof createStore>,
      path: string,
      text: string,
      spelling = path,
    ) {
      disk.set(path, { text, clean: false });
      await act(async () => {
        store.set(fileMapAtom, {
          [SESSION]: [{ path: spelling, tool: "Edit", timestamp: ++revision }],
        });
        for (const handler of handlers.get("files:modified") ?? []) {
          handler({ payload: { session_id: SESSION, path: spelling, tool: "Edit" } });
        }
      });
      await settle();
    },
  };
}

export function sessionStore() {
  const store = createStore();
  store.set(activeSessionIdAtom, SESSION);
  return store;
}

export async function settle() {
  for (let i = 0; i < 6; i++) {
    await act(() => new Promise<void>((resolve) => setTimeout(resolve, 0)));
  }
}

/// Needs `vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] })` before the render.
export async function nextCheck() {
  await act(async () => {
    await vi.advanceTimersByTimeAsync(10_000);
  });
  await settle();
}

export async function pressV(init: KeyboardEventInit = {}, target: Element = document.body) {
  fireEvent.keyDown(target, { code: "KeyV", ...init });
  await settle();
}

export const viewedButton = (root: HTMLElement = document.body) =>
  within(root).queryByRole("button", { name: "Viewed" });

export function expectPressed(pressed: boolean, root?: HTMLElement) {
  const button = viewedButton(root);
  expect(button, "button Viewed").not.toBeNull();
  expect(button!.getAttribute("aria-pressed"), "aria-pressed of Viewed").toBe(String(pressed));
}

export const changedText = (root: HTMLElement = document.body) =>
  within(root).queryByText("Changed since viewed");

export type RowState = "Viewed" | "Changed since viewed" | null;

/// The mark is an element with this `aria-label`; the header button of an open diff is left out.
export function markIn(element: HTMLElement): RowState {
  for (const name of ["Changed since viewed", "Viewed"] as const) {
    const found = [...element.querySelectorAll(`[aria-label="${name}"]`)];
    if (element.getAttribute("aria-label") === name || found.length > 0) return name;
  }
  return null;
}

export function filesRow(name: string): HTMLElement {
  const label = screen
    .getAllByText(name)
    .find((el) => !el.closest("[data-diff-item], [role='tooltip']") && el.closest("button"));
  let row = label?.closest("button")?.parentElement ?? null;
  while (row && !within(row).queryByRole("button", { name: /^(Stage|Unstage)$/ })) {
    row = row.parentElement;
  }
  expect(row, `Files row of ${name}`).not.toBeNull();
  return row!;
}

export function zenTitle(count: number): HTMLElement {
  return screen.getByText(new RegExp(`Files \\(${count}\\)`)).parentElement!;
}

export function zenRow(count: number, name: string): HTMLElement {
  const sidebar = zenTitle(count).parentElement!;
  const row = within(sidebar)
    .getAllByRole("button")
    .find((button) => button.textContent?.startsWith(name));
  expect(row, `full view row of ${name}`).toBeDefined();
  return row!;
}
