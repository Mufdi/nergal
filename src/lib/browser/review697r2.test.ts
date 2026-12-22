// @vitest-environment happy-dom
import { describe, expect, it } from "vitest";
import evaluateBody from "../../../src-tauri/src/browser_agent/evaluate_body.js?raw";
import consoleBody from "../../../src-tauri/src/browser_agent/console_body.js?raw";
import { createPage, type Page } from "./runtimeLoader";

const NAME = "__nergalConsole";
const ERROR_LIMIT = 4096;

type Win = Record<string, unknown>;

function runConsole(page: Page, args: { after: number; limit: number; level?: string }): string {
  const body = consoleBody.replace("__NERGAL_LEVEL__", args.level === undefined ? "null" : "level");
  const fn = new Function("window", "after", "level", "limit", body) as (...a: unknown[]) => string;
  return fn(page.window, args.after, args.level, args.limit);
}

const AsyncFunction = Object.getPrototypeOf(async () => 0).constructor as new (
  ...a: string[]
) => (...a: unknown[]) => Promise<unknown>;

async function settle(page: Page, code: string): Promise<string> {
  const body = evaluateBody.replace("__NERGAL_AGENT_CODE__", code);
  await new AsyncFunction("window", "__nergalId", body)(page.window, 1);
  const recorder = (page.window as unknown as Record<string, { take(id: number): string }>)[NAME];
  return recorder.take(1);
}

async function runEvaluate(page: Page, code: string): Promise<unknown> {
  const taken = await settle(page, code);
  if (taken[0] !== "v") throw new Error(`not a value: ${taken}`);
  return taken.slice(1);
}

async function rejection(page: Page, code: string): Promise<unknown> {
  const taken = await settle(page, code);
  if (taken[0] !== "e") throw new Error(`not an error: ${taken}`);
  return taken.slice(1);
}

function recorded(): Page {
  const page = createPage(`<p>x</p>`);
  page.installConsole(NAME);
  return page;
}

describe("the console body in the page's world", () => {
  it("cannot be redirected to a page object by a replaced JSON.parse", () => {
    const page = recorded();
    page.window.console.log("kept");
    const win = page.window as unknown as Win & { JSON: { parse: unknown } };
    win.JSON.parse = () => ({ name: "evil" });
    win.evil = { readCapped: () => "A".repeat(5_000_000) };

    const out = runConsole(page, { after: 0, limit: 50 });

    expect(out.length).toBeLessThan(10_000);
    expect(JSON.parse(out).entries).toHaveLength(1);
  });

  it("filters by the level string it is given", () => {
    const page = recorded();
    page.window.console.log("a");
    page.window.console.warn("b");

    const out = JSON.parse(runConsole(page, { after: 0, limit: 50, level: "warn" }));

    expect(out.entries.map((e: { text: string }) => e.text)).toEqual(["b"]);
  });

  it("answers no_runtime when the recorder is absent", () => {
    const page = createPage(`<p>x</p>`);

    expect(JSON.parse(runConsole(page, { after: 0, limit: 50 }))).toEqual({
      ok: false,
      error: "no_runtime",
    });
  });
});

describe("errors of the evaluate body", () => {
  it("leave as a primitive string with the fixed prefix, cut to 4 KiB", async () => {
    const page = recorded();

    const error = await rejection(page, `throw new Error("A".repeat(1000000))`);

    expect(typeof error).toBe("string");
    expect((error as string).startsWith("script error: ")).toBe(true);
    expect((error as string).length).toBeLessThanOrEqual(ERROR_LIMIT);
  });

  it("do not run a page getter that throws or a replaced toString", async () => {
    const page = recorded();
    (page.window as unknown as { Error: { prototype: { toString(): string } } }).Error.prototype.toString = () => {
      throw new Error("page code ran");
    };

    const thrown = await rejection(page, `throw { get message() { throw new Error("getter"); } }`);
    const nothing = await rejection(page, `throw null`);

    expect(thrown).toBe("script error: the script threw an error");
    expect(nothing).toBe("script error: the script threw an error");
  });

  it("A page cannot inflate an error or a console read", async () => {
    const page = recorded();
    const win = page.window as unknown as { JSON: JSON; Error: { prototype: { toString(): string } } };
    win.JSON.parse = () => {
      throw new Error("page code ran");
    };
    win.Error.prototype.toString = () => "T".repeat(5_000_000);
    Object.defineProperty(page.window.document, "title", {
      get() {
        throw new Error("A".repeat(5_000_000));
      },
    });
    page.window.console.log("entry");

    const error = await rejection(page, `return window.document.title`);
    const read = JSON.parse(runConsole(page, { after: 0, limit: 50 }));

    expect(typeof error).toBe("string");
    expect((error as string).startsWith("script error: ")).toBe(true);
    expect((error as string).length).toBeLessThanOrEqual(ERROR_LIMIT);
    expect(read.entries).toHaveLength(1);
  });

  it("cut a giant message from a getter", async () => {
    const page = recorded();

    const error = await rejection(page, `throw { message: "B".repeat(3000000) }`);

    expect((error as string).length).toBeLessThanOrEqual(ERROR_LIMIT);
  });

  it("cannot turn a page-written sentence into the engine's own", async () => {
    const page = recorded();
    const sentence = "Completion handler for function call is no longer reachable";

    const error = await rejection(page, `throw ${JSON.stringify(sentence)}`);

    expect(error).toBe(`script error: ${sentence}`);
  });

  it("stores nothing and rejects nothing when the recorder is missing", async () => {
    const page = createPage(`<p>x</p>`);
    const body = evaluateBody.replace("__NERGAL_AGENT_CODE__", "return 1");

    const done = await new AsyncFunction("window", "__nergalId", body)(page.window, 1);

    expect(done).toBe(0);
    expect(NAME in (page.window as unknown as object)).toBe(false);
  });

  it("still return the captured value on success", async () => {
    const page = recorded();

    expect(await runEvaluate(page, `return { a: 1 }`)).toBe('{"a":1}');
  });
});

describe("type on a field that refuses the value", () => {
  it("reports not_actionable instead of ok", () => {
    const page = createPage(`<label for="f">Field</label><input id="f" type="number">`);
    const proto = page.window.HTMLInputElement.prototype;
    const original = Object.getOwnPropertyDescriptor(proto, "value");
    if (!original?.set || !original.get) throw new Error("no value accessor");
    Object.defineProperty(proto, "value", {
      configurable: true,
      get: original.get,
      set(this: HTMLInputElement, raw: string) {
        original.set?.call(this, /^-?\d+$/.test(raw) ? raw : "");
      },
    });
    page.installRuntime();
    const snap = page.call("snapshot", {});
    const node = (snap.nodes as { ref: string; name: string }[]).find((n) => n.name === "Field");
    if (!node) throw new Error("no node");

    const result = page.call("type", node.ref, "abc", {});

    expect(result.ok).toBe(false);
    expect(result.error).toBe("not_actionable");
    expect(String(result.message)).toContain("refused");
  });
});
