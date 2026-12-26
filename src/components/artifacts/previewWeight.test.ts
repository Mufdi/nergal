// @vitest-environment happy-dom
import { describe, expect, it } from "vitest";
import { MAX_REFERENCED_ELEMENTS, tooHeavyToPreview } from "./previewWeight";

/// `levels` groups; each one draws the previous group ten times.
function nested(levels: number, attribute = "href"): string {
  let groups = '<g id="g0"><rect width="1" height="1"/></g>';
  for (let i = 1; i <= levels; i++) groups += `<g id="g${i}">${`<use ${attribute}="#g${i - 1}"/>`.repeat(10)}</g>`;
  return `<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink"><defs>${groups}</defs><use ${attribute}="#g${levels}"/></svg>`;
}

const sprite = (uses: number) =>
  `<svg><symbol id="i"><path d="M0 0"/><path d="M1 1"/></symbol></svg>${'<svg><use href="#i"/></svg>'.repeat(uses)}`;

describe("tooHeavyToPreview", () => {
  it("refuses groups that multiply, with either link attribute", () => {
    expect(tooHeavyToPreview(nested(9))).toBe(true);
    expect(tooHeavyToPreview(nested(9, "xlink:href"))).toBe(true);
  });

  it("accepts a small nesting and an icon sprite used many times", () => {
    expect(tooHeavyToPreview(nested(2))).toBe(false);
    expect(tooHeavyToPreview(sprite(1000))).toBe(false);
  });

  it("counts what each reference draws, up to the limit", () => {
    expect(tooHeavyToPreview(sprite(Math.floor(MAX_REFERENCED_ELEMENTS / 3)))).toBe(false);
    expect(tooHeavyToPreview(sprite(Math.floor(MAX_REFERENCED_ELEMENTS / 3) + 1))).toBe(true);
  });

  it("measures a declarative shadow root", () => {
    expect(tooHeavyToPreview(`<div><template shadowrootmode="open">${nested(9)}</template></div>`)).toBe(true);
  });

  it("ends on a reference cycle and on a long chain", () => {
    expect(tooHeavyToPreview('<svg><g id="a"><use href="#b"/></g><g id="b"><use href="#a"/></g></svg>')).toBe(false);
    const chain = Array.from({ length: 5000 }, (_, i) => `<g id="c${i}"><use href="#c${i + 1}"/></g>`).join("");
    expect(tooHeavyToPreview(`<svg>${chain}</svg>`)).toBe(true);
  });

  it("refuses an SVG image that holds references, in every encoding", () => {
    const images = [
      `data:image/svg+xml;base64,${btoa(nested(9))}`,
      `data:image/svg+xml,${encodeURIComponent(nested(9))}`,
      `data:image/svg+xml;utf8,${nested(9).replaceAll('"', "'")}`.replaceAll("#", "%23"),
    ];
    for (const image of images) {
      expect(tooHeavyToPreview(`<img src="${image}">`), image.slice(0, 40)).toBe(true);
      expect(tooHeavyToPreview(`<style>body{background:url("${image}")}</style>`), image.slice(0, 40)).toBe(true);
    }
  });

  it("accepts plain SVG images and other data images", () => {
    const icon = '<svg xmlns="http://www.w3.org/2000/svg"><path d="M0 0"/></svg>';
    expect(tooHeavyToPreview(`<img src="data:image/svg+xml;base64,${btoa(icon)}"><img src="data:image/png;base64,AAAA">`)).toBe(false);
    expect(tooHeavyToPreview(`<style>i{background:url("data:image/svg+xml,${encodeURIComponent(icon)}")}</style>`)).toBe(false);
  });
});
