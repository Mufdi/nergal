import { vi } from "vitest";

// No app import here: the `@/lib/tauri` mock factory loads this module, and one that reaches the
// real tree would wait on its own mock forever.
export interface Call {
  cmd: string;
  args: Record<string, unknown>;
}

export type Handler = (args: Record<string, unknown>) => unknown;

export const calls: Call[] = [];
const DEFAULTS: Record<string, Handler> = { get_archived_workspaces: () => [] };
let handlers: Record<string, Handler> = DEFAULTS;

export function setHandlers(next: Record<string, Handler>) {
  calls.length = 0;
  handlers = { ...DEFAULTS, ...next };
}

export function fakeInvoke(cmd: string, args: Record<string, unknown> = {}): Promise<unknown> {
  calls.push({ cmd, args });
  try {
    return Promise.resolve(handlers[cmd]?.(args));
  } catch (err) {
    return Promise.reject(err);
  }
}

export function callsOf(cmd: string): Record<string, unknown>[] {
  return calls.filter((c) => c.cmd === cmd).map((c) => c.args);
}

export function mockTauri() {
  return {
    invoke: vi.fn(fakeInvoke),
    listen: () => Promise.resolve(() => {}),
    subscribe: () => () => {},
    generateId: (prefix = "id") => `${prefix}-test`,
  };
}
