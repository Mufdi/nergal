import { beforeEach, describe, expect, it, vi } from "vitest";

const invokeMock = vi.hoisted(() => vi.fn());
const listeners = vi.hoisted(() => ({ byEvent: {} as Record<string, ((payload: string) => void)[]> }));

vi.mock("@/lib/tauri", () => ({
  invoke: invokeMock,
  listen: (event: string, cb: (payload: string) => void) => {
    (listeners.byEvent[event] ??= []).push(cb);
    return Promise.resolve(() => {});
  },
  generateId: (prefix = "id") => `${prefix}-test`,
}));
vi.mock("@/components/terminal/terminalService", () => ({
  dropShellEntry: vi.fn(),
  destroy: vi.fn(),
}));

import { appStore } from "./jotaiStore";
import { quakeShellsAtom } from "./quake";

beforeEach(() => {
  invokeMock.mockReset();
  invokeMock.mockResolvedValue(undefined);
});

describe("quake and a shell pane exit", () => {
  it("ignores shell:exited for a free:: id", () => {
    for (const cb of listeners.byEvent["shell:exited"] ?? []) cb("free::x1");

    const commands = invokeMock.mock.calls.map(([cmd]) => cmd);
    expect(commands).not.toContain("kill_aux_shell");
    expect(commands).not.toContain("update_session_env_shells");
    expect(Object.keys(appStore.get(quakeShellsAtom))).not.toContain("free");
  });

  it("still retires a quake shell on exit", () => {
    for (const cb of listeners.byEvent["shell:exited"] ?? []) cb("s1::shell-1");

    expect(invokeMock).toHaveBeenCalledWith("kill_aux_shell", { sessionId: "s1", shellId: "shell-1" });
  });
});
