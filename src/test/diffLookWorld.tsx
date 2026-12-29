export const codes = (root: ParentNode = document) =>
  [...root.querySelectorAll<HTMLElement>("[data-diff-code]")];

const joined = (root: ParentNode, selector: string) =>
  [...root.querySelectorAll(selector)].map((el) => el.textContent).join("");

export const markedText = (code: HTMLElement) => joined(code, "[data-diff-word]");

export const tokenText = (code: HTMLElement, token: string) => joined(code, `[data-syntax="${token}"]`);

export const syntaxSpans = (root: ParentNode = document) =>
  [...root.querySelectorAll<HTMLElement>("[data-syntax]")];
