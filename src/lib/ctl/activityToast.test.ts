import { describe, it, expect } from "vitest";
import { shouldToast, type CtlToastEvent } from "@/lib/ctl/activityToast";

const activity = (over: Partial<Extract<CtlToastEvent, { type: "activity" }>> = {}): CtlToastEvent => ({
  type: "activity",
  outcome: "ok",
  read_only: false,
  caller_label: "api-fix",
  ...over,
});

describe("shouldToast", () => {
  it("toasts an ok mutating call", () => {
    expect(shouldToast(activity(), {}, 1000).toast).toBe(true);
  });

  it("Read-only call does not toast", () => {
    expect(shouldToast(activity({ read_only: true }), {}, 1000).toast).toBe(false);
  });

  it("Refused calls are rate limited", () => {
    const refused = activity({ outcome: "refused", caller_label: "external: zsh (pid 4242)" });
    const first = shouldToast(refused, {}, 0);
    const second = shouldToast(refused, first.lastRefusedToastAt, 5_000);
    const third = shouldToast(refused, second.lastRefusedToastAt, 9_000);
    expect([first.toast, second.toast, third.toast]).toEqual([true, false, false]);
  });

  it("a refused call from another caller label still toasts", () => {
    const first = shouldToast(activity({ outcome: "refused", caller_label: "a" }), {}, 0);
    const other = shouldToast(activity({ outcome: "refused", caller_label: "b" }), first.lastRefusedToastAt, 1_000);
    expect(other.toast).toBe(true);
  });

  it("toasts a refused call again once 30 seconds passed", () => {
    const refused = activity({ outcome: "refused" });
    const first = shouldToast(refused, {}, 0);
    expect(shouldToast(refused, first.lastRefusedToastAt, 30_000).toast).toBe(true);
  });

  it("a switch change always toasts", () => {
    const first = shouldToast({ type: "switch-changed" }, {}, 0);
    const second = shouldToast({ type: "switch-changed" }, first.lastRefusedToastAt, 1);
    expect([first.toast, second.toast]).toEqual([true, true]);
  });

  it("No toast: a browser-sourced entry never toasts, even when mutating", () => {
    expect(shouldToast(activity({ source: "browser" }), {}, 1000).toast).toBe(false);
  });
});
