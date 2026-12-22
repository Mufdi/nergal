// @vitest-environment happy-dom
import { describe, expect, it } from "vitest";
import { createPage, type Page } from "./runtimeLoader";

interface Node {
  ref: string;
  role: string;
  name: string;
}

function nodes(html: string): Node[] {
  const page: Page = createPage(html);
  page.installRuntime();
  const snap = page.call("snapshot", {});
  expect(snap.ok).toBe(true);
  return snap.nodes as Node[];
}

describe("Draggable items get refs", () => {
  it("Draggable items get refs", () => {
    const list = nodes(
      `<ul><li draggable="true">First</li><li draggable="true">Second</li><li draggable="true">Third</li></ul>`,
    );
    expect(list.map((n) => [n.role, n.name])).toEqual([
      ["listitem", "First"],
      ["listitem", "Second"],
      ["listitem", "Third"],
    ]);
    expect(new Set(list.map((n) => n.ref)).size).toBe(3);
  });

  it("a draggable div is a generic node named by its text", () => {
    const list = nodes(`<div draggable="true">Card</div>`);
    expect(list.map((n) => [n.role, n.name])).toEqual([["generic", "Card"]]);
  });

  it("a plain paragraph gives no node", () => {
    expect(nodes(`<p>Just text</p>`)).toEqual([]);
  });

  it("a link stays a link without the attribute", () => {
    const list = nodes(`<a href="/x">Go</a>`);
    expect(list.map((n) => [n.role, n.name])).toEqual([["link", "Go"]]);
  });

  it("a list item without the attribute gives no node", () => {
    expect(nodes(`<ul><li>Plain</li></ul>`)).toEqual([]);
  });

  it("draggable false gives no node", () => {
    expect(nodes(`<ul><li draggable="false">Fixed</li></ul>`)).toEqual([]);
  });
});
