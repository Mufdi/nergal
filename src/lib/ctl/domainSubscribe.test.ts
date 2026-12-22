import { beforeEach, describe, expect, it, vi } from "vitest";

const handlers = vi.hoisted(() => ({}) as Record<string, (payload: unknown) => void>);

vi.mock("@/lib/tauri", () => ({
  subscribe: vi.fn((name: string, cb: (payload: unknown) => void) => {
    handlers[name] = cb;
    return () => {};
  }),
}));

import { onCtlDomainChanged } from "@/lib/ctl/domainSubscribe";

describe("onCtlDomainChanged", () => {
  const handler = vi.fn();

  beforeEach(() => {
    handler.mockReset();
    onCtlDomainChanged("git", "S1", handler);
  });

  it("fires for the domain and session it was asked for", () => {
    handlers["ctl:domain-changed"]({ domain: "git", session_id: "S1" });

    expect(handler).toHaveBeenCalledTimes(1);
  });

  it("ignores another session and another domain", () => {
    handlers["ctl:domain-changed"]({ domain: "git", session_id: "S2" });
    handlers["ctl:domain-changed"]({ domain: "tasks", session_id: "S1" });
    handlers["ctl:domain-changed"]({ domain: "git" });

    expect(handler).not.toHaveBeenCalled();
  });
});
