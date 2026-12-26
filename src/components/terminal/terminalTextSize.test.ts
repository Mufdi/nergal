// @vitest-environment happy-dom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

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

// The advance widths that give the 8x16 cell at 13 px and the 10x20 cell at 16 px.
const ADVANCE: Record<number, number> = { 13: 8, 16: 10 };

interface FakeContext {
  font: string;
  fillRect: ReturnType<typeof vi.fn>;
}

const contexts = new WeakMap<HTMLCanvasElement, FakeContext>();

function fakeContext(): FakeContext {
  const target: Record<string | symbol, unknown> = {
    font: "",
    fillRect: vi.fn(),
    measureText: () => {
      const px = Number(/([\d.]+)px/.exec(String(target.font))?.[1] ?? 0);
      return { width: ADVANCE[px] ?? Math.round(px * 0.6) };
    },
  };
  return new Proxy(target, {
    get: (obj, prop) => (prop in obj ? obj[prop] : () => {}),
  }) as unknown as FakeContext;
}

// happy-dom has no layout: a terminal container takes the size of the host that holds it.
function fakeRect(this: HTMLElement): DOMRect {
  const host = this.closest<HTMLElement>("[data-width]");
  const shown = this.isConnected && this.style.display !== "none";
  const width = shown ? Number(host?.dataset.width ?? 0) : 0;
  const height = shown ? Number(host?.dataset.height ?? 0) : 0;
  return { x: 0, y: 0, left: 0, top: 0, right: width, bottom: height, width, height, toJSON: () => ({}) };
}

/// PTY double: it remembers the size it was given and answers the attach with it.
const ptys = new Map<string, { cols: number; rows: number }>();
let holdSpawn: Promise<void> | null = null;

function respond(cmd: string, args: Record<string, unknown> = {}): Promise<unknown> {
  const key = args.shellId && cmd === "spawn_aux_shell" ? `${args.sessionId}::${args.shellId}` : String(args.sessionId);
  if (cmd === "start_claude_session" || cmd === "spawn_aux_shell") {
    ptys.set(key, { cols: Number(args.cols), rows: Number(args.rows) });
    return holdSpawn ?? Promise.resolve();
  }
  if (cmd === "resize_session_terminal") ptys.set(key, { cols: Number(args.cols), rows: Number(args.rows) });
  if (cmd === "terminal_attach") {
    const size = ptys.get(key) ?? { cols: 80, rows: 24 };
    return Promise.resolve({
      sessionId: key,
      cols: size.cols,
      totalRows: size.rows,
      rows: [],
      cursor: { x: 0, y: 0, visible: true },
      title: null,
      scrollOffset: 0,
      isAltScreen: false,
      mouseTracking: false,
      viewportTop: 0,
      reflowEpoch: 0,
    });
  }
  return Promise.resolve(undefined);
}

beforeEach(() => {
  vi.resetModules();
  ptys.clear();
  holdSpawn = null;
  invoke.mockReset();
  invoke.mockImplementation(respond);
  vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(fakeRect);
  vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockImplementation(function (this: HTMLCanvasElement) {
    let ctx = contexts.get(this);
    if (!ctx) contexts.set(this, (ctx = fakeContext()));
    return ctx as unknown as CanvasRenderingContext2D;
  } as never);
});

afterEach(() => {
  vi.restoreAllMocks();
  document.body.innerHTML = "";
});

async function service({ loaded = true } = {}) {
  const terminal = await import("@/components/terminal/terminalService");
  const { appStore } = await import("@/stores/jotaiStore");
  const { configAtom, configLoadedAtom } = await import("@/stores/config");
  appStore.set(configLoadedAtom, loaded);
  const configure = (patch: { terminal_font_size?: number; reading_mode_terminal?: boolean }) =>
    appStore.set(configAtom, (cfg) => ({ ...cfg, ...patch }));
  return { terminal, configure, load: () => appStore.set(configLoadedAtom, true) };
}

function host(width: number, height: number) {
  const el = document.createElement("div");
  el.dataset.width = String(width);
  el.dataset.height = String(height);
  document.body.append(el);
  return el;
}

function sent(cmd: string, sessionId: string) {
  return invoke.mock.calls
    .filter(([name, args]) => name === cmd && (args as { sessionId: string }).sessionId === sessionId)
    .map(([, args]) => args as Record<string, unknown>);
}

const lastResize = (sessionId: string) => sent("resize_session_terminal", sessionId).slice(-1)[0];

function resizeTo(sessionId: string, cols: number, rows: number, pixelWidth: number, pixelHeight: number) {
  return { sessionId, cols, rows, pixelWidth, pixelHeight };
}

const canvasOf = (hostEl: HTMLElement, index = 0) => hostEl.querySelectorAll("canvas")[index];
const fills = (canvas: HTMLCanvasElement) => contexts.get(canvas)!.fillRect;

async function ready(terminal: Awaited<ReturnType<typeof service>>["terminal"], key: string) {
  await vi.waitFor(() => expect(terminal.hasTerminal(key)).toBe(true));
}

