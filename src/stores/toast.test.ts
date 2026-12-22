import { beforeEach, describe, expect, it, vi } from "vitest";

const { calls } = vi.hoisted(() => ({
  calls: [] as Array<{ kind: string; opts: { id?: string; title: string; styles?: { title?: string } } }>,
}));

vi.mock("sileo", () => {
  const record = (kind: string) => (opts: { id?: string; title: string; styles?: { title?: string } }) => {
    calls.push({ kind, opts });
    return opts.id ?? "sileo-default";
  };
  return {
    sileo: {
      action: record("action"),
      success: record("success"),
      error: record("error"),
      info: record("info"),
      dismiss: vi.fn(),
    },
  };
});

import { appStore } from "./jotaiStore";
import { toastsAtom } from "./toast";

beforeEach(() => {
  calls.length = 0;
});

describe("toastsAtom", () => {
  it("passes the toast id to sileo so a toast with its own id keeps its own slot", () => {
    appStore.set(toastsAtom, { id: "agent-activity", message: "Agent: theme.set", type: "info", action: { label: "View", onClick: () => {} } });
    appStore.set(toastsAtom, { id: "agent-activity", message: "Agent: x", type: "info", skipHistory: true });

    expect(calls.map((c) => [c.kind, c.opts.id])).toEqual([
      ["action", "agent-activity"],
      ["info", "agent-activity"],
    ]);
  });

  it("leaves the id unset for a toast that does not name one", () => {
    appStore.set(toastsAtom, { message: "Saved", type: "success", skipHistory: true });

    expect(calls[0].opts.id).toBeUndefined();
  });

  it("keeps a literal title out of the title-case style sileo gives every title", () => {
    appStore.set(toastsAtom, { message: "Agent: agent-control.set", type: "info", literalTitle: true, skipHistory: true });
    appStore.set(toastsAtom, { message: "Saved", type: "success", skipHistory: true });

    expect(calls[0].opts.styles?.title).toBe("normal-case!");
    expect(calls[1].opts.styles).toBeUndefined();
  });
});
