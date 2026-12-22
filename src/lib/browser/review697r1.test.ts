// @vitest-environment happy-dom
import { describe, expect, it } from "vitest";
import { createPage, type Page } from "./runtimeLoader";

const NAME = "__nergalConsole";

function refOf(page: Page, name: string): string {
  const snap = page.call("snapshot", {});
  const node = (snap.nodes as { ref: string; name: string }[]).find((n) => n.name === name);
  if (!node) throw new Error(`no node named ${name}`);
  return node.ref;
}

function sanitizeLikeTheEngine(page: Page, accepts: Record<string, RegExp>): void {
  const proto = page.window.HTMLInputElement.prototype;
  const original = Object.getOwnPropertyDescriptor(proto, "value");
  if (!original?.set || !original.get) throw new Error("no value accessor to wrap");
  Object.defineProperty(proto, "value", {
    configurable: true,
    get: original.get,
    set(this: HTMLInputElement, raw: string) {
      const rule = accepts[this.type];
      original.set?.call(this, rule && !rule.test(raw) ? "" : raw);
    },
  });
}

function typed(page: Page, html: string, text: string, opts: Record<string, unknown> = {}) {
  const input = page.document.getElementById("f") as HTMLInputElement;
  const events: string[] = [];
  for (const type of ["keydown", "keypress", "keyup", "beforeinput", "input", "change"]) {
    input.addEventListener(type, () => events.push(type));
  }
  const result = page.call("type", refOf(page, "Field"), text, opts);
  return { result, input, events, html };
}

describe("type on inputs whose engine drops invalid partial values", () => {
  const sanitizers = {
    number: /^-?\d+(\.\d+)?$/,
    date: /^\d{4}-\d{2}-\d{2}$/,
    time: /^\d{2}:\d{2}$/,
  };

  for (const [type, text, expected] of [
    ["number", "-1.5", "-1.5"],
    ["date", "2026-12-15", "2026-12-15"],
    ["time", "09:30", "09:30"],
  ] as const) {
    it(`${type} keeps the whole typed value`, () => {
      const page = createPage(`<label for="f">Field</label><input id="f" type="${type}">`);
      sanitizeLikeTheEngine(page, sanitizers);
      page.installRuntime();

      const { result, input, events } = typed(page, "", text);

      expect(result.ok).toBe(true);
      expect(input.value).toBe(expected);
      expect(events.filter((e) => e === "input")).toHaveLength(1);
      expect(events.filter((e) => e === "keydown")).toHaveLength(text.length);
    });
  }

  it("append writes the old value plus the new text in one step", () => {
    const page = createPage(`<label for="f">Field</label><input id="f" type="number" value="12">`);
    sanitizeLikeTheEngine(page, sanitizers);
    page.installRuntime();

    const { input, events } = typed(page, "", "3", { append: true });

    expect(input.value).toBe("123");
    expect(events.filter((e) => e === "input")).toHaveLength(1);
  });

  it("a plain text input still goes character by character", () => {
    const page = createPage(`<label for="f">Field</label><input id="f" type="text">`);
    page.installRuntime();

    const { input, events } = typed(page, "", "abc");

    expect(input.value).toBe("abc");
    expect(events.filter((e) => e === "input")).toHaveLength(3);
  });
});

describe("Enter outside a form", () => {
  it("is not an error once the page had its key events", () => {
    const page = createPage(`<label for="f">Chat</label><input id="f" type="text">`);
    page.installRuntime();
    const input = page.document.getElementById("f") as HTMLInputElement;
    const seen: string[] = [];
    input.addEventListener("keydown", () => seen.push("keydown"));

    const result = page.call("press", "Enter", refOf(page, "Chat"));

    expect(result.ok).toBe(true);
    expect(seen).toEqual(["keydown"]);
  });

  it("type with submit true still reports a missing form", () => {
    const page = createPage(`<label for="f">Chat</label><input id="f" type="text">`);
    page.installRuntime();

    const result = page.call("type", refOf(page, "Chat"), "hi", { submit: true });

    expect(result.ok).toBe(false);
    expect(result.error).toBe("not_actionable");
  });

  it("still submits when there is a form", () => {
    const page = createPage(`<form id="form"><label for="f">Chat</label><input id="f" type="text"></form>`);
    page.installRuntime();
    let submitted = 0;
    const form = page.document.getElementById("form") as HTMLFormElement;
    form.requestSubmit = () => {
      submitted += 1;
    };

    expect(page.call("press", "Enter", refOf(page, "Chat")).ok).toBe(true);
    expect(submitted).toBe(1);
  });
});

