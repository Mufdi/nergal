// @vitest-environment happy-dom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import {
  advance,
  button,
  buttonNames,
  click,
  CLOSE,
  descriptionOf,
  loadToastApp,
  titles,
  toastTitled,
  toasts,
  unmountToasts,
  type ToastApp,
} from "@/test/toastHarness";

vi.mock("@/lib/tauri", () => ({ invoke: vi.fn(), listen: () => Promise.resolve(() => {}) }));

let app: ToastApp;

beforeEach(async () => {
  vi.useFakeTimers();
  app = await loadToastApp();
});

afterEach(async () => {
  await unmountToasts();
  vi.useRealTimers();
});

describe("toast facade", () => {
  it("The same id replaces the toast in place", async () => {
    await app.show();
    await app.raise({
      id: "x",
      message: "First",
      description: "d1",
      type: "info",
      duration: null,
      action: { label: "Undo", onClick: () => {} },
    });

    await app.raise({ id: "x", message: "Second", type: "info" });

    expect(titles()).toEqual(["Second"]);
    expect(descriptionOf(toasts()[0])).toBeNull();
    expect(toasts()[0].textContent).not.toContain("d1");
    expect(buttonNames(toasts()[0])).toEqual([CLOSE]);
    await advance(6100);
    expect(titles()).toEqual([]);
  });

  it("Dismissing by id closes only that toast", async () => {
    await app.show();
    await app.raise({ id: "a", message: "A", type: "info" });
    await app.raise({ id: "b", message: "B", type: "info" });

    await app.dismiss("a");
    await advance(100);

    expect(titles()).toEqual(["B"]);
  });

  it("A toast raised before the region exists still shows", async () => {
    await app.raise({ message: "Early", type: "info" });

    await app.show();

    expect(titles()).toEqual(["Early"]);
  });

  it("runs onClose once for a close button or app dismiss, never for the action or a replacement", async () => {
    await app.show();
    const closed: string[] = [];
    const onClose = (name: string) => () => closed.push(name);
    const action = { label: "Go", onClick: () => {} };
    const until = { type: "info" as const, duration: null };
    await app.raise({ ...until, id: "button", message: "Button", onClose: onClose("button") });
    await app.raise({ ...until, id: "dismissed", message: "Dismissed", onClose: onClose("dismissed") });
    await app.raise({ ...until, id: "action", message: "Action", action, onClose: onClose("action") });
    await app.raise({ ...until, id: "replaced", message: "Old", onClose: onClose("replaced") });

    await click(button(toastTitled("Button"), CLOSE));
    await app.dismiss("dismissed");
    await app.dismiss("dismissed");
    await click(button(toastTitled("Action"), "Go"));
    await app.raise({ ...until, id: "replaced", message: "New" });

    expect(closed).toEqual(["button", "dismissed"]);
  });

  it("adds one history entry for a toast, and none for one that opts out", async () => {
    const path = "./notifications.ts";
    const { notificationHistoryAtom } = (await import(/* @vite-ignore */ path)) as {
      notificationHistoryAtom: unknown;
    };
    await app.show();

    await app.raise({ message: "Branch kept", description: "topic", type: "info" });
    await app.raise({ message: "Copied", type: "success", skipHistory: true });

    const history = app.store.get<{ message: string; description?: string }[]>(notificationHistoryAtom);
    expect(history.map((entry) => [entry.message, entry.description])).toEqual([["Branch kept", "topic"]]);
  });
});
