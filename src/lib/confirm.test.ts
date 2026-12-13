import { describe, it, expect } from "vitest";
import { confirm, resolveConfirm, getActiveConfirm, enterKeyConfirms } from "@/lib/confirm";

describe("enterKeyConfirms (D5 anti-stray-Enter)", () => {
  it("defaults to true when enterConfirms is unset — every existing caller is unaffected", () => {
    expect(enterKeyConfirms({ title: "t" })).toBe(true);
  });

  it("is true when enterConfirms is explicitly true", () => {
    expect(enterKeyConfirms({ title: "t", enterConfirms: true })).toBe(true);
  });

  it("is false when enterConfirms is explicitly false (the deep-link variant)", () => {
    expect(enterKeyConfirms({ title: "t", enterConfirms: false })).toBe(false);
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
