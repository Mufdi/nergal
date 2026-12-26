import { beforeEach, describe, expect, it, vi } from "vitest";

const invokeMock = vi.hoisted(() => vi.fn());
const listeners = vi.hoisted(() => ({ byEvent: {} as Record<string, ((payload: string) => void)[]> }));

vi.mock("@/lib/tauri", () => ({
  invoke: invokeMock,
  listen: (event: string, cb: (payload: string) => void) => {
    (listeners.byEvent[event] ??= []).push(cb);
    return Promise.resolve(() => {});
  },
  generateId: (prefix = "id") => `${prefix}-100-1`,
}));
vi.mock("@/components/terminal/terminalService", () => ({
  dropShellEntry: vi.fn(),
  destroy: vi.fn(),
}));

import { appStore } from "./jotaiStore";
import { addAdHocShell, quakeShellsAtom, spawnEnvShells } from "./quake";

// A variable, not a literal argument, so the extra key type-checks before the type has it.
function savedTabs(...tabs: [label: string, shellId: string][]) {
  return tabs.map(([label, shell_id]) => ({ label, command: "", cwd: null, shell_id }));
}

const tabIds = (sessionId: string) => appStore.get(quakeShellsAtom)[sessionId]?.map((sh) => sh.shellId);
const callsOf = (command: string) => invokeMock.mock.calls.filter(([cmd]) => cmd === command);

function emitExit(termId: string) {
  for (const cb of listeners.byEvent["shell:exited"] ?? []) cb(termId);
}

beforeEach(() => {
  invokeMock.mockReset();
  invokeMock.mockResolvedValue(undefined);
});

describe("Quake shells reattach after a reload", () => {
  it("A saved tab keeps its shell id", () => {
    addAdHocShell("s1");

    expect(callsOf("update_session_env_shells")).toEqual([
      [
        "update_session_env_shells",
        { sessionId: "s1", envShells: [{ label: "shell 1", command: "", cwd: null, shell_id: "shell-100-1" }] },
      ],
    ]);
  });

  it("A reload reuses the saved ids", () => {
    const defs = savedTabs(["api", "env-1"], ["shell 2", "shell-100-1"]);

    spawnEnvShells("reload", "/repo", "/repo", defs, false);

    expect(tabIds("reload")).toEqual(["env-1", "shell-100-1"]);
    expect(callsOf("spawn_aux_shell")).toHaveLength(0);
  });

  it("An exit before the seed keeps the saved tabs", () => {
    emitExit("s2::env-1");

    expect(invokeMock).toHaveBeenCalledWith("kill_aux_shell", { sessionId: "s2", shellId: "env-1" });
    expect(callsOf("update_session_env_shells")).toHaveLength(0);

    spawnEnvShells("s2", "/repo", "/repo", savedTabs(["api", "env-0"], ["web", "env-1"]), false);

    expect(tabIds("s2")).toEqual(["env-0", "env-1"]);
  });

  it("an exit in a seeded session still retires its tab and saves the set", () => {
    spawnEnvShells("seeded", "/repo", "/repo", savedTabs(["api", "env-0"], ["web", "env-1"]), false);

    emitExit("seeded::env-0");

    expect(tabIds("seeded")).toEqual(["env-1"]);
    expect(invokeMock).toHaveBeenCalledWith("kill_aux_shell", { sessionId: "seeded", shellId: "env-0" });
    expect(callsOf("update_session_env_shells")).toHaveLength(1);
  });
});
