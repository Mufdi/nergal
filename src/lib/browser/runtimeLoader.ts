import { Window } from "happy-dom";
import runtimeSource from "../../../src-tauri/src/browser_agent/runtime.js?raw";
import consoleSource from "../../../src-tauri/src/browser_agent/console.js?raw";

export const RUNTIME_GLOBAL = "__nergalAgent";
export const CONSOLE_NAME_PLACEHOLDER = "__NERGAL_CONSOLE_NAME__";
export const STUB_BOX = { x: 10, y: 20, width: 100, height: 30 } as const;

export type PageWindow = Window & typeof globalThis;

export interface Page {
  readonly window: PageWindow;
  readonly document: Document;
  installRuntime(): void;
  installConsole(name?: string): string;
  call(entry: string, ...args: unknown[]): Record<string, unknown>;
  readConsole(after?: number, level?: string | null, limit?: number): Record<string, unknown>;
  navigate(html: string): void;
}

export function runtimeCallBody(entry: string, argc: number): string {
  const names = ["a", "b", "c", "d"].slice(0, argc).join(", ");
  return `return typeof ${RUNTIME_GLOBAL} === "undefined" ? '{"ok":false,"error":"no_runtime"}' : ${RUNTIME_GLOBAL}.${entry}(${names})`;
}

const silentConsole = {
  log() {},
  info() {},
  warn() {},
  error() {},
  debug() {},
} as unknown as Console;

function stubLayout(win: PageWindow): void {
  const box = {
    ...STUB_BOX,
    left: STUB_BOX.x,
    top: STUB_BOX.y,
    right: STUB_BOX.x + STUB_BOX.width,
    bottom: STUB_BOX.y + STUB_BOX.height,
  };
  const proto = win.Element.prototype as unknown as Record<string, unknown>;
  proto.getBoundingClientRect = () => box;
  proto.getClientRects = () => [box];
}

function evaluate(win: PageWindow, source: string): void {
  (win as unknown as { eval(code: string): unknown }).eval(source);
}

export function createPage(html: string): Page {
  let win: PageWindow;
  let runtime = false;
  let consoleName: string | null = null;

  const open = (markup: string): void => {
    win = new Window({ console: silentConsole }) as unknown as PageWindow;
    stubLayout(win);
    (win.document as unknown as { body: HTMLElement }).body.innerHTML = markup;
    if (runtime) evaluate(win, runtimeSource);
    if (consoleName) evaluate(win, consoleSource.split(CONSOLE_NAME_PLACEHOLDER).join(consoleName));
  };
  open(html);

  const callBody = (body: string, args: unknown[]): string => {
    const params = ["a", "b", "c", "d"].slice(0, args.length);
    const fn = (win as unknown as { eval(code: string): (...a: unknown[]) => unknown }).eval(
      `(function(${params.join(", ")}){${body}})`,
    );
    return fn(...args) as string;
  };

  return {
    get window() {
      return win;
    },
    get document() {
      return win.document as unknown as Document;
    },
    installRuntime() {
      runtime = true;
      evaluate(win, runtimeSource);
    },
    installConsole(name = "c0ffee00c0ffee00") {
      consoleName = name;
      evaluate(win, consoleSource.split(CONSOLE_NAME_PLACEHOLDER).join(name));
      return name;
    },
    call(entry, ...args) {
      return JSON.parse(callBody(runtimeCallBody(entry, args.length), args));
    },
    readConsole(after = 0, level = null, limit = 50) {
      if (!consoleName) throw new Error("console.js is not installed in this page");
      const raw = callBody(`return window[${JSON.stringify(consoleName)}].read(a, b, c)`, [after, level, limit]);
      return JSON.parse(raw);
    },
    navigate(markup) {
      open(markup);
    },
  };
}
