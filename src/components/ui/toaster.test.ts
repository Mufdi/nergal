// @vitest-environment happy-dom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { OVERLAY_SELECTORS } from "@/lib/browser/overlayBlock";
import { toasterPosition } from "@/lib/browser/toasterPosition";
import { hasOpenDialog } from "@/lib/dialogOpen";
import {
  advance,
  button,
  buttonNames,
  click,
  CLOSE,
  descriptionOf,
  fireOnWindow,
  hover,
  loadToastApp,
  regionElement,
  titles,
  toastTitled,
  toasts,
  unhover,
  unmountToasts,
  type ToastApp,
} from "@/test/toastHarness";

vi.mock("@/lib/tauri", () => ({ invoke: vi.fn(), listen: () => Promise.resolve(() => {}) }));

let app: ToastApp;

beforeEach(async () => {
  vi.useFakeTimers();
  app = await loadToastApp();
  await app.show();
});

afterEach(async () => {
  await unmountToasts();
  vi.useRealTimers();
});

const about = (onClick: () => void) => ({
  message: "Update available",
  description: "Nergal v9.9.9 is out.",
  type: "info" as const,
  action: { label: "Open About", onClick },
});

const hiddenFromAssistiveTechnology = (element: Element) => element.closest('[aria-hidden="true"]') !== null;

/// Which horizontal edge the region or one of its wrappers is pinned to.
function side(): string {
  const edges = new Set<string>();
  for (let el: HTMLElement | null = regionElement(); el && el !== document.body; el = el.parentElement) {
    for (const edge of ["left", "right"] as const) {
      const pinned = Array.from(el.classList).some((name) => name.startsWith(`${edge}-`)) || el.style[edge] !== "";
      if (pinned) edges.add(edge);
    }
  }
  return Array.from(edges).join("+");
}

describe("toast region", () => {
  it("A toast shows title, description, action and close button", async () => {
    await app.raise(about(() => {}));

    const toast = toastTitled("Update available");
    expect(descriptionOf(toast)).toBe("Nergal v9.9.9 is out.");
    expect(buttonNames(toast)).toEqual(["Open About", CLOSE]);
    expect(Array.from(toast.querySelectorAll("button")).filter(hiddenFromAssistiveTechnology)).toEqual([]);
  });

  it("A title is shown as written", async () => {
    await app.raise({ message: "git init failed", type: "error" });
    await app.raise({ message: "agent-control.set", type: "info" });

    expect([...titles()].sort()).toEqual(["agent-control.set", "git init failed"]);
    expect(regionElement().querySelector('[class~="capitalize"], [class~="uppercase"]')).toBeNull();
  });

  it("The action button acts once and closes", async () => {
    const onClick = vi.fn();
    await app.raise(about(onClick));

    await click(button(toastTitled("Update available"), "Open About"));
    await advance(100);

    expect(onClick).toHaveBeenCalledTimes(1);
    expect(toasts()).toEqual([]);
  });

  it("The close button closes without the action", async () => {
    const onClick = vi.fn();
    await app.raise(about(onClick));

    await click(button(toastTitled("Update available"), CLOSE));
    await advance(100);

    expect(onClick).not.toHaveBeenCalled();
    expect(toasts()).toEqual([]);
  });

  it("A toast without a duration closes after 6 seconds", async () => {
    await app.raise({ message: "Copied", type: "success" });

    await advance(5999);
    expect(titles()).toEqual(["Copied"]);
    await advance(1);
    expect(titles()).toEqual([]);
  });

  it("An until-closed toast stays", async () => {
    await app.raise({ message: "Unsaved text recovered", type: "info", duration: null });

    await advance(600_000);

    expect(titles()).toEqual(["Unsaved text recovered"]);
  });

  it("Pointer over the region pauses the countdown", async () => {
    await app.raise({ message: "Copied", type: "success" });
    await advance(5000);
    await hover(toastTitled("Copied"));

    await advance(10_000);
    expect(titles()).toEqual(["Copied"]);
    await unhover(toastTitled("Copied"));
    await advance(999);
    expect(titles()).toEqual(["Copied"]);
    await advance(1);
    expect(titles()).toEqual([]);
  });

  it("An unfocused window pauses the countdown", async () => {
    await app.raise({ message: "Copied", type: "success" });
    await advance(1000);
    await fireOnWindow("blur");

    await advance(60_000);
    expect(titles()).toEqual(["Copied"]);
    await fireOnWindow("focus");
    await advance(4999);
    expect(titles()).toEqual(["Copied"]);
    await advance(1);
    expect(titles()).toEqual([]);
  });

  it("A burst keeps the newest three", async () => {
    for (const message of ["T1", "T2", "T3", "T4", "T5"]) await app.raise({ message, type: "info" });
    await advance(100);

    expect([...titles()].sort()).toEqual(["T3", "T4", "T5"]);
  });

  it("Toasts that need the user are never pushed out", async () => {
    const onClick = vi.fn();
    await app.raise({ message: "A", type: "info", action: { label: "Go", onClick } });
    await app.raise({ message: "P", type: "info", duration: null });
    for (const message of ["T1", "T2", "T3", "T4", "T5"]) await app.raise({ message, type: "info" });
    await advance(100);

    expect([...titles()].sort()).toEqual(["A", "P", "T3", "T4", "T5"]);
    expect(toastTitled("A").closest("[inert]")).toBeNull();
    await click(button(toastTitled("A"), "Go"));
    expect(onClick).toHaveBeenCalledTimes(1);
  });

  it("The region moves left while a page is visible", async () => {
    await app.raise({ message: "Copied", type: "success", duration: null });
    const toast = toastTitled("Copied");
    const sides: string[] = [];

    for (const pages of [0, 1, 0]) {
      await app.show(toasterPosition(pages));
      sides.push(side());
    }

    expect(sides).toEqual(["right", "left", "right"]);
    expect(toasts()).toEqual([toast]);
  });

  it("A toast is not a dialog", async () => {
    await app.raise(about(() => {}));

    expect(toastTitled("Update available").getAttribute("role")).toBe("group");
    expect(toasts()[0].hasAttribute("aria-modal")).toBe(false);
    expect(hasOpenDialog()).toBe(false);
    expect(document.querySelectorAll(OVERLAY_SELECTORS.join(","))).toHaveLength(0);
  });
});
