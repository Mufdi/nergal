// @vitest-environment happy-dom
import { EditorSelection } from "@codemirror/state";
import { expect, it, vi } from "vitest";
import { markdownLinkClicks } from ".";
import { live, mount } from "./harness";

const LONG = Array.from({ length: 20_000 }, (_, i) => `## H${i + 1} **b** [l](https://x.example)`).join("\n");

const DOCUMENTS = [
  ["empty", ""],
  ["headings", "# a\n## b\n###### c\nsetext\n---\nother\n===\n#\n## "],
  ["nested emphasis", "***a** b* ~~**c _d_**~~ `*e*`"],
  ["lists", "- a\n  - b\n    1. c\n* d\n+ e\n-\n1."],
  ["tasks", "- [ ] t\n- [x] d\n- [X] e\n- [ ]\n1. [ ] f"],
  ["quotes", "> a\n> > b\n> - c\n> ## d\n>"],
  ["fences", "```js\n**x**\n```\n~~~\ny\n~~~\n```\nnever closed"],
  ["links", "[a](https://x.example \"t\") <https://y.example> https://z.example ![i](p.png)\n[two\nlines](u)\n[a](\nu) [r][ref]\n\n[ref]: https://x.example"],
  ["wikilinks", "[[Note]] [[Note#h|A]] [[Note^b]] \\[[no]] [[]] [[open"],
  ["unclosed constructs", "**a\n*b\n~~c\n`d\n[e](\n![f\n<div>\n| a | b |\n|---|"],
  ["crlf", "## a\r\n**b**\r\n- [ ] c\r\n```\r\nd\r\n```"],
  ["emoji", "## 👩‍👩‍👧 **🎉** [ñ](https://x.example/é) 😀\n- 🧪"],
  ["rules", "---\n\n***\n___"],
  ["a 20,000-line note", LONG],
] as const;

it.each(DOCUMENTS)("viewing never changes the text: %s", (_name, doc) => {
  const openHref = vi.fn();
  const openWikilink = vi.fn();
  const { view, errors, changes } = mount(doc, [live(), markdownLinkClicks({ openHref, openWikilink })]);
  const before = view.state.doc.toString();
  const { length } = view.state.doc;
  const places =
    length < 500
      ? Array.from({ length: length + 1 }, (_, i) => i)
      : [0, 1, Math.floor(length / 2), length - 1, length];

  for (const anchor of places) view.dispatch({ selection: EditorSelection.cursor(anchor), scrollIntoView: true });
  view.dispatch({ selection: EditorSelection.range(0, length) });

  expect(view.state.doc.toString()).toBe(before);
  expect(changes).toEqual([]);
  expect(errors).toEqual([]);
  expect([openHref.mock.calls, openWikilink.mock.calls]).toEqual([[], []]);
});