describe("terminal refit on a font size change", { timeout: 20_000 }, () => {
  it("A shown terminal resizes its PTY", async () => {
    const { terminal, configure } = await service();
    const pane = host(1440, 800);
    terminal.setPaneHost("p1", pane);
    await terminal.showInPane("p1", "a", "/repo");
    await ready(terminal, "a");
    expect(lastResize("a")).toEqual(resizeTo("a", 180, 50, 1440, 800));
    expect(terminal.cellCssWidth()).toBe(8);
    const canvas = canvasOf(pane);
    fills(canvas).mockClear();

    configure({ terminal_font_size: 16 });

    await vi.waitFor(() => expect(lastResize("a")).toEqual(resizeTo("a", 144, 40, 1440, 800)));
    await vi.waitFor(() => expect(fills(canvas)).toHaveBeenCalledWith(0, 39 * 20, 1440, 20));
    expect(terminal.cellCssWidth()).toBe(10);
  });

  it("Quake refits with the session terminal", async () => {
    const { terminal, configure } = await service();
    const quake = host(800, 400);
    terminal.setHost(quake, "quake");
    await terminal.showShell({ sessionId: "s1", shellId: "sh1", cwd: "/repo" });
    await ready(terminal, "s1::sh1");

    configure({ terminal_font_size: 16 });

    await vi.waitFor(() => expect(lastResize("s1::sh1")).toEqual(resizeTo("s1::sh1", 80, 20, 800, 400)));
  });

  it("A hidden terminal adopts the size when shown", async () => {
    const { terminal, configure } = await service();
    const pane = host(1440, 800);
    terminal.setPaneHost("p1", pane);
    await terminal.showInPane("p1", "a", "/repo");
    await ready(terminal, "a");
    await terminal.showInPane("p1", "b", "/repo");
    await ready(terminal, "b");
    const canvasA = canvasOf(pane, 0);

    configure({ terminal_font_size: 16 });
    fills(canvasA).mockClear();
    await terminal.showInPane("p1", "a", "/repo");

    await vi.waitFor(() => expect(lastResize("a")).toEqual(resizeTo("a", 144, 40, 1440, 800)));
    await vi.waitFor(() => expect(fills(canvasA)).toHaveBeenCalledWith(0, 39 * 20, 1440, 20));
  });

  it("A closed quake adopts the size", async () => {
    const { terminal, configure } = await service();
    const quake = host(800, 400);
    terminal.setHost(quake, "quake");
    await terminal.showShell({ sessionId: "s1", shellId: "sh1", cwd: "/repo" });
    await ready(terminal, "s1::sh1");
    terminal.setRegionVisible("quake", false);
    const canvas = canvasOf(quake);

    configure({ terminal_font_size: 16 });
    fills(canvas).mockClear();
    // Reopening on the same shell only flips the visibility: no show and no fit.
    terminal.setRegionVisible("quake", true);

    await vi.waitFor(() => expect(lastResize("s1::sh1")).toEqual(resizeTo("s1::sh1", 80, 20, 800, 400)));
    expect([canvas.width, canvas.height]).toEqual([800, 400]);
    expect(fills(canvas)).toHaveBeenCalledWith(0, 19 * 20, 800, 20);
  });

  it("A starting terminal adopts the size", async () => {
    const { terminal, configure } = await service();
    const pane = host(1440, 800);
    let finishSpawn!: () => void;
    holdSpawn = new Promise<void>((resolve) => (finishSpawn = resolve));
    terminal.setPaneHost("p1", pane);
    const shown = terminal.showInPane("p1", "a", "/repo");
    await vi.waitFor(() => expect(sent("start_claude_session", "a")).toHaveLength(1));
    expect(sent("start_claude_session", "a")[0]).toMatchObject({ cols: 180, rows: 50 });
    expect(sent("terminal_attach", "a")).toHaveLength(0);

    configure({ terminal_font_size: 16 });
    finishSpawn();
    await shown;
    await ready(terminal, "a");

    await vi.waitFor(() => expect(lastResize("a")).toEqual(resizeTo("a", 144, 40, 1440, 800)));
    const canvas = canvasOf(pane);
    expect([canvas.width, canvas.height]).toEqual([1440, 800]);
    expect(fills(canvas)).toHaveBeenCalledWith(0, 39 * 20, 1440, 20);
  });

  it("A terminal starts at the saved size", async () => {
    const { terminal, configure, load } = await service({ loaded: false });
    const pane = host(1440, 800);
    terminal.setPaneHost("p1", pane);
    const shown = terminal.showInPane("p1", "a", "/repo");

    configure({ terminal_font_size: 16 });
    load();
    await shown;
    await ready(terminal, "a");

    expect(sent("start_claude_session", "a")[0]).toMatchObject({
      cols: 144,
      rows: 40,
      pixelWidth: 1440,
      pixelHeight: 800,
    });
  });

  it("Reading mode keeps its column cap", async () => {
    const { terminal, configure } = await service();
    configure({ reading_mode_terminal: true, terminal_font_size: 16 });
    const pane = host(1440, 800);
    terminal.setPaneHost("p1", pane);
    await terminal.showInPane("p1", "a", "/repo");
    await ready(terminal, "a");

    const canvas = canvasOf(pane);
    const container = canvas.parentElement!;
    expect(lastResize("a")).toMatchObject({ cols: 100, pixelWidth: 1000 });
    expect(container.style.justifyContent).toBe("center");
    expect((1440 - parseFloat(canvas.style.width)) / 2).toBe(220);
  });
});
