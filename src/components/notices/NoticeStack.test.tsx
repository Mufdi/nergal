// @vitest-environment happy-dom
import { act, cleanup, fireEvent, render } from "@testing-library/react";
import { createElement, type ComponentType, type ReactNode } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import {
  button,
  click,
  fire,
  loadToastApp,
  pointerPress,
  regionElement,
  settle,
  toastTitled,
  toasts,
  titleOf,
  unmountToasts,
  type ToastApp,
} from "@/test/toastHarness";

vi.mock("@/lib/tauri", () => ({
  invoke: vi.fn(async () => []),
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));
vi.mock("@/components/terminal/terminalService", () => ({ focusActive: () => {} }));

type Corners = { notice_corner?: string; notice_corner_browser?: string };

let app: ToastApp;

beforeEach(async () => {
  vi.useFakeTimers();
  app = await loadToastApp();
});

afterEach(async () => {
  // Before the harness empties the body, or React removes portal nodes that are already gone.
  cleanup();
  await unmountToasts();
  vi.useRealTimers();
});

async function mountStack() {
  const { NoticeStack } = await import("@/components/notices/NoticeStack");
  const { Provider } = await import("jotai");
  const { configAtom } = await import("@/stores/config");
  const { browserChildVisibleAtom } = await import("@/stores/browser");
  const { worktreeRequestsAtom } = await import("@/stores/worktreeGate");
  const store = app.store;

  const put = async (atom: unknown, value: unknown) => {
    await act(async () => void store.set(atom, value));
    await settle();
  };
  const corners = (values: Corners) =>
    put(configAtom, { ...store.get<object>(configAtom), ...values });

  render(createElement(Provider, { store: store as never }, createElement(NoticeStack)));
  await settle();

  return {
    corners,
    pages: (count: number) => put(browserChildVisibleAtom, count),
    request: () =>
      put(worktreeRequestsAtom, [
        {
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
        },
      ]),
  };
}

const persistent = (message: string) => app.raise({ message, type: "info", duration: null });

function card(): HTMLElement {
  const found = document.querySelector<HTMLElement>('[data-focus-zone="worktree-gate"]');
  expect(found, "no request card").not.toBeNull();
  return found as HTMLElement;
}

const classes = (element: Element) => Array.from(element.classList);

/// The element pinned to a window corner that holds the toast region.
function stack(): HTMLElement {
  for (let el: HTMLElement | null = regionElement(); el && el !== document.body; el = el.parentElement) {
    if (classes(el).some((name) => /^(left|right)-/.test(name))) return el;
  }
  throw new Error("the toast region is not pinned to a side");
}

/// The corner of the stack. A vertical offset that breaks the 44 px top or 12 px bottom gap is
/// reported as written, so it never reads as a corner.
function corner(element: HTMLElement = stack()): string {
  const vertical = classes(element)
    .filter((name) => /^(top|bottom)-/.test(name))
    .map((name) => {
      const [edge, steps] = name.split("-");
      const px = Number(steps) * 4;
      return (edge === "top" ? px >= 44 : px === 12) ? edge : name;
    });
  const horizontal = classes(element)
    .filter((name) => /^(left|right)-/.test(name))
    .map((name) => name.split("-")[0]);
  return `${vertical.join("+")}-${horizontal.join("+")}`;
}

/// The child of the stack that holds `element`.
function itemOf(element: HTMLElement): HTMLElement {
  const parent = stack();
  let item = element;
  while (item.parentElement && item.parentElement !== parent) item = item.parentElement;
  expect(item.parentElement, "not inside the toast stack").toBe(parent);
  return item;
}

/// What is seen from the top of the window down.
function topToBottom(): string[] {
  const parent = stack();
  const direction = classes(parent).filter((name) => name === "flex-col" || name === "flex-col-reverse");
  expect(direction, "the stack is not one column").toHaveLength(1);
  const items = [
    { name: "toasts", item: itemOf(regionElement()) },
    { name: "card", item: itemOf(card()) },
  ].sort((a, b) => Array.from(parent.children).indexOf(a.item) - Array.from(parent.children).indexOf(b.item));
  const names = items.map((entry) => entry.name);
  return direction[0] === "flex-col" ? names : names.reverse();
}

/// Height limit in pixels of a `max-h-[calc(100vh-…)]` class in a window of the given height.
function heightLimit(element: HTMLElement, windowHeight: number): number | null {
  for (const name of classes(element)) {
    const match = /^max-h-\[calc\(100d?vh-([\d.]+)(rem|px)\)\]$/.exec(name);
    if (match) return windowHeight - Number(match[1]) * (match[2] === "rem" ? 16 : 1);
  }
  return null;
}

describe("notice stack", () => {
  it("A chosen corner moves toasts and the card", async () => {
    const window_ = await mountStack();
    await window_.corners({ notice_corner: "top-left" });
    await persistent("Copied");
    await window_.request();

    expect(corner()).toBe("top-left");
    expect(stack().contains(toastTitled("Copied"))).toBe(true);
    expect(stack().contains(card())).toBe(true);
  });

  it("The browser corner applies while a page is visible", async () => {
    const window_ = await mountStack();
    await window_.corners({ notice_corner: "top-right", notice_corner_browser: "top-left" });
    await persistent("Copied");
    const seen: string[] = [];

    for (const pages of [0, 1, 0]) {
      await window_.pages(pages);
      seen.push(corner());
    }

    expect(seen).toEqual(["top-right", "top-left", "top-right"]);
  });

  it("An unknown corner value falls back to the default", async () => {
    const window_ = await mountStack();
    await window_.corners({ notice_corner: "middle", notice_corner_browser: "" });
    await persistent("Copied");
    const seen: string[] = [];

    for (const pages of [0, 1]) {
      await window_.pages(pages);
      seen.push(corner());
    }

    expect(seen).toEqual(["bottom-right", "bottom-left"]);
  });

  it("Worktree and resume requests stay visible beside the dock", async () => {
    const window_ = await mountStack();
    await window_.request();
    const seen: string[] = [];

    for (const pages of [1, 0]) {
      await window_.pages(pages);
      seen.push(corner());
      expect(stack().contains(card())).toBe(true);
    }

    expect(seen).toEqual(["bottom-left", "bottom-right"]);
  });

  it("The card sits at the edge and the toasts beside it", async () => {
    const window_ = await mountStack();
    await persistent("Copied");
    await window_.request();
    const seen: Array<[string, string[]]> = [];

    for (const notice_corner of ["bottom-right", "top-right"]) {
      await window_.corners({ notice_corner });
      seen.push([corner(), topToBottom()]);
      for (const inner of [regionElement(), card()]) {
        for (let el: HTMLElement | null = inner; el && el !== stack(); el = el.parentElement) {
          expect(classes(el)).not.toContain("fixed");
          expect(classes(el)).not.toContain("absolute");
        }
      }
    }

    expect(seen).toEqual([
      ["bottom-right", ["toasts", "card"]],
      ["top-right", ["card", "toasts"]],
    ]);
  });

  it("A full stack stays inside the window", async () => {
    const window_ = await mountStack();
    await window_.request();
    for (const message of ["T1", "T2", "T3", "T4", "T5"]) await persistent(message);

    for (const notice_corner of ["bottom-right", "top-right"]) {
      await window_.corners({ notice_corner });
      expect(corner()).toBe(notice_corner);

      const limit = heightLimit(stack(), 600);
      expect(limit, `no height limit on the stack: ${stack().className}`).not.toBeNull();
      expect(limit).toBeLessThanOrEqual(544);
      expect(classes(stack())).not.toContain("overflow-y-auto");

      expect(classes(itemOf(card()))).toContain("shrink-0");

      const toastsItem = itemOf(regionElement());
      expect(classes(toastsItem)).toContain("min-h-0");
      expect(classes(toastsItem).filter((name) => /^(shrink-0|grow|flex-1|max-h-.*)$/.test(name))).toEqual([]);

      const scroller = toasts()[0].parentElement as HTMLElement;
      expect(classes(scroller)).toEqual(expect.arrayContaining(["min-h-0", "overflow-y-auto", "flex-col-reverse"]));
      expect(toasts()).toHaveLength(5);
      expect(titleOf(toasts()[0])).toBe("T5");
    }
  });

  it("A change of corner keeps toasts and the card draft", async () => {
    const window_ = await mountStack();
    await window_.corners({ notice_corner: "bottom-right" });
    await persistent("Copied");
    await window_.request();
    const edit = Array.from(card().querySelectorAll("button")).find((el) => el.textContent?.trim().startsWith("Edit"));
    await click(edit as HTMLButtonElement);
    const prompt = card().querySelector<HTMLTextAreaElement>('textarea[aria-label="Edit prompt"]');
    await act(async () => void fireEvent.change(prompt as HTMLTextAreaElement, { target: { value: "abc" } }));
    const toast = toastTitled("Copied");

    await window_.corners({ notice_corner: "top-left" });

    expect(corner()).toBe("top-left");
    expect(toasts()).toEqual([toast]);
    expect(card().querySelector('textarea[aria-label="Edit prompt"]')).toBe(prompt);
    expect(prompt?.value).toBe("abc");
  });
});

/// The highest `z-` class on the element or one of its wrappers.
function level(element: HTMLElement): number {
  let highest = 0;
  for (let el: HTMLElement | null = element; el && el !== document.body; el = el.parentElement) {
    for (const name of classes(el)) {
      const match = /^z-\[?(\d+)\]?$/.exec(name);
      if (match) highest = Math.max(highest, Number(match[1]));
    }
  }
  return highest;
}

async function pressAndClick(target: HTMLElement): Promise<MouseEvent> {
  const down = await pointerPress(target);
  await fire(target, new PointerEvent("pointerup", { bubbles: true, cancelable: true, pointerType: "mouse" }));
  await fire(target, new MouseEvent("mouseup", { bubbles: true, cancelable: true }));
  await click(target);
  return down;
}

describe("toasts above dialogs", () => {
  it("A click on a toast keeps the dialog open", async () => {
    const dialogModule = await import("@/components/ui/dialog");
    const Dialog = dialogModule.Dialog as ComponentType<{
      open: boolean;
      onOpenChange: (open: boolean) => void;
      children?: ReactNode;
    }>;
    const onOpenChange = vi.fn();
    const onUndo = vi.fn();
    await app.show();
    render(
      createElement(
        Dialog,
        { open: true, onOpenChange },
        createElement(dialogModule.DialogContent, null, createElement("input", { "aria-label": "Name" })),
      ),
    );
    await settle();
    const field = document.querySelector<HTMLInputElement>('input[aria-label="Name"]') as HTMLInputElement;
    await act(async () => field.focus());
    await app.raise({ message: "Session closed", type: "info", action: { label: "Undo", onClick: onUndo } });
    const dialog = document.querySelector<HTMLElement>('[data-slot="dialog-content"]') as HTMLElement;
    const backdrop = document.querySelector<HTMLElement>('[data-slot="dialog-overlay"]') as HTMLElement;

    expect(level(regionElement())).toBeGreaterThan(Math.max(level(dialog), level(backdrop)));

    const title = document.getElementById(toastTitled("Session closed").getAttribute("aria-labelledby") as string);
    const downOnTitle = await pressAndClick(title as HTMLElement);
    const downOnUndo = await pressAndClick(button(toastTitled("Session closed"), "Undo"));

    expect(downOnTitle.defaultPrevented).toBe(true);
    expect(downOnUndo.defaultPrevented).toBe(true);
    expect(onOpenChange).not.toHaveBeenCalled();
    expect(document.activeElement).toBe(field);
    expect(onUndo).toHaveBeenCalledTimes(1);

    // Control: the dialog does see an outside press, so the two above were not simply ignored.
    await pressAndClick(backdrop);
    expect(onOpenChange).toHaveBeenCalledWith(false, expect.anything());
  });
});
