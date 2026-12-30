// @vitest-environment happy-dom
import { beforeEach, expect, it, vi } from "vitest";

const invoke = vi.hoisted(() => vi.fn());

vi.mock("@/lib/tauri", () => ({
  invoke,
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));
vi.mock("@tauri-apps/api/core", async (importOriginal) => ({
  ...(await importOriginal<typeof import("@tauri-apps/api/core")>()),
  Channel: class {
    constructor(public onmessage: (message: unknown) => void) {}
  },
}));
vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: () => ({
    onFocusChanged: async () => () => {},
    onResized: async () => () => {},
    isMinimized: async () => false,
    isFocused: async () => true,
  }),
}));

const root = document.documentElement;

beforeEach(() => {
  root.style.setProperty("--terminal-surface", "#0a0a0b");
  vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockReturnValue(new DOMRect(0, 0, 800, 400));
  const context = new Proxy({} as Record<string | symbol, unknown>, {
    get: (own, prop) => own[prop] ?? (prop === "measureText" ? () => ({ width: 8 }) : () => {}),
  });
  vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockReturnValue(context as never);
});

it("A theme that arrives while a terminal starts reaches the edge around its cells", async () => {
  let finishSpawn!: () => void;
  const spawned = new Promise<void>((resolve) => (finishSpawn = resolve));
  invoke.mockImplementation((cmd: string, args: { sessionId: string }) => {
    if (cmd === "start_claude_session") return spawned;
    if (cmd !== "terminal_attach") return Promise.resolve(undefined);
    return Promise.resolve({
      sessionId: args.sessionId,
      cols: 100,
      totalRows: 25,
      rows: [],
      cursor: { x: 0, y: 0, visible: true },
      title: null,
      scrollOffset: 0,
      isAltScreen: false,
      mouseTracking: false,
      viewportTop: 0,
      reflowEpoch: 0,
    });
  });
  const terminal = await import("@/components/terminal/terminalService");
  const { appStore } = await import("@/stores/jotaiStore");
  const { configLoadedAtom } = await import("@/stores/config");
  const { TERM_THEME } = await import("@/components/terminal/theme");
  appStore.set(configLoadedAtom, true);
  const pane = document.createElement("div");
  document.body.append(pane);
  terminal.setPaneHost("p1", pane);
  const shown = terminal.showInPane("p1", "a", "/repo");
  await vi.waitFor(() => expect(invoke.mock.calls.some(([cmd]) => cmd === "start_claude_session")).toBe(true));

  root.style.setProperty("--terminal-surface", "#ffffff");
  root.setAttribute("data-theme", "v1-light");
  await vi.waitFor(() => expect(TERM_THEME.background).toBe("#ffffff"));
  finishSpawn();
  await shown;

  await vi.waitFor(() => expect(terminal.hasTerminal("a")).toBe(true));
  expect((pane.firstElementChild as HTMLElement).style.background).toBe("#ffffff");
});
