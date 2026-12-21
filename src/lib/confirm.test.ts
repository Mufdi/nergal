import { describe, it, expect } from "vitest";
import { confirm, resolveConfirm, getActiveConfirm, confirmKeyAction } from "@/lib/confirm";

describe("confirmKeyAction (Enter inside the dialog)", () => {
  it("default opts: Enter confirms when unlocked and does nothing while locked", () => {
    expect(confirmKeyAction({ title: "t" }, false, false)).toBe("confirm");
    expect(confirmKeyAction({ title: "t" }, false, true)).toBe("none");
  });

  it("enterConfirms true behaves like the default", () => {
    const opts = { title: "t", enterConfirms: true };
    expect(confirmKeyAction(opts, false, false)).toBe("confirm");
    expect(confirmKeyAction(opts, false, true)).toBe("none");
  });

  it("enterConfirms false: Enter cancels, locked or not (the deep-link variant)", () => {
    const opts = { title: "t", enterConfirms: false };
    expect(confirmKeyAction(opts, false, false)).toBe("cancel");
    expect(confirmKeyAction(opts, false, true)).toBe("cancel");
  });

  it("Ctrl+Enter confirms with any options when unlocked and does nothing when locked", () => {
    for (const enterConfirms of [undefined, true, false]) {
      const opts = { title: "t", enterConfirms };
      expect(confirmKeyAction(opts, true, false)).toBe("confirm");
      expect(confirmKeyAction(opts, true, true)).toBe("none");
    }
  });

  it("Ctrl+Enter allows and Enter alone does not", () => {
    const opts = { title: "t", enterConfirms: false, confirmDelayMs: 700 };
    expect(confirmKeyAction(opts, false, false)).toBe("cancel");
    expect(confirmKeyAction(opts, true, false)).toBe("confirm");
  });

  it("Ctrl+Enter does nothing while Allow is locked", () => {
    const opts = { title: "t", enterConfirms: false, confirmDelayMs: 700 };
    expect(confirmKeyAction(opts, true, true)).toBe("none");
    expect(confirmKeyAction(opts, false, true)).toBe("cancel");
  });

  it("Ctrl+Enter confirms the external dialog", () => {
    const opts = { title: "t", enterConfirms: false };
    expect(confirmKeyAction(opts, true, false)).toBe("confirm");
    expect(confirmKeyAction(opts, false, false)).toBe("cancel");
  });
});

describe("confirm() queue", () => {
  it("queues a second confirm behind a pending one instead of coalescing", async () => {
    const first = confirm({ title: "first" });
    const second = confirm({ title: "second" });

    // Only the first is active; the second must not bypass or replace it.
    expect(getActiveConfirm()?.opts.title).toBe("first");

    resolveConfirm(true);
    expect(await first).toBe(true);

    // Resolving the first advances the queue to the second, unmodified.
    expect(getActiveConfirm()?.opts.title).toBe("second");

    resolveConfirm(false);
    expect(await second).toBe(false);
    expect(getActiveConfirm()).toBeNull();
  });
});

describe("confirm() abort signal", () => {
  it("aborting a queued confirm removes it and resolves false without touching the active one", async () => {
    const first = confirm({ title: "first" });
    const controller = new AbortController();
    const queued = confirm({ title: "queued", signal: controller.signal });
    const third = confirm({ title: "third" });

    controller.abort();
    expect(await queued).toBe(false);
    expect(getActiveConfirm()?.opts.title).toBe("first");

    resolveConfirm(true);
    expect(await first).toBe(true);
    expect(getActiveConfirm()?.opts.title).toBe("third");

    resolveConfirm(true);
    expect(await third).toBe(true);
    expect(getActiveConfirm()).toBeNull();
  });

  it("aborting the active confirm resolves false and shows the next one", async () => {
    const controller = new AbortController();
    const active = confirm({ title: "active", signal: controller.signal });
    const next = confirm({ title: "next" });

    controller.abort();
    expect(await active).toBe(false);
    expect(getActiveConfirm()?.opts.title).toBe("next");

    resolveConfirm(true);
    expect(await next).toBe(true);
    expect(getActiveConfirm()).toBeNull();
  });
});
