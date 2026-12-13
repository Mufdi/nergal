import { describe, it, expect, vi } from "vitest";

vi.mock("@/lib/tauri", () => ({ invoke: vi.fn() }));
vi.mock("sileo", () => ({ sileo: { action: vi.fn(), dismiss: vi.fn(), error: vi.fn(), success: vi.fn(), info: vi.fn() } }));

import commands from "@/lib/ctl/frontend-commands.json";
import { ctlHandlers } from "@/lib/ctl/handlers";

describe("ctl frontend handlers", () => {
  it("lists the six frontend commands", () => {
    expect([...commands].sort()).toEqual(
      ["session.activate-new", "session.close", "session.open", "session.tabs", "theme.list", "theme.set"].sort(),
    );
  });

  it("has a handler for every name in frontend-commands.json", () => {
    for (const name of commands) {
      expect(typeof ctlHandlers[name], `handler for ${name}`).toBe("function");
    }
  });

  it("has no handler outside frontend-commands.json", () => {
    for (const name of Object.keys(ctlHandlers)) {
      expect(commands, `unnamed handler ${name}`).toContain(name);
    }
  });
});
