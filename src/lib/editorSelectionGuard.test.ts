// @vitest-environment happy-dom
import { beforeAll, beforeEach, expect, it } from "vitest";
import { installEditorSelectionGuard } from "./editorSelectionGuard";

const find = (selector: string) => document.querySelector<HTMLElement>(selector)!;

function caretIn(selector: string) {
  document.getSelection()!.collapse(find(selector).firstChild, 1);
}

beforeAll(installEditorSelectionGuard);

beforeEach(() => {
  document.body.innerHTML = `
    <div class="cm-editor"><div class="cm-content" contenteditable="true" tabindex="0">text</div></div>
    <div id="rich" contenteditable="true" tabindex="0">rich</div>
    <div id="picker" tabindex="-1">picker</div>`;
});

it("Keys never reach an editor that lost the focus", () => {
  find(".cm-content").focus();
  caretIn(".cm-content");

  find("#picker").focus();

  expect(document.getSelection()!.rangeCount).toBe(0);
});

it("the focus that enters the editor keeps its selection", () => {
  caretIn(".cm-content");

  find(".cm-content").focus();

  expect(document.getSelection()!.rangeCount).toBe(1);
});

it("a rich text editor keeps its selection for its toolbar", () => {
  find("#rich").focus();
  caretIn("#rich");

  find("#picker").focus();

  expect(document.getSelection()!.rangeCount).toBe(1);
});
