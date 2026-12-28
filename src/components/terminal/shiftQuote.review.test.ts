// @vitest-environment happy-dom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { CellSnapshot } from "@/lib/types";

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

const CELL_W = 8;
const CELL_H = 16;

// happy-dom has no layout: a terminal container takes the size of the host that holds it.
function fakeRect(this: HTMLElement): DOMRect {
  const host = this.closest<HTMLElement>("[data-width]");
  const shown = this.isConnected && this.style.display !== "none";
  const width = shown ? Number(host?.dataset.width ?? 0) : 0;
  const height = shown ? Number(host?.dataset.height ?? 0) : 0;
  return { x: 0, y: 0, left: 0, top: 0, right: width, bottom: height, width, height, toJSON: () => ({}) };
}

function fakeContext(): CanvasRenderingContext2D {
  const target: Record<string | symbol, unknown> = { font: "", measureText: () => ({ width: CELL_W }) };
  return new Proxy(target, {
    get: (obj, prop) => (prop in obj ? obj[prop] : () => {}),
  }) as unknown as CanvasRenderingContext2D;
}

const screens = new Map<string, string>();
const ptys = new Map<string, { cols: number; rows: number }>();

function cell(ch: string): CellSnapshot {
  return { ch, fg: null, bg: null, bold: false, italic: false, underline: false, reverse: false, hyperlink: null };
}

function respond(cmd: string, args: Record<string, unknown> = {}): Promise<unknown> {
  const key = String(args.sessionId);
  if (cmd === "start_claude_session") ptys.set(key, { cols: Number(args.cols), rows: Number(args.rows) });
  if (cmd === "terminal_attach") {
    const size = ptys.get(key) ?? { cols: 80, rows: 24 };
    return Promise.resolve({
      sessionId: key,
      cols: size.cols,
      totalRows: size.rows,
      // One cell per code point, so a variation selector occupies a cell of its own.
      rows: [{ index: 0, cells: Array.from(screens.get(key) ?? "", cell) }],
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
  screens.clear();
  ptys.clear();
  invoke.mockReset();
  invoke.mockImplementation(respond);
  vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(fakeRect);
  vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockImplementation(fakeContext as never);
});

afterEach(() => {
  vi.restoreAllMocks();
  document.body.innerHTML = "";
});

// One pane: showing a second session hides the first one's terminal, as a session switch does.
async function pane() {
  const terminal = await import("@/components/terminal/terminalService");
  const { appStore } = await import("@/stores/jotaiStore");
  const { configLoadedAtom } = await import("@/stores/config");
  appStore.set(configLoadedAtom, true);
  const el = document.createElement("div");
  el.dataset.width = "640";
  el.dataset.height = "384";
  document.body.append(el);
  terminal.setPaneHost("p1", el);
  return async (key: string, row: string) => {
    screens.set(key, row);
    const known = terminal.hasTerminal(key);
    const before = el.querySelectorAll("canvas").length;
    await terminal.showInPane("p1", key, "/repo");
    await vi.waitFor(() => expect(terminal.hasTerminal(key)).toBe(true));
    const canvases = el.querySelectorAll("canvas");
    return canvases[known ? 0 : before];
  };
}

function mouse(target: Element, type: string, col: number, shiftKey = false) {
  target.dispatchEvent(
    new MouseEvent(type, {
      bubbles: true,
      cancelable: true,
      button: 0,
      buttons: type === "mouseup" ? 0 : 1,
      detail: 1,
      clientX: col * CELL_W + CELL_W / 2,
      clientY: CELL_H / 2,
      shiftKey,
    }),
  );
}

const pastes = () =>
  invoke.mock.calls
    .filter(([name]) => name === "terminal_paste")
    .map(([, args]) => args as { sessionId: string; text: string })
    .map(({ sessionId, text }) => ({ sessionId, text }));

const settle = () => new Promise((resolve) => setTimeout(resolve, 0));

describe("quote on Shift drag, review regressions", { timeout: 20_000 }, () => {
  // The webview reports the pointer leaving a hidden canvas only once the pointer moves, so the
  // leave can arrive before the release or long after it.
  it.each([
    { name: "the pointer moves before the release", movesBeforeRelease: true },
    { name: "the pointer moves after the release", movesBeforeRelease: false },
  ])("Another session shown during the drag cancels the quote: $name", async ({ movesBeforeRelease }) => {
    const show = await pane();
    const first = await show("s1", "from one");

    mouse(first, "mousedown", 0, true);
    mouse(first, "mousemove", 7, true);
    const second = await show("s2", "from two");
    if (movesBeforeRelease) mouse(first, "mouseleave", 7);
    mouse(second, "mouseup", 7);
    await settle();

    expect(pastes()).toEqual([]);

    await show("s1", "from one");
    mouse(first, "mouseleave", 7);
    mouse(document.body, "mousedown", 0);
    mouse(document.body, "mouseup", 0);
    await settle();

    expect(pastes()).toEqual([]);
  });

  it("Supplementary variation selectors are removed", async () => {
    const show = await pane();
    const canvas = await show("s1", "a\u{e0100}\u{e01ef}b");

    mouse(canvas, "mousedown", 0, true);
    mouse(canvas, "mousemove", 3, true);
    mouse(canvas, "mouseup", 3);
    await settle();

    expect(pastes()).toEqual([{ sessionId: "s1", text: "> ab\n" }]);
  });
});
