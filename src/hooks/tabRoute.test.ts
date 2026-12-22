// @vitest-environment happy-dom
import { afterEach, describe, expect, it } from "vitest";
import { NATIVE_TAB_ATTR, tabRoute } from "./tabRoute";

function mount(html: string): HTMLElement {
  const root = document.createElement("div");
  root.innerHTML = html;
  document.body.appendChild(root);
  return root;
}

afterEach(() => {
  document.body.innerHTML = "";
});

describe("The dialog opens with no ring on its body", () => {
  it("leaves Tab native for the body of a dialog marked for native Tab", () => {
    const root = mount(`<div role="dialog" ${NATIVE_TAB_ATTR}><div id="body" tabindex="0">prompt</div></div>`);
    expect(tabRoute(root.querySelector("#body"))).toBe("native");
  });

  it("leaves Tab native for the marked dialog content itself", () => {
    const root = mount(`<div id="content" role="dialog" ${NATIVE_TAB_ATTR}></div>`);
    expect(tabRoute(root.querySelector("#content"))).toBe("native");
  });

  it("still sends Tab to the terminal from the terminal zone", () => {
    const root = mount(`<div data-focus-zone="terminal"><textarea id="t"></textarea></div>`);
    expect(tabRoute(root.querySelector("#t"))).toBe("terminal");
  });

  it("still sends Tab to the quake shell from the quake zone", () => {
    const root = mount(`<div data-focus-zone="quake"><textarea id="q"></textarea></div>`);
    expect(tabRoute(root.querySelector("#q"))).toBe("quake");
  });

  it("keeps native Tab in text inputs, the find bar and the worktree gate", () => {
    const root = mount(
      `<input id="i" /><div data-terminal-find><button id="f"></button></div>` +
        `<div data-focus-zone="worktree-gate"><button id="g"></button></div>`,
    );
    expect(tabRoute(root.querySelector("#i"))).toBe("native");
    expect(tabRoute(root.querySelector("#f"))).toBe("native");
    expect(tabRoute(root.querySelector("#g"))).toBe("native");
  });

  it("consumes Tab outside every exemption, including an unmarked dialog", () => {
    const root = mount(`<div role="dialog"><button id="b"></button></div><div id="panel" tabindex="0"></div>`);
    expect(tabRoute(root.querySelector("#b"))).toBe("consume");
    expect(tabRoute(root.querySelector("#panel"))).toBe("consume");
    expect(tabRoute(null)).toBe("consume");
  });
});
