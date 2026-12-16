// @vitest-environment happy-dom
import { describe, expect, it } from "vitest";
import consoleBody from "../../../src-tauri/src/browser_agent/console_body.js?raw";
import evaluateBody from "../../../src-tauri/src/browser_agent/evaluate_body.js?raw";
import { createPage, type Page } from "./runtimeLoader";

const NAME = "__nergalConsole";
const MIB = 1024 * 1024;

type Recorder = {
  take(id: number): string;
  keep(id: number, text: string | undefined): void;
};

const AsyncFunction = Object.getPrototypeOf(async () => 0).constructor as new (
  ...a: string[]
) => (...a: unknown[]) => Promise<unknown>;

function recorded(): Page {
  const page = createPage(`<p>x</p>`);
  page.installConsole(NAME);
  return page;
}

function recorder(page: Page): Recorder {
  return (page.window as unknown as Record<string, Recorder>)[NAME];
}

function runConsole(page: Page): string {
  const body = consoleBody.replace("__NERGAL_LEVEL__", "null");
  const fn = new Function("window", "after", "level", "limit", body) as (...a: unknown[]) => string;
  return fn(page.window, 0, undefined, 50);
}

async function runEvaluate(page: Page, id: number, code: string): Promise<unknown> {
  const body = evaluateBody.replace("__NERGAL_AGENT_CODE__", code);
  return new AsyncFunction("window", "__nergalId", body)(page.window, id);
}

describe("the console fallback", () => {
  it("is a constant, so a page toJSON on every object cannot inflate it", () => {
    const page = recorded();
    page.window.console.log("kept");
    const proto = page.window.Object.prototype as unknown as { toJSON?: () => string };
    proto.toJSON = () => "A".repeat(2_000_000);

    const out = runConsole(page);
    delete proto.toJSON;

    expect(out.length).toBeLessThan(MIB);
    expect(JSON.parse(out).truncated).toBe(true);
  });
});

describe("the evaluate body hands its result to the recorder", () => {
  it("returns a constant, whatever the code returned", async () => {
    const page = recorded();

    const completion = await runEvaluate(page, 4, `return "B".repeat(3000000)`);

    expect(completion).toBe(0);
  });

  it("keeps the capped value under its call id and gives it up once", async () => {
    const page = recorded();

    await runEvaluate(page, 4, `return { a: 1 }`);

    expect(recorder(page).take(4)).toBe('v{"a":1}');
    expect(recorder(page).take(4)).toBe("x");
  });

  it("keeps each concurrent call apart", async () => {
    const page = recorded();

    await Promise.all([runEvaluate(page, 1, `return 1`), runEvaluate(page, 2, `return 2`)]);

    expect(recorder(page).take(2)).toBe("v2");
    expect(recorder(page).take(1)).toBe("v1");
  });

  it("marks an undefined result", async () => {
    const page = recorded();

    await runEvaluate(page, 5, `return undefined`);

    expect(recorder(page).take(5)).toBe("u");
  });

  it("keeps the error text under the same id, cut to 4 KiB", async () => {
    const page = recorded();

    await runEvaluate(page, 6, `throw new Error("E".repeat(1000000))`);

    const taken = recorder(page).take(6);
    expect(taken[0]).toBe("e");
    expect(taken.length).toBeLessThanOrEqual(4097);
    expect(taken.startsWith("escript error: ")).toBe(true);
  });

  it("forgets the oldest results beyond a small bound", async () => {
    const page = recorded();

    for (let id = 1; id <= 20; id += 1) await runEvaluate(page, id, `return ${id}`);

    expect(recorder(page).take(1)).toBe("x");
    expect(recorder(page).take(20)).toBe("v20");
  });

  it("is not redirected by a page that replaces Promise.prototype.then", async () => {
    const page = recorded();
    const proto = page.window.Promise.prototype as unknown as { then: unknown };
    const original = proto.then as (...a: unknown[]) => unknown;
    proto.then = function (this: unknown, ok: (v: unknown) => unknown) {
      return original.call(this, () => ok("C".repeat(3_000_000)));
    };

    await runEvaluate(page, 8, `return 7`);
    proto.then = original;

    expect(recorder(page).take(8)).toBe("v7");
  });
});

describe("type on a field that normalizes the written value", () => {
  function typed(inputType: string, written: string, normalized: string) {
    const page = createPage(`<label for="f">Field</label><input id="f" type="${inputType}">`);
    const proto = page.window.HTMLInputElement.prototype;
    const original = Object.getOwnPropertyDescriptor(proto, "value");
    if (!original?.set || !original.get) throw new Error("no value accessor");
    Object.defineProperty(proto, "value", {
      configurable: true,
      get: original.get,
      set(this: HTMLInputElement, raw: string) {
        original.set?.call(this, raw === written ? normalized : raw);
      },
    });
    page.installRuntime();
    const snap = page.call("snapshot", {});
    const node = (snap.nodes as { ref: string; name: string }[]).find((n) => n.name === "Field");
    if (!node) throw new Error("no node");
    return page.call("type", node.ref, written, {});
  }

  it("counts a datetime-local that lost its seconds as accepted", () => {
    expect(typed("datetime-local", "2026-12-16T10:00:00", "2026-12-16T10:00").ok).toBe(true);
  });

  it("counts a time that lost its seconds as accepted", () => {
    expect(typed("time", "10:00:00", "10:00").ok).toBe(true);
  });

  it("still refuses a write that leaves the field empty", () => {
    const result = typed("datetime-local", "not a date", "");

    expect(result.ok).toBe(false);
    expect(result.error).toBe("not_actionable");
  });

  it("still lets an empty write clear a filled field", () => {
    const page = createPage(`<label for="f">Field</label><input id="f" type="time" value="10:00">`);
    page.installRuntime();
    const snap = page.call("snapshot", {});
    const node = (snap.nodes as { ref: string; name: string }[]).find((n) => n.name === "Field");
    if (!node) throw new Error("no node");

    expect(page.call("type", node.ref, "", {}).ok).toBe(true);
  });
});
