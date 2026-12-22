import { describe, expect, it, vi } from "vitest";
import { captureFocus, type FocusableElement } from "./focusRestore";

function element(kind: "terminal" | "find" | "other") {
  const focus = vi.fn();
  const el: FocusableElement = {
    tagName: kind === "terminal" ? "TEXTAREA" : kind === "find" ? "INPUT" : "BODY",
    focus,
    getAttribute: (name) => (name === "aria-label" && kind === "terminal" ? "Terminal input" : null),
    closest: (selector) => (selector === "[data-terminal-find]" && kind === "find" ? el : null),
  };
  return { el, focus };
}

describe("captureFocus", () => {
  it("restores the terminal textarea that was active, not another one", () => {
    const active = element("terminal");
    const other = element("terminal");
    const restore = captureFocus({ activeElement: active.el });

    restore();

    expect(active.focus).toHaveBeenCalledTimes(1);
    expect(other.focus).not.toHaveBeenCalled();
  });

  it("restores the find input", () => {
    const find = element("find");
    captureFocus({ activeElement: find.el })();
    expect(find.focus).toHaveBeenCalledTimes(1);
  });

  it("Toast keeps the focus where it was", () => {
    const terminal = element("terminal");
    const find = element("find");
    captureFocus({ activeElement: terminal.el })();
    captureFocus({ activeElement: find.el })();
    expect(terminal.focus).toHaveBeenCalledTimes(1);
    expect(find.focus).toHaveBeenCalledTimes(1);
  });

  it("returns a no-op over the body or any other element", () => {
    const body = element("other");
    captureFocus({ activeElement: body.el })();
    captureFocus({ activeElement: null })();
    expect(body.focus).not.toHaveBeenCalled();
  });

  it("can run the restore twice without error", () => {
    const active = element("terminal");
    const restore = captureFocus({ activeElement: active.el });

    expect(() => {
      restore();
      restore();
    }).not.toThrow();
    expect(active.focus).toHaveBeenCalledTimes(2);
  });
});
