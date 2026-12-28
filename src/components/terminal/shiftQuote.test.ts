// @vitest-environment happy-dom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { CellSnapshot } from "@/lib/types";

const invoke = vi.hoisted(() => vi.fn());
const toasts = vi.hoisted(() => [] as { message: string; type: string }[]);

vi.mock("@/lib/tauri", () => ({
  invoke,
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));
vi.mock("@/stores/toast", async (importOriginal) => {
  const { atom } = await import("jotai");
  return {
    ...(await importOriginal<typeof import("@/stores/toast")>()),
    toastsAtom: atom(null, (_get, _set, toast: { message: string; type: string }) => {
      toasts.push(toast);
    }),
  };
});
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

interface Screen {
  rows: string[];
  wrapped?: number[];
  altScreen?: boolean;
  scrollOffset?: number;
}

const screens = new Map<string, Screen>();
const ptys = new Map<string, { cols: number; rows: number }>();
let rejectBracketedPaste = false;

function cell(ch: string): CellSnapshot {
  return { ch, fg: null, bg: null, bold: false, italic: false, underline: false, reverse: false, hyperlink: null };
}

function respond(cmd: string, args: Record<string, unknown> = {}): Promise<unknown> {
  const key = cmd === "spawn_aux_shell" ? `${args.sessionId}::${args.shellId}` : String(args.sessionId);
  if (cmd === "start_claude_session" || cmd === "spawn_aux_shell") {
    ptys.set(key, { cols: Number(args.cols), rows: Number(args.rows) });
  }
  if (cmd === "terminal_paste" && rejectBracketedPaste && args.requireBracketed) {
    return Promise.reject("bracketed paste is off");
  }
  if (cmd === "terminal_attach") {
    const size = ptys.get(key) ?? { cols: 80, rows: 24 };
    const screen = screens.get(key) ?? { rows: [] };
    return Promise.resolve({
      sessionId: key,
      cols: size.cols,
      totalRows: size.rows,
      // One cell per code point, so control and tag characters each occupy a cell.
      rows: screen.rows.map((text, index) => ({
        index,
        cells: Array.from(text, cell),
        wrapped: screen.wrapped?.includes(index),
      })),
      cursor: { x: 0, y: 0, visible: true },
      title: null,
      scrollOffset: screen.scrollOffset ?? 0,
      isAltScreen: screen.altScreen ?? false,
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
  toasts.length = 0;
  rejectBracketedPaste = false;
  invoke.mockReset();
  invoke.mockImplementation(respond);
  vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(fakeRect);
  vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockImplementation(fakeContext as never);
});

afterEach(() => {
  vi.restoreAllMocks();
  document.body.innerHTML = "";
});

async function load() {
  const terminal = await import("@/components/terminal/terminalService");
  const { appStore } = await import("@/stores/jotaiStore");
  const { configLoadedAtom } = await import("@/stores/config");
  appStore.set(configLoadedAtom, true);
  return { terminal, appStore };
}

type Terminal = Awaited<ReturnType<typeof load>>["terminal"];

function host(width = 640, height = 384) {
  const el = document.createElement("div");
  el.dataset.width = String(width);
  el.dataset.height = String(height);
  document.body.append(el);
  return el;
}

async function open(terminal: Terminal, key: string, screen: Screen, pane = "p1", width?: number) {
  screens.set(key, screen);
  const el = host(width);
  terminal.setPaneHost(pane, el);
  await terminal.showInPane(pane, key, "/repo");
  await vi.waitFor(() => expect(terminal.hasTerminal(key)).toBe(true));
  return el.querySelector("canvas")!;
}

async function agent(screen: Screen, width?: number) {
  const { terminal, appStore } = await load();
  const canvas = await open(terminal, "s1", screen, "p1", width);
  return { terminal, appStore, canvas };
}

async function shell(screen: Screen) {
  const { terminal } = await load();
  screens.set("s1::sh1", screen);
  const el = host();
  terminal.setHost(el, "quake");
  await terminal.showShell({ sessionId: "s1", shellId: "sh1", cwd: "/repo" });
  await vi.waitFor(() => expect(terminal.hasTerminal("s1::sh1")).toBe(true));
  return el.querySelector("canvas")!;
}

type Mods = Partial<Pick<MouseEventInit, "shiftKey" | "ctrlKey" | "altKey" | "metaKey">>;
type At = [col: number, row: number];

const SHIFT: Mods = { shiftKey: true };

function mouse(target: Element, type: string, [col, row]: At, mods: Mods = {}, detail = 1) {
  target.dispatchEvent(
    new MouseEvent(type, {
      bubbles: true,
      cancelable: true,
      button: 0,
      buttons: type === "mouseup" ? 0 : 1,
      detail,
      clientX: col * CELL_W + CELL_W / 2,
      clientY: row * CELL_H + CELL_H / 2,
      ...mods,
    }),
  );
}

function drag(canvas: Element, from: At, to: At, mods: Mods = SHIFT, detail = 1) {
  mouse(canvas, "mousedown", from, mods, detail);
  mouse(canvas, "mousemove", to, mods);
  mouse(canvas, "mouseup", to, {}, detail);
}

function click(canvas: Element, at: At, mods: Mods = SHIFT, detail = 1) {
  mouse(canvas, "mousedown", at, mods, detail);
  mouse(canvas, "mouseup", at, mods, detail);
}

const PTY_WRITES = [
  "terminal_paste",
  "terminal_input",
  "write_to_session_pty",
  "deliver_prompt_to_session",
  "terminal_mouse_button",
];

function calls(...names: string[]) {
  return invoke.mock.calls
    .filter(([name]) => names.includes(name as string))
    .map(([name, args]) => ({ cmd: name as string, ...(args as Record<string, unknown>) }));
}

const writes = () => calls(...PTY_WRITES);
const pastes = () => calls("terminal_paste").map((c) => c as unknown as { sessionId: string; text: string });
const clipboard = () => calls("terminal_clipboard_write").map((c) => (c as unknown as { text: string }).text);
const shownToasts = () => toasts.map(({ message, type }) => ({ message, type }));

const COPIED = { message: "Copied to clipboard", type: "success" };
const WAITING = { message: "Session may be waiting for an answer. Copied to clipboard instead", type: "info" };
const NOT_QUOTED = { message: "Could not quote. Copied to clipboard instead", type: "info" };

// Lets a rejected paste reach its fallback.
const settle = () => new Promise((resolve) => setTimeout(resolve, 0));

describe("quote on Shift drag", { timeout: 20_000 }, () => {
  it("Shift drag pastes two rows as a quote", async () => {
    const { canvas } = await agent({ rows: ["error: boom   ", "  at main.rs:3"] });

    drag(canvas, [0, 0], [13, 1]);
    await settle();

    expect(writes()).toEqual([
      { cmd: "terminal_paste", sessionId: "s1", text: "> error: boom\n>   at main.rs:3\n", requireBracketed: true },
    ]);
    expect(clipboard()).toEqual([]);
    expect(shownToasts()).toEqual([]);
  });

  it("Drag without Shift alone still copies", async () => {
    const { canvas } = await agent({ rows: ["error: boom", "  at main.rs:3"] });

    drag(canvas, [0, 0], [13, 1], {});
    drag(canvas, [0, 0], [13, 1], { shiftKey: true, ctrlKey: true });
    drag(canvas, [0, 0], [13, 1], { shiftKey: true, altKey: true });
    drag(canvas, [0, 0], [13, 1], { shiftKey: true, metaKey: true });

    expect(clipboard()).toEqual(Array(4).fill("error: boom\n  at main.rs:3"));
    expect(shownToasts()).toEqual(Array(4).fill(COPIED));
    expect(pastes()).toEqual([]);
  });

  it("Shift click without movement stays a click", async () => {
    const { canvas } = await agent({ rows: ["menu"], altScreen: true });

    click(canvas, [1, 0]);

    expect(writes()).toMatchObject([
      { cmd: "terminal_mouse_button", kind: "press", button: "left", col: 1, row: 0, mods: { shift: true } },
      { cmd: "terminal_mouse_button", kind: "release", button: "left", col: 1, row: 0, mods: { shift: true } },
    ]);
    expect(clipboard()).toEqual([]);
  });

  it("Shift double and triple click only copy", async () => {
    const { canvas } = await agent({ rows: ["cargo test --all"] });

    click(canvas, [1, 0], SHIFT, 1);
    click(canvas, [1, 0], SHIFT, 2);
    mouse(canvas, "dblclick", [1, 0], SHIFT, 2);

    expect(clipboard()).toEqual(["cargo"]);
    expect(pastes()).toEqual([]);

    click(canvas, [1, 0], SHIFT, 3);

    expect(clipboard()).toEqual(["cargo", "cargo test --all"]);
    expect(pastes()).toEqual([]);
  });

  it("Second Shift press that moves does not quote", async () => {
    const { canvas } = await agent({ rows: ["cargo test --all"] });

    click(canvas, [1, 0], SHIFT, 1);
    drag(canvas, [1, 0], [2, 0], SHIFT, 2);
    await settle();

    expect(pastes()).toEqual([]);
  });

  it("Blank selection does nothing", async () => {
    const { canvas } = await agent({ rows: ["      ", "      "] });

    drag(canvas, [0, 0], [5, 1]);
    await settle();

    expect(writes()).toEqual([]);
    expect(clipboard()).toEqual([]);
    expect(shownToasts()).toEqual([]);
  });

  it("Blank rows at both ends are dropped", async () => {
    const { canvas } = await agent({ rows: ["", "a", "", "b  ", ""] });

    drag(canvas, [0, 0], [3, 4]);
    await settle();

    expect(pastes().map((p) => p.text)).toEqual(["> a\n> \n> b\n"]);
  });

  it("Wrapped rows quote as separate lines", async () => {
    const { canvas } = await agent({ rows: ["0123456789", "abc"], wrapped: [0] }, 10 * CELL_W);

    drag(canvas, [0, 0], [2, 1]);
    await settle();

    expect(pastes().map((p) => p.text)).toEqual(["> 0123456789\n> abc\n"]);
  });

  it("Scrolled back rows are quoted as shown", async () => {
    const { canvas } = await agent({ rows: ["old one", "old two"], scrollOffset: 5 });

    drag(canvas, [0, 0], [6, 1]);
    await settle();

    expect(pastes().map((p) => p.text)).toEqual(["> old one\n> old two\n"]);
  });

  it("Split pane receives its own quote", async () => {
    const { terminal } = await load();
    const first = await open(terminal, "s1", { rows: ["from one"] }, "p1");
    const second = await open(terminal, "s2", { rows: ["from two"] }, "p2");
    await terminal.showInPane("p1", "s1", "/repo");

    mouse(second, "mousedown", [0, 0], SHIFT);
    mouse(second, "mousemove", [7, 0], SHIFT);
    mouse(second, "mouseleave", [7, 0], SHIFT);
    mouse(first, "mouseup", [2, 0]);
    await settle();

    expect(pastes().map(({ sessionId, text }) => ({ sessionId, text }))).toEqual([
      { sessionId: "s2", text: "> from two\n" },
    ]);
  });

  it("Window blur during the drag cancels the quote", async () => {
    const { canvas } = await agent({ rows: ["abc"] });
    drag(canvas, [0, 0], [2, 0]);
    await settle();
    expect(pastes().map((p) => p.text)).toEqual(["> abc\n"]);
    invoke.mockClear();

    mouse(canvas, "mousedown", [0, 0], SHIFT);
    mouse(canvas, "mousemove", [2, 0], SHIFT);
    window.dispatchEvent(new Event("blur"));
    mouse(canvas, "mouseup", [2, 0]);
    await settle();

    expect(pastes()).toEqual([]);
    expect(clipboard()).toEqual(["abc"]);
    expect(shownToasts()).toEqual([COPIED]);
  });

  it("Shell pane keeps the plain copy", async () => {
    const canvas = await shell({ rows: ["make build"] });

    drag(canvas, [0, 0], [9, 0]);
    await settle();

    expect(clipboard()).toEqual(["make build"]);
    expect(shownToasts()).toEqual([COPIED]);
    expect(writes()).toEqual([]);
  });

  const blocked = { state: "blocked" as const, kind: null, msg: null };
  const root = (state: "idle" | "working") => ({ state, kind: null, msg: null });

  it.each([
    { name: "a plan awaiting review", plan: "pending_review" as const },
    { name: "an undelivered plan decision", plan: "undelivered" as const },
    { name: "root status blocked with no kind", status: blocked, agentId: "codex" },
    { name: "a pending question", ask: true },
    { name: "a permission prompt", attention: "permission_prompt" },
    { name: "a background agent that needs input", attention: "agent_needs_input" },
    { name: "a pending question and root status idle", ask: true, status: root("idle") },
    { name: "a permission prompt and root status working", attention: "permission_prompt", status: root("working") },
  ])("Waiting session copies instead: $name", async ({ plan, status, ask, attention, agentId }) => {
    const { canvas, appStore } = await agent({ rows: ["abc"] });
    const { pendingAsksAtom, pendingAttentionAtom } = await import("@/stores/askUser");
    const { planReviewStatusMapAtom } = await import("@/stores/plan");
    const { programStatusMapAtom } = await import("@/stores/programStatus");
    const { workspacesAtom } = await import("@/stores/workspace");
    appStore.set(workspacesAtom, [
      { id: "w1", name: "w", repo_path: "/repo", sessions: [{ id: "s1", agent_id: agentId ?? "claude-code" }] },
    ] as never);
    appStore.set(planReviewStatusMapAtom, plan ? { s1: plan } : {});
    appStore.set(programStatusMapAtom, status ? { s1: status } : {});
    appStore.set(pendingAsksAtom, ask ? { s1: true } : {});
    appStore.set(pendingAttentionAtom, attention ? { s1: attention } : {});

    drag(canvas, [0, 0], [2, 0]);
    await settle();

    expect(shownToasts()).toEqual([WAITING]);
    expect(clipboard()).toEqual(["abc"]);
    expect(writes()).toEqual([]);
  });

  it("Bracketed paste off copies instead", async () => {
    rejectBracketedPaste = true;
    const { canvas } = await agent({ rows: ["echo a", "echo b"] });

    drag(canvas, [0, 0], [5, 1]);
    await settle();

    // The one paste is refused by the backend, so it puts no byte on the PTY.
    expect(writes()).toMatchObject([{ cmd: "terminal_paste", requireBracketed: true }]);
    expect(clipboard()).toEqual(["echo a\necho b"]);
    expect(shownToasts()).toEqual([NOT_QUOTED]);
  });

  it("Hostile characters cannot leave the paste", async () => {
    const row = "a\x1b[201~b\x07\u009bc\u202ed\u{e0041}\te\rrm x";
    const { canvas } = await agent({ rows: [row] });

    drag(canvas, [0, 0], [Array.from(row).length - 1, 0]);
    await settle();

    expect(pastes().map((p) => p.text)).toEqual(["> a[201~bcd e\n> rm x\n"]);
  });

  it.each([
    { name: "two rows", rows: ["ls", "pwd"], quote: "> ls\n> pwd\n" },
    { name: "a trailing CR", rows: ["ls\r"], quote: "> ls\n" },
    { name: "a CR inside a row", rows: ["ls\rrm x"], quote: "> ls\n> rm x\n" },
    { name: "a CR LF pair", rows: ["ls\r\nrm x"], quote: "> ls\n> rm x\n" },
    { name: "Unicode line separators", rows: ["a\u2028b\u2029c"], quote: "> a\n> b\n> c\n" },
  ])("A quote never sends: $name", async ({ rows, quote }) => {
    const { canvas } = await agent({ rows });

    drag(canvas, [0, 0], [Math.max(...rows.map((r) => Array.from(r).length)) - 1, rows.length - 1]);
    await settle();

    expect(writes()).toEqual([{ cmd: "terminal_paste", sessionId: "s1", text: quote, requireBracketed: true }]);
  });

  it.each([
    { name: "an end marker", row: "x\x1b[201~y", quote: "> x[201~y\n" },
    { name: "a C1 end marker", row: "\u009b201~z", quote: "> 201~z\n" },
    { name: "a marker that rejoins", row: "\x1b[20\x1b[201~1~", quote: "> [20[201~1~\n" },
    { name: "C0, DEL and C1 bounds", row: "\x00\x03\x04\x1f\x7f\u0080\u009fk", quote: "> k\n" },
    {
      name: "bidi and tag bounds",
      row: "\u061c\u200e\u200f\u202a\u202e\u2066\u2069\u{e0000}\u{e007f}k",
      quote: "> k\n",
    },
  ])("Terminal text never escapes the bracketed paste: $name", async ({ row, quote }) => {
    const { canvas } = await agent({ rows: [row] });

    drag(canvas, [0, 0], [Array.from(row).length - 1, 0]);
    await settle();

    expect(writes()).toEqual([{ cmd: "terminal_paste", sessionId: "s1", text: quote, requireBracketed: true }]);
  });
});
