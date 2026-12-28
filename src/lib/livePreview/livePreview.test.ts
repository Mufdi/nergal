// @vitest-environment happy-dom
// The `cm-lp-*` classes these tests read are the styling contract of the extension.
import { EditorSelection } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { fireEvent } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { cursorOnLine, lines, mount, pressAt, styled, texts, type } from "./harness";

const withoutWidget = (line: HTMLElement, name: string) => {
  const copy = line.cloneNode(true) as HTMLElement;
  copy.querySelector(`.cm-lp-${name}`)?.remove();
  return copy.textContent?.trim();
};

it("Symbols follow the cursor", () => {
  const { view, errors } = mount("## T\n**b**\nend");
  const shown = () => texts(view).slice(0, 2);

  cursorOnLine(view, 3);
  expect(shown()).toEqual(["T", "b"]);
  cursorOnLine(view, 1);
  expect(shown()).toEqual(["## T", "b"]);
  view.dispatch({ selection: EditorSelection.range(0, view.state.doc.line(2).to) });
  expect(shown()).toEqual(["## T", "**b**"]);

  expect(lines(view)[0].classList).toContain("cm-lp-h2");
  expect(errors).toEqual([]);
});

describe("A press does not move the text", () => {
  it.each([
    ["a mouse release", (target: Element) => fireEvent.mouseUp(target, { button: 0 })],
    ["a move without buttons", (target: Element) => fireEvent.mouseMove(target, { buttons: 0 })],
    ["a key", (target: Element) => fireEvent.keyDown(target, { key: "Shift", code: "ShiftLeft" })],
  ])("until %s", (_name, release) => {
    const { view, errors } = mount("## T\n\nend");
    cursorOnLine(view, 3);

    const target = pressAt(view, 3);
    expect(view.state.selection.main.head).toBe(3);
    expect(texts(view)[0]).toBe("T");

    release(target);
    expect(texts(view)[0]).toBe("## T");
    expect(errors).toEqual([]);
  });
});

it("A long note styles only what shows", () => {
  const doc = Array.from({ length: 20_000 }, (_, i) => `## H${i + 1}`).join("\n");
  const { view, errors } = mount(doc);

  // CodeMirror draws only the viewport anyway, so the decorations themselves are counted.
  let styledLines = 0;
  for (const source of view.state.facet(EditorView.decorations)) {
    const set = typeof source === "function" ? source(view) : source;
    set.between(0, view.state.doc.length, (_from, _to, deco) => {
      if (/cm-lp-h2/.test(deco.spec.class ?? deco.spec.attributes?.class ?? "")) styledLines += 1;
    });
  }

  expect(styledLines).toBeGreaterThan(0);
  expect(styledLines).toBeLessThan(200);
  expect(errors).toEqual([]);
});

it("Inline constructs", () => {
  const { view, errors } = mount("**b** *i* ~~s~~ `x*y`\nend");
  cursorOnLine(view, 2);

  expect(texts(view)[0]).toBe("b i s x*y");
  expect(styled(view, "strong")).toEqual(["b"]);
  expect(styled(view, "em")).toEqual(["i"]);
  expect(styled(view, "strike")).toEqual(["s"]);
  expect(styled(view, "code")).toEqual(["x*y"]);
  expect(errors).toEqual([]);
});

it("Block constructs", () => {
  const { view, errors } = mount("- a\n1. c\n- [ ] t\n- [x] d\n> q\n\n---\nend");
  cursorOnLine(view, 8);
  const [bullet, ordered, open, done, quote, , rule] = lines(view);

  expect([bullet, ordered, quote].map((line) => line.textContent)).toEqual(["• a", "1. c", "q"]);
  expect(quote.classList).toContain("cm-lp-quote");
  expect(open.querySelector(".cm-lp-task")?.getAttribute("data-checked")).toBe("false");
  expect(done.querySelector(".cm-lp-task")?.getAttribute("data-checked")).toBe("true");
  expect([withoutWidget(open, "task"), withoutWidget(done, "task")]).toEqual(["t", "d"]);
  expect(rule.querySelector(".cm-lp-hr")).not.toBeNull();
  expect(withoutWidget(rule, "hr")).toBe("");
  expect(errors).toEqual([]);
});

it("Fenced code", () => {
  const { view, errors } = mount("```js\n**x**\n```\nend");
  cursorOnLine(view, 4);
  const block = lines(view).slice(0, 3);

  expect(block.map((line) => line.textContent)).toEqual(["js", "**x**", ""]);
  expect(block.map((line) => line.classList.contains("cm-lp-codeblock"))).toEqual([true, true, true]);
  expect(styled(view, "strong")).toEqual([]);
  expect(errors).toEqual([]);
});

it("Links show their text", () => {
  const { view, errors } = mount(
    "[site](https://x.example) [[Note|Alias]] [[Note]] [foo]\n" +
      "[two\nlines](https://x.example)\n" +
      "`[[c]]` https://y.example/b.\nend",
  );
  cursorOnLine(view, 5);

  expect(texts(view).slice(0, 4)).toEqual([
    "site Alias Note [foo]",
    "[two",
    "lines](https://x.example)",
    "[[c]] https://y.example/b.",
  ]);
  expect(styled(view, "link")).toEqual(["site", "Alias", "Note", "https://y.example/b"]);
  const tooltip = view.contentDOM.querySelector(".cm-lp-link")?.closest("[title]")?.getAttribute("title");
  expect(tooltip).toContain("https://x.example");
  expect(tooltip).toContain("Ctrl+click to open");
  expect(errors).toEqual([]);
});

describe("An underline that is being typed", () => {
  it.each([
    ["-", "cm-lp-h2"],
    ["=", "cm-lp-h1"],
  ])("with %s", (mark, heading) => {
    const { view, errors } = mount("text\n");
    view.dispatch({ selection: EditorSelection.cursor(view.state.doc.length) });

    type(view, mark);
    expect(lines(view)[0].className).not.toMatch(/cm-lp-h\d/);
    cursorOnLine(view, 1);
    expect(lines(view)[0].classList).toContain(heading);
    expect(errors).toEqual([]);
  });
});

it("An image is not loaded", () => {
  const { view, errors } = mount("![alt](https://r.example/i.png)\nend");
  cursorOnLine(view, 2);

  expect(texts(view)[0]).toBe("alt");
  // CodeMirror adds its own empty `img` buffers around widgets.
  expect(view.contentDOM.querySelectorAll("img:not(.cm-widgetBuffer)")).toHaveLength(0);
  expect(errors).toEqual([]);
});
