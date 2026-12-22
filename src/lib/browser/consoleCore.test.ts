// @vitest-environment happy-dom
import { describe, expect, it, vi } from "vitest";
import { createPage, type Page } from "./runtimeLoader";

interface Entry {
  id: number;
  level: string;
  text: string;
}

function recorded(): Page {
  const page = createPage(`<p>page</p>`);
  page.installConsole();
  return page;
}

function entries(result: Record<string, unknown>): Entry[] {
  return result.entries as Entry[];
}

describe("console recorder", () => {
  it("Messages and errors are captured", () => {
    const page = recorded();
    const pageOnError = vi.fn();
    page.window.onerror = pageOnError;
    page.window.console.log("a");
    page.window.console.warn("b");
    page.window.dispatchEvent(
      new page.window.ErrorEvent("error", { message: "Uncaught Error: boom", error: new Error("boom") }),
    );
    const list = entries(page.readConsole());
    expect(list.map((e) => [e.id, e.level])).toEqual([
      [1, "log"],
      [2, "warn"],
      [3, "error"],
    ]);
    expect(list[0].text).toBe("a");
    expect(list[1].text).toBe("b");
    expect(list[2].text).toContain("boom");
    expect(pageOnError).toHaveBeenCalledTimes(1);
  });

  it("Cursor and level filter", () => {
    const page = recorded();
    const { console: c } = page.window;
    c.log("one");
    c.error("two");
    c.log("three");
    c.error("four");
    c.log("five");
    const result = page.readConsole(2, "error");
    expect(entries(result).map((e) => e.id)).toEqual([4]);
    expect(result.next).toBe(5);
  });

  it("Ring and text limits", () => {
    const page = recorded();
    const text = "x".repeat(600);
    for (let i = 0; i < 250; i += 1) page.window.console.log(text);
    const list = entries(page.readConsole(0, null, 200));
    expect(list).toHaveLength(200);
    expect(list[0].id).toBe(51);
    expect(list.every((e) => e.text.length === 500)).toBe(true);
  });

  it("New document resets the buffer", () => {
    const page = recorded();
    for (let i = 0; i < 5; i += 1) page.window.console.log(`first ${i}`);
    const before = page.readConsole();
    expect(entries(before)[entries(before).length - 1]?.id).toBe(5);

    page.navigate(`<p>next</p>`);
    for (let i = 0; i < 7; i += 1) page.window.console.log(`second ${i}`);
    const after = page.readConsole(5);
    expect(after.document).not.toBe(before.document);
    expect(entries(after).map((e) => [e.id, e.text])).toEqual([
      [6, "second 5"],
      [7, "second 6"],
    ]);
  });

  it("Page cannot replace the console recorder", () => {
    const page = recorded();
    const name = "c0ffee00c0ffee00";
    const win = page.window as unknown as Record<string, unknown>;
    try {
      win[name] = { read: () => '{"forged":true}' };
    } catch {
      // a throwing assignment is as good as an ignored one
    }
    try {
      Object.defineProperty(win, name, { value: { read: () => '{"forged":true}' } });
    } catch {
      // redefinition of a non-configurable property throws
    }
    page.window.console.log("still here");
    const result = page.readConsole();
    expect("forged" in result).toBe(false);
    expect(entries(result).map((e) => e.text)).toEqual(["still here"]);
  });
});
