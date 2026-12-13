import { describe, it, expect } from "vitest";
import { runCtlRequest } from "@/lib/ctl/runRequest";

const req = (command: string, args: Record<string, unknown> = {}) => ({ id: "r1", command, args });

describe("runCtlRequest", () => {
  it("returns a known handler's result as ok", async () => {
    const handlers = { "theme.list": async () => ({ current: "v1-dark", themes: [] }) };
    expect(await runCtlRequest(handlers, req("theme.list"))).toEqual({
      ok: true,
      result: { current: "v1-dark", themes: [] },
    });
  });

  it("passes the request args to the handler", async () => {
    const handlers = { "theme.set": (args: Record<string, unknown>) => ({ got: args.id }) };
    expect(await runCtlRequest(handlers, req("theme.set", { id: "v1-light" }))).toEqual({
      ok: true,
      result: { got: "v1-light" },
    });
  });

  it("answers frontend_error for a missing handler", async () => {
    const reply = await runCtlRequest({}, req("session.tabs"));
    expect(reply.ok).toBe(false);
    if (!reply.ok) expect(reply.error.reason).toBe("frontend_error");
  });

  it("answers frontend_error with the message when a handler throws", async () => {
    const handlers = {
      "session.close": () => {
        throw new Error("boom");
      },
    };
    const reply = await runCtlRequest(handlers, req("session.close"));
    expect(reply.ok).toBe(false);
    if (!reply.ok) {
      expect(reply.error.reason).toBe("frontend_error");
      expect(reply.error.message).toContain("boom");
    }
  });

  it("answers frontend_error when a handler rejects", async () => {
    const handlers = { "session.open": () => Promise.reject(new Error("nope")) };
    const reply = await runCtlRequest(handlers, req("session.open"));
    expect(reply.ok).toBe(false);
    if (!reply.ok) expect(reply.error.message).toContain("nope");
  });
});