describe("page text across inline nodes", () => {
  it("adds no space between adjacent inline text", () => {
    const page = createPage(`<p>Hello <b>world</b>!</p>`);
    page.installRuntime();

    expect(page.call("snapshot", {}).text).toBe("Hello world!");
    expect(page.call("find", { text: "world!" }).met).toBe(true);
  });

  it("keeps a price split across spans together", () => {
    const page = createPage(`<p><span>$</span><span>12</span><span>.50</span></p>`);
    page.installRuntime();

    expect(page.call("snapshot", {}).text).toBe("$12.50");
    expect(page.call("find", { text: "$12.50" }).met).toBe(true);
  });

  it("still separates blocks", () => {
    const page = createPage(`<p>one</p><p>two</p><div>three</div>`);
    page.installRuntime();

    expect(page.call("snapshot", {}).text).toBe("one\ntwo\nthree");
  });
});

describe("recorder result cap", () => {
  function recorded(): Page {
    const page = createPage(`<p>x</p>`);
    page.installConsole(NAME);
    return page;
  }

  function capture(page: Page, value: unknown): string | undefined {
    const recorder = (page.window as unknown as Record<string, { capture(v: unknown): string | undefined }>)[NAME];
    return recorder.capture(value);
  }

  it("cuts to the limit plus one unit so the host can tell it was cut", () => {
    const page = recorded();

    const out = capture(page, "x".repeat(1_000_000));

    expect(out?.length).toBe(64 * 1024 + 1);
  });

  it("A page cannot inflate the result", () => {
    const page = recorded();
    const win = page.window as unknown as { JSON: JSON; String: StringConstructor };
    win.JSON.stringify = () => "hijacked";
    win.String.prototype.slice = () => "hijacked";
    const hostile = {
      get big() {
        return "g".repeat(5_000_000);
      },
    };

    const out = capture(page, hostile.big);

    expect(out?.length).toBe(64 * 1024 + 1);
    expect(out).not.toBe("hijacked");
  });

  it("passes a small value through as its JSON text", () => {
    expect(capture(recorded(), { a: [1, "b"] })).toBe('{"a":[1,"b"]}');
  });

  it("returns undefined for what JSON cannot hold", () => {
    expect(capture(recorded(), undefined)).toBeUndefined();
    expect(capture(recorded(), () => 1)).toBeUndefined();
  });

  it("rejects a circular value with the documented message", () => {
    const loop: Record<string, unknown> = {};
    loop.self = loop;

    expect(() => capture(recorded(), loop)).toThrow("the returned value cannot be serialized to JSON");
  });

  it("is not affected by a page that replaces JSON.stringify and slice afterwards", () => {
    const page = recorded();
    const win = page.window as unknown as { JSON: JSON; String: StringConstructor };
    win.JSON.stringify = () => "hijacked";
    win.String.prototype.slice = () => "hijacked";

    expect(capture(page, { ok: 1 })).toBe('{"ok":1}');
  });

  it("cannot be replaced or redefined by the page", () => {
    const page = recorded();

    expect(() => Object.defineProperty(page.window, NAME, { value: {} })).toThrow();
    expect(Object.isFrozen((page.window as unknown as Record<string, object>)[NAME])).toBe(true);
    expect(Object.keys(page.window)).not.toContain(NAME);
  });
});

describe("console read bound", () => {
  function recorder(page: Page) {
    return (page.window as unknown as Record<string, { bound(t: unknown): string; readCapped(...a: unknown[]): string }>)[NAME];
  }

  it("cuts a huge text to a truncated empty read", () => {
    const page = createPage(`<p>x</p>`);
    page.installConsole(NAME);

    const out = JSON.parse(recorder(page).bound("x".repeat(5_000_000)));

    expect(out).toMatchObject({ ok: true, entries: [], truncated: true });
  });

  it("is unaffected by a page that replaces JSON.stringify", () => {
    const page = createPage(`<p>x</p>`);
    page.installConsole(NAME);
    page.window.console.log("a");
    (page.window as unknown as { JSON: JSON }).JSON.stringify = () => "x".repeat(5_000_000);

    const out = JSON.parse(recorder(page).readCapped(0, null, 50));

    expect(out.entries).toHaveLength(1);
    expect(out.truncated).toBeUndefined();
  });

  it("keeps the 200 by 500 read under the console limit", () => {
    const page = createPage(`<p>x</p>`);
    page.installConsole(NAME);
    for (let i = 0; i < 200; i += 1) page.window.console.log("y".repeat(500));

    expect(JSON.parse(recorder(page).readCapped(0, null, 200)).entries).toHaveLength(200);
  });
});
