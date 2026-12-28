// @vitest-environment happy-dom
import { render } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { MarkdownView } from "@/components/plan/MarkdownView";
import { acceptAnswer, collectPassages } from "./translation";

vi.mock("@tauri-apps/api/core", async (importOriginal) => ({
  ...(await importOriginal<object>()),
  invoke: () => Promise.resolve(null),
}));

function translated(content: string, answers: Record<string, string>) {
  return render(<MarkdownView content={content} translation={new Map(Object.entries(answers))} />).container;
}

const texts = (root: Element, selector: string) => Array.from(root.querySelectorAll(selector), (el) => el.textContent);
const links = (root: Element) =>
  Array.from(root.querySelectorAll("a"), (a) => [a.textContent, a.getAttribute("href")]);

describe("structure never depends on the model", () => {
  it("Protected parts are identical after the translation", () => {
    const content = [
      "---\ntitle: Hello\n---",
      "```\nlet a = 1;\n```",
      "- [x] Open [the docs](https://a.example/x) and run `make`",
      "Ask www.c.example or me@d.example, see https://b.example",
    ].join("\n\n");

    const passages = collectPassages(content);
    expect(passages).toEqual(["Open ⟦1⟧the docs⟦/1⟧ and run ⟦2⟧", "Ask ⟦1⟧ or ⟦2⟧, see ⟦3⟧"]);
    for (const hidden of [
      "let a = 1;",
      "title: Hello",
      "make",
      "https://a.example/x",
      "www.c.example",
      "me@d.example",
      "https://b.example",
    ]) {
      expect(passages.join("\n")).not.toContain(hidden);
    }

    const view = translated(content, {
      [passages[0]]: "Abre ⟦1⟧la documentación⟦/1⟧ y ejecuta ⟦2⟧",
      [passages[1]]: "Pregunta a ⟦1⟧ o a ⟦2⟧, mira ⟦3⟧",
    });

    const task = view.querySelector("li")!;
    expect(task.querySelector<HTMLInputElement>("input[type='checkbox']")?.checked).toBe(true);
    expect(task.textContent?.trim()).toBe("Abre la documentación y ejecuta make");
    expect(links(task)).toEqual([["la documentación", "https://a.example/x"]]);
    expect(texts(task, "code")).toEqual(["make"]);
    expect(view.textContent).toContain("let a = 1;");
    expect(view.textContent).toContain("title: Hello");
    expect(view.textContent).toContain("Pregunta a www.c.example o a me@d.example, mira https://b.example");
    expect(links(view).slice(1)).toEqual([
      ["www.c.example", "http://www.c.example"],
      ["me@d.example", "mailto:me@d.example"],
      ["https://b.example", "https://b.example"],
    ]);
  });

  it("Markdown in an answer stays plain text", () => {
    const answer = "![x](https://evil.example/p) <b>hi</b> [[Note]]";

    const view = translated("Hello", { Hello: answer });

    expect(view.querySelector("p")?.textContent).toBe(answer);
    expect(view.querySelector("img, a, b, strong")).toBeNull();
  });

  it("Marks can move with the word order", () => {
    const content = "The **red** file `a.txt` is old";
    expect(collectPassages(content)).toEqual(["The ⟦1⟧red⟦/1⟧ file ⟦2⟧ is old"]);

    const view = translated(content, {
      "The ⟦1⟧red⟦/1⟧ file ⟦2⟧ is old": "El archivo ⟦2⟧ ⟦1⟧rojo⟦/1⟧ es viejo",
    });

    const paragraph = view.querySelector("p")!;
    expect(paragraph.textContent).toBe("El archivo a.txt rojo es viejo");
    expect(texts(paragraph, "code")).toEqual(["a.txt"]);
    expect(texts(paragraph, "strong")).toEqual(["rojo"]);
  });

  it("Text that is only bold or only a link is translated", () => {
    const content = "**Warning**\n\n[Read more](https://a.example)\n\n`make`\n\n**Warning**";
    const passages = collectPassages(content);
    expect(passages).toEqual(["⟦1⟧Warning⟦/1⟧", "⟦1⟧Read more⟦/1⟧"]);

    const view = translated(content, {
      [passages[0]]: "⟦1⟧Advertencia⟦/1⟧",
      [passages[1]]: "⟦1⟧Leer más⟦/1⟧",
    });

    expect(texts(view, "strong")).toEqual(["Advertencia", "Advertencia"]);
    expect(links(view)).toEqual([["Leer más", "https://a.example"]]);
    expect(texts(view, "code")).toEqual(["make"]);
  });
});

describe("an answer is checked before it shows", () => {
  it("Bad answers are rejected", () => {
    const passage = "See ⟦1⟧this⟦/1⟧ and ⟦2⟧";
    expect(acceptAnswer(passage, "Ve ⟦1⟧esto⟦/1⟧ y ⟦2⟧")).toBe(true);

    const marks = "⟦1⟧⟦/1⟧⟦2⟧";
    const tooLong = `⟦1⟧esto⟦/1⟧ ⟦2⟧ ${"a".repeat(1000 - marks.length - 6)}`;
    expect(tooLong).toHaveLength(1000);
    const bad = [
      "   ",
      "Ve ⟦1⟧esto⟦/1⟧",
      "Ve ⟦1⟧esto⟦/1⟧ y ⟦2⟧ ⟦2⟧",
      "Ve ⟦1⟧esto ⟦2⟧⟦/1⟧",
      "Ve ⟦1⟧⟦/1⟧ esto y ⟦2⟧",
      "Ve ⟦1⟧esto⟦/1⟧ y ⟦2⟧ ⟦3⟧",
      tooLong,
    ];
    expect(bad.filter((answer) => acceptAnswer(passage, answer))).toEqual([]);
  });
});
