// @vitest-environment happy-dom
import { describe, expect, it } from "vitest";
import { createPage, type Page } from "./runtimeLoader";

function refOf(page: Page, name: string): string {
  const snap = page.call("snapshot", {});
  const node = (snap.nodes as { ref: string; name: string }[]).find((n) => n.name === name);
  if (!node) throw new Error(`no node named ${name}`);
  return node.ref;
}

const FILE = { name: "report.pdf", mime: "application/pdf", b64: btoa("pdf-bytes") };

describe("attachFiles", () => {
  it("sets the files on the input and fires input and change", () => {
    const page = createPage('<label>Upload <input id="f" type="file"></label>');
    page.installRuntime();
    const input = page.document.getElementById("f") as HTMLInputElement;
    const events: string[] = [];
    input.addEventListener("input", () => events.push("input"));
    input.addEventListener("change", () => events.push("change"));

    const result = page.call("attachFiles", refOf(page, "Upload"), [FILE]);

    expect(result.ok).toBe(true);
    expect(result.attached).toBe(1);
    expect(input.files?.length).toBe(1);
    expect(input.files?.[0].name).toBe("report.pdf");
    expect(events).toEqual(["input", "change"]);
  });

  it("reports what the page holds, not what was sent", () => {
    const page = createPage('<label>Upload <input id="f" type="file"></label>');
    page.installRuntime();
    const input = page.document.getElementById("f") as HTMLInputElement;
    Object.defineProperty(input, "files", { configurable: true, get: () => ({ length: 0 }), set() {} });

    const result = page.call("attachFiles", refOf(page, "Upload"), [FILE]);

    expect(result.attached).toBe(0);
  });

  it("refuses an element that is not a file input", () => {
    const page = createPage('<label>Name <input id="t" type="text"></label>');
    page.installRuntime();

    const result = page.call("attachFiles", refOf(page, "Name"), [FILE]);

    expect(result.ok).toBe(false);
    expect(result.error).toBe("no_file_chooser");
  });
});

describe("rect", () => {
  it("measures the document width next to its height", () => {
    const page = createPage("<p>hello</p>");
    page.installRuntime();

    const result = page.call("rect", null);

    expect(result.ok).toBe(true);
    expect(typeof result.scrollWidth).toBe("number");
    expect(typeof result.scrollHeight).toBe("number");
  });
});
