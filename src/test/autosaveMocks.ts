import { beforeAll, vi } from "vitest";
import { createElement } from "react";
import { fake } from "./fakeFileBackend";

vi.mock("@/lib/tauri", async () => {
  const { fake: backend } = await import("./fakeFileBackend");
  return {
    invoke: (cmd: string, args?: Record<string, unknown>) => backend.invoke(cmd, args),
    listen: (event: string, handler: (payload: unknown) => void) => backend.listen(event, handler),
    subscribe: (event: string, handler: (payload: unknown) => void) => {
      const registration = backend.listen(event, handler);
      return () => void registration.then((off) => off());
    },
    generateId: (prefix = "id") => `${prefix}-test`,
  };
});

vi.mock("@tauri-apps/api/event", async () => {
  const { fake: backend } = await import("./fakeFileBackend");
  return {
    listen: (event: string, handler: (event: { payload: unknown }) => void) =>
      backend.listen(event, (payload) => handler({ payload })),
    emit: async () => {},
  };
});

vi.mock("sileo", async () => {
  const { fake: backend } = await import("./fakeFileBackend");
  return { sileo: backend.sileo, Toaster: () => null };
});

vi.mock("@tauri-apps/api/window", async () => {
  const { fake: backend } = await import("./fakeFileBackend");
  const end = async () => backend.onDestroy?.();
  return {
    getCurrentWindow: () => ({
      show: async () => {},
      onCloseRequested: async (handler: NonNullable<typeof backend.closeHandler>) => {
        backend.closeHandler = handler;
        return () => {};
      },
      destroy: end,
      close: end,
    }),
  };
});

vi.mock("@tauri-apps/plugin-process", async () => {
  const { fake: backend } = await import("./fakeFileBackend");
  return { relaunch: async () => backend.invoke("relaunch") };
});

vi.mock("@tauri-apps/plugin-clipboard-manager", async () => {
  const { fake: backend } = await import("./fakeFileBackend");
  return {
    writeText: async (text: string) => {
      backend.clipboard.push(text);
    },
    readText: async () => "",
  };
});

vi.mock("@tauri-apps/plugin-shell", async () => {
  const { fake: backend } = await import("./fakeFileBackend");
  return { open: async (target: unknown) => backend.opened.push(target) };
});

vi.mock("@/components/terminal/terminalService", () => ({ destroy: () => {} }));
vi.mock("@/components/layout/Workspace", () => ({ Workspace: () => createElement("div") }));
vi.mock("@/components/worktree/WorktreeGate", () => ({ WorktreeGate: () => null }));
vi.mock("@/components/setup/HooksSetupDialog", () => ({ HooksSetupDialog: () => null }));

// The first import of the app tree takes longer than the default hook timeout on a loaded machine.
beforeAll(async () => {
  await import("./autosaveWorld");
}, 60_000);

export async function launch() {
  vi.useRealTimers();
  vi.resetModules();
  const world = await import("./autosaveWorld");
  vi.useFakeTimers({ now: new Date("2026-03-01T12:00:00Z") });
  Object.defineProperty(navigator, "clipboard", {
    configurable: true,
    value: { writeText: async (text: string) => void fake.clipboard.push(text) },
  });
  return world.createWorld();
}

export type World = Awaited<ReturnType<typeof launch>>;
