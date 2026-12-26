// @vitest-environment happy-dom
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { Provider } from "jotai";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const invokeMock = vi.hoisted(() => vi.fn());
vi.mock("@/lib/tauri", () => ({
  invoke: invokeMock,
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));
vi.mock("@/stores/toast", () => import("@/test/fakeToast"));
vi.mock("@/components/terminal/terminalService", () => ({ focusActive: vi.fn() }));

import { appStore } from "@/stores/jotaiStore";
import { worktreeRequestsAtom, type WorktreeRequestView } from "@/stores/worktreeGate";
import { WorktreeGate } from "./WorktreeGate";

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true });

function request(id: string): WorktreeRequestView {
  return {
    id,
    kind: { type: "create" },
    requesting_session: "s1",
    workspace_id: "w1",
    repo_path: "/repo",
    branch_name: null,
    prompt: `prompt of ${id}`,
    agent: null,
    permission_preset: null,
    startup_command: null,
    allow_skip_in_cycle: false,
    created_at: 0,
    timeout_secs: 60,
    resources: { worktree_count: 0, free_disk_bytes: 0, soft_cap: 10, over_soft_cap: false },
  };
}

let root: Root;
let host: HTMLElement;
let pending: Map<string, () => void>;
let queue: WorktreeRequestView[];

beforeEach(async () => {
  pending = new Map();
  queue = [request("a"), request("b")];
  invokeMock.mockImplementation((command: string, args?: { requestId: string }) => {
    if (command === "list_worktree_requests") return Promise.resolve(queue);
    if (command === "approve_worktree_request" && args) {
      return new Promise((_, reject) => {
        pending.set(args.requestId, () => {
          queue = queue.filter((r) => r.id !== args.requestId);
          reject(new Error("refused"));
        });
      });
    }
    return Promise.resolve([]);
  });
  appStore.set(worktreeRequestsAtom, queue);
  host = document.body.appendChild(document.createElement("div"));
  root = createRoot(host);
  await act(async () =>
    root.render(createElement(Provider, { store: appStore }, createElement(WorktreeGate))),
  );
});

afterEach(async () => {
  await act(async () => root.unmount());
  host.remove();
  appStore.set(worktreeRequestsAtom, []);
});

const row = (id: string) => host.querySelector<HTMLElement>(`[data-request-id="${id}"]`)!;

function button(id: string, label: RegExp) {
  const found = [...row(id).querySelectorAll("button")].find((b) =>
    label.test(`${b.textContent} ${b.getAttribute("aria-label") ?? ""}`),
  );
  expect(found, `button ${label} of request ${id}`).toBeDefined();
  return found!;
}

const click = (element: HTMLElement) => act(async () => element.click());

describe("worktree gate while an approval builds", () => {
  it("Approving one request keeps the edit of another", async () => {
    await click(button("a", /approve/i));
    await click(button("b", /edit/i));
    expect(row("b").querySelector("textarea")).not.toBeNull();

    await act(async () => pending.get("a")!());

    expect(row("b").querySelector("textarea")?.value).toBe("prompt of b");
  });

  it("Each approval keeps its own request busy", async () => {
    await click(button("a", /approve/i));
    await click(button("b", /approve/i));
    expect(button("a", /approve/i).disabled).toBe(true);

    await act(async () => pending.get("a")!());

    expect(button("b", /approve/i).disabled).toBe(true);
  });
});
