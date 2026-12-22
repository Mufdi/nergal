// @vitest-environment happy-dom
import { describe, expect, it, vi } from "vitest";
import { STUB_BOX, createPage, runtimeCallBody, type Page } from "./runtimeLoader";

interface Node {
  ref: string;
  role: string;
  name: string;
  value?: string;
}

function ready(html: string): Page {
  const page = createPage(html);
  page.installRuntime();
  return page;
}

function nodes(page: Page): Node[] {
  const snap = page.call("snapshot", {});
  expect(snap.ok).toBe(true);
  return snap.nodes as Node[];
}

function refOf(page: Page, name: string): string {
  const node = nodes(page).find((n) => n.name === name);
  if (!node) throw new Error(`no node named ${name}`);
  return node.ref;
}

function el<T extends HTMLElement>(page: Page, id: string): T {
  return page.document.getElementById(id) as T;
}

function record(target: EventTarget, types: string[]): Event[] {
  const seen: Event[] = [];
  for (const type of types) target.addEventListener(type, (e) => seen.push(e));
  return seen;
}

describe("page snapshot", () => {
  it("Form page snapshot", () => {
    const page = ready(
      `<label for="n">Name</label><input id="n" type="text">
       <label for="r">Role</label><select id="r"><option>Admin</option></select>
       <button>Submit</button>`,
    );
    const list = nodes(page);
    expect(list.map((n) => [n.role, n.name])).toEqual([
      ["textbox", "Name"],
      ["combobox", "Role"],
      ["button", "Submit"],
    ]);
    expect(new Set(list.map((n) => n.ref)).size).toBe(3);
  });

  it("Accessible name follows aria-labelledby, aria-label, label, placeholder, text", () => {
    const page = ready(
      `<span id="x">X</span>
       <label for="i1">L1</label><input id="i1" aria-label="A" aria-labelledby="x" placeholder="P1">
       <label for="i2">L2</label><input id="i2" aria-label="A" placeholder="P2">
       <label for="i3">L3</label><input id="i3" placeholder="P3">
       <input id="i4" placeholder="P4">
       <button>Go</button>`,
    );
    expect(nodes(page).map((n) => n.name)).toEqual(["X", "A", "L3", "P4", "Go"]);
  });

  it("Snapshot carries page text", () => {
    const page = ready(`<p>Order 4411 shipped</p><button>Go</button>`);
    expect(page.call("snapshot", {}).text as string).toContain("Order 4411 shipped");
    const without = page.call("snapshot", { text: false });
    expect(without.ok).toBe(true);
    expect("text" in without).toBe(false);
  });

  it("Refs are stable within a document", () => {
    const page = ready(`<button>One</button><a href="/two">Two</a>`);
    const first = nodes(page).map((n) => [n.name, n.ref]);
    const second = nodes(page).map((n) => [n.name, n.ref]);
    expect(second).toEqual(first);
  });

  it("Hidden elements are left out", () => {
    const page = ready(
      `<button style="display:none">Gone</button>
       <a href="/hid" style="visibility:hidden">Hidden</a>
       <button>Shown</button>`,
    );
    expect(nodes(page).map((n) => n.name)).toEqual(["Shown"]);
  });

  it("Node limit", () => {
    const links = Array.from({ length: 500 }, (_, i) => `<a href="/p${i}">Link ${i}</a>`).join("");
    const page = ready(links);
    const snap = page.call("snapshot", {});
    expect((snap.nodes as Node[]).length).toBe(300);
    expect(snap.truncated).toBe(true);
  });

  it("Stale ref", () => {
    const page = ready(`<button id="b5">Five</button><button>Keep</button>`);
    const ref = refOf(page, "Five");
    el(page, "b5").remove();
    expect(page.call("click", ref, {}).error).toBe("stale_ref");
  });

  it("Ref after navigation", () => {
    const page = ready(`<button>Old</button>`);
    const ref = refOf(page, "Old");
    page.navigate(`<button>Old</button>`);
    const result = page.call("click", ref, {});
    expect(result.ok).toBe(false);
    expect(result.error).toBe("stale_ref");
  });

  it("Rect reports the CSS box, device pixel ratio and scroll height", () => {
    const page = ready(`<button>Box</button>`);
    Object.defineProperty(page.window, "devicePixelRatio", { value: 2, configurable: true });
    Object.defineProperty(page.document.documentElement, "scrollHeight", { value: 3000, configurable: true });
    const rect = page.call("rect", refOf(page, "Box"));
    expect(rect).toMatchObject({
      ok: true,
      x: STUB_BOX.x,
      y: STUB_BOX.y,
      width: STUB_BOX.width,
      height: STUB_BOX.height,
      devicePixelRatio: 2,
      scrollHeight: 3000,
    });
  });
});

describe("runtime installation", () => {
  it("A call before install returns the no_runtime marker", () => {
    const page = createPage(`<button>Go</button>`);
    expect(page.call("snapshot", {})).toEqual({ ok: false, error: "no_runtime" });
    expect(runtimeCallBody("snapshot", 1)).toContain("no_runtime");
    page.installRuntime();
    expect(page.call("snapshot", {}).ok).toBe(true);
  });

  it("Page cannot replace the runtime", () => {
    const page = ready(`<button>Go</button>`);
    const ref = refOf(page, "Go");
    const win = page.window as unknown as Record<string, unknown>;
    try {
      win.__nergalAgent = { snapshot: () => '{"ok":true,"forged":true}', click: () => '{"ok":true,"forged":true}' };
    } catch {
      // a throwing assignment is as good as an ignored one
    }
    try {
      Object.defineProperty(win, "__nergalAgent", { value: { snapshot: () => '{"forged":true}' } });
    } catch {
      // redefinition of a non-configurable property throws
    }
    const snap = page.call("snapshot", {});
    expect(snap.ok).toBe(true);
    expect("forged" in snap).toBe(false);
    expect(page.call("click", ref, {}).ok).toBe(true);
  });
});

describe("pointer actions", () => {
  const events = ["mousedown", "mouseup", "click", "dblclick", "contextmenu", "auxclick"];

  it("Left click fires click once through el.click()", () => {
    const page = ready(`<button id="b">Go</button>`);
    const button = el(page, "b");
    const clickSpy = vi.spyOn(button, "click");
    const seen = record(button, ["click"]);
    expect(page.call("click", refOf(page, "Go"), {}).ok).toBe(true);
    expect(clickSpy).toHaveBeenCalledTimes(1);
    expect(seen).toHaveLength(1);
  });

  it("Left click runs the activation behavior", () => {
    const page = ready(`<form id="f"><button id="b" type="submit">Go</button></form>`);
    const form = el(page, "f");
    form.addEventListener("submit", (e) => e.preventDefault());
    const submits = record(form, ["submit"]);
    const clicks = record(el(page, "b"), ["click"]);
    expect(page.call("click", refOf(page, "Go"), {}).ok).toBe(true);
    expect(submits).toHaveLength(1);
    expect(clicks).toHaveLength(1);
  });

  it("Drag and drop", () => {
    const page = ready(`<ul><li id="a" draggable="true" tabindex="0">One</li><li id="b" draggable="true" tabindex="0">Two</li></ul>`);
    const win = page.window as unknown as { MouseEvent: typeof MouseEvent; DragEvent: unknown };
    win.DragEvent = class extends win.MouseEvent {
      readonly dataTransfer: DataTransfer | null;
      constructor(type: string, init: MouseEventInit & { dataTransfer?: DataTransfer | null }) {
        super(type, init);
        this.dataTransfer = init.dataTransfer ?? null;
      }
    };
    const order = ["dragstart", "drag", "dragenter", "dragover", "drop", "dragend"];
    const fromEvents = record(el(page, "a"), order);
    const toEvents = record(el(page, "b"), order);
    const result = page.call("drag", refOf(page, "One"), refOf(page, "Two"));
    expect(result.ok).toBe(true);
    expect(result.fired).toEqual(order);
    const byType = (type: string) => [...fromEvents, ...toEvents].find((e) => e.type === type) as DragEvent;
    expect(byType("drop").dataTransfer).toBeTruthy();
    expect(byType("drop").dataTransfer).toBe(byType("dragstart").dataTransfer);
  });

  it("Double click", () => {
    const page = ready(`<button id="b">Go</button>`);
    const seen = record(el(page, "b"), events);
    expect(page.call("click", refOf(page, "Go"), { double: true }).ok).toBe(true);
    const types = seen.map((e) => e.type);
    expect(types.filter((t) => t === "click")).toHaveLength(2);
    expect(types.filter((t) => t === "dblclick")).toHaveLength(1);
    const dbl = seen.find((e) => e.type === "dblclick") as MouseEvent;
    expect(dbl.detail).toBe(2);
  });

  it("Right click", () => {
    const page = ready(`<button id="b">Go</button>`);
    const seen = record(el(page, "b"), events);
    expect(page.call("click", refOf(page, "Go"), { button: "right" }).ok).toBe(true);
    const types = seen.map((e) => e.type);
    expect(types).not.toContain("click");
    expect(types.filter((t) => t === "contextmenu")).toHaveLength(1);
    for (const type of ["mousedown", "mouseup"]) {
      const hit = seen.find((e) => e.type === type) as MouseEvent;
      expect(hit.button).toBe(2);
    }
  });

  it("Middle click", () => {
    const page = ready(`<button id="b">Go</button>`);
    const seen = record(el(page, "b"), events);
    expect(page.call("click", refOf(page, "Go"), { button: "middle" }).ok).toBe(true);
    const types = seen.map((e) => e.type);
    expect(types).not.toContain("click");
    expect(types.filter((t) => t === "auxclick")).toHaveLength(1);
    expect((seen.find((e) => e.type === "auxclick") as MouseEvent).button).toBe(1);
  });

  it("Disabled button", () => {
    const page = ready(`<button id="b" disabled>Off</button><button>On</button>`);
    const seen = record(el(page, "b"), events);
    const ref = nodes(page).find((n) => n.name === "Off")?.ref;
    expect(ref).toBeDefined();
    const result = page.call("click", ref, {});
    expect(result.ok).toBe(false);
    expect(result.error).toBe("not_actionable");
    expect(seen).toHaveLength(0);
  });

  it("Hover", () => {
    const page = ready(`<button id="b">Menu</button>`);
    const hover = ["pointerover", "pointerenter", "mouseover", "mouseenter", "pointermove", "mousemove", "click"];
    const seen = record(el(page, "b"), hover);
    expect(page.call("hover", refOf(page, "Menu")).ok).toBe(true);
    expect(seen.map((e) => e.type)).toEqual(hover.slice(0, 6));
  });
});

describe("text actions", () => {
  const typing = ["keydown", "beforeinput", "input", "keyup"];

  function kinds(seen: Event[]): string[] {
    return seen.map((e) => e.type).filter((t) => typing.includes(t));
  }

  it("Type uses the captured native value setter and fires the key sequence per character", () => {
    const page = ready(`<input id="i" type="text" aria-label="Name">`);
    const input = el<HTMLInputElement>(page, "i");
    const nativeGet = Object.getOwnPropertyDescriptor(
      Object.getPrototypeOf(input),
      "value",
    )?.get as () => string;
    const trackerSets: string[] = [];
    Object.defineProperty(input, "value", {
      configurable: true,
      get() {
        return nativeGet.call(this);
      },
      set(v: string) {
        trackerSets.push(v);
      },
    });
    const seen = record(input, [...typing, "keypress"]);
    expect(page.call("type", refOf(page, "Name"), "ab", {}).ok).toBe(true);
    expect(kinds(seen)).toEqual([...typing, ...typing]);
    expect(trackerSets).toEqual([]);
    expect(nativeGet.call(input)).toBe("ab");
  });

  it("Typing updates a React controlled field", () => {
    const page = ready(
      `<label for="n">Name</label><input id="n" type="text"><button>Submit</button><p id="out"></p>`,
    );
    const input = el<HTMLInputElement>(page, "n");
    const descriptor = Object.getOwnPropertyDescriptor(Object.getPrototypeOf(input), "value") as PropertyDescriptor;
    let tracked = "";
    let state = "";
    Object.defineProperty(input, "value", {
      configurable: true,
      get() {
        return descriptor.get?.call(this);
      },
      set(v: string) {
        tracked = String(v);
        descriptor.set?.call(this, v);
      },
    });
    input.addEventListener("input", () => {
      const current = descriptor.get?.call(input) as string;
      if (current !== tracked) {
        tracked = current;
        state = current;
      }
    });
    el(page, "out").parentElement?.querySelector("button")?.addEventListener("click", () => {
      el(page, "out").textContent = `submitted=${state}`;
    });
    expect(page.call("type", refOf(page, "Name"), "Ada Lovelace", {}).ok).toBe(true);
    expect(page.call("click", refOf(page, "Submit"), {}).ok).toBe(true);
    expect(page.call("snapshot", {}).text).toContain("submitted=Ada Lovelace");
  });

  it("Plain contenteditable", () => {
    const page = ready(`<div id="d" contenteditable="true" aria-label="Notes"></div>`);
    const div = el(page, "d");
    const inputs = record(div, ["input"]);
    (page.document as unknown as { execCommand: unknown }).execCommand = (command: string, _ui: boolean, text: string) => {
      if (command !== "insertText") return false;
      div.textContent = `${div.textContent ?? ""}${text}`;
      div.dispatchEvent(new Event("input", { bubbles: true }));
      return true;
    };
    expect(page.call("type", refOf(page, "Notes"), "hello rich", {}).ok).toBe(true);
    expect(div.textContent).toBe("hello rich");
    expect(inputs.length).toBeGreaterThan(0);
  });

  it("Type appends on request", () => {
    const page = ready(`<input id="i" type="text" aria-label="Name" value="Ada">`);
    const input = el<HTMLInputElement>(page, "i");
    const seen = record(input, ["keydown"]);
    expect(page.call("type", refOf(page, "Name"), " King", { append: true }).ok).toBe(true);
    expect(input.value).toBe("Ada King");
    expect(seen).toHaveLength(5);
  });

  it("Type replaces the old value by default", () => {
    const page = ready(`<input id="i" type="text" aria-label="Name" value="Ada">`);
    expect(page.call("type", refOf(page, "Name"), "Bob", {}).ok).toBe(true);
    expect(el<HTMLInputElement>(page, "i").value).toBe("Bob");
  });

  it("Type with submit", () => {
    const page = ready(`<form id="f"><input id="i" type="text" aria-label="Query"></form>`);
    const log: string[] = [];
    const form = el<HTMLFormElement>(page, "f");
    el(page, "i").addEventListener("input", () => log.push("input"));
    form.requestSubmit = () => {
      log.push("requestSubmit");
    };
    expect(page.call("type", refOf(page, "Query"), "query", { submit: true }).ok).toBe(true);
    expect(log.filter((l) => l === "requestSubmit")).toHaveLength(1);
    expect(log[log.length - 1]).toBe("requestSubmit");
    expect(log.filter((l) => l === "input")).toHaveLength(5);
  });

  it("Type text stays data", () => {
    const page = ready(`<input id="i" type="text" aria-label="Name">`);
    const text = `"); alert(1); ( `;
    expect(page.call("type", refOf(page, "Name"), text, {}).ok).toBe(true);
    expect(el<HTMLInputElement>(page, "i").value).toBe(text);
  });

  it("Fill several fields at once", () => {
    const page = ready(
      `<form>
         <input id="t" type="text" aria-label="First">
         <select id="s" aria-label="Role"><option value="a">Admin</option><option value="u">User</option></select>
         <input id="c" type="checkbox" aria-label="Agree">
         <textarea id="x" aria-label="Notes"></textarea>
       </form>`,
    );
    const changes: Record<string, number> = { t: 0, s: 0, c: 0, x: 0 };
    for (const id of Object.keys(changes)) el(page, id).addEventListener("change", () => (changes[id] += 1));
    const result = page.call("fill", [
      { ref: refOf(page, "First"), value: "Ada" },
      { ref: refOf(page, "Role"), value: "User" },
      { ref: refOf(page, "Agree"), value: true },
      { ref: refOf(page, "Notes"), value: "notes" },
    ]);
    expect(result.ok).toBe(true);
    expect(el<HTMLInputElement>(page, "t").value).toBe("Ada");
    expect(el<HTMLSelectElement>(page, "s").value).toBe("u");
    expect(el<HTMLInputElement>(page, "c").checked).toBe(true);
    expect(el<HTMLTextAreaElement>(page, "x").value).toBe("notes");
    expect(changes).toEqual({ t: 1, s: 1, c: 1, x: 1 });
  });

  it("Fill stops at the first field that cannot take the value", () => {
    const page = ready(`<input id="t" type="text" aria-label="First"><button>Push</button>`);
    const first = refOf(page, "First");
    const button = refOf(page, "Push");
    const result = page.call("fill", [
      { ref: first, value: "x" },
      { ref: button, value: "y" },
    ]);
    expect(result.ok).toBe(false);
    expect(result.error).toBe("not_actionable");
    expect(JSON.stringify(result)).toContain(button);
    expect(el<HTMLInputElement>(page, "t").value).toBe("x");
  });

  it("Select by label", () => {
    const page = ready(
      `<select id="s" aria-label="Role"><option value="a">Admin</option><option value="u">User</option></select>`,
    );
    const select = el<HTMLSelectElement>(page, "s");
    const changes = record(select, ["change"]);
    expect(page.call("select", refOf(page, "Role"), ["User"]).ok).toBe(true);
    expect(select.value).toBe("u");
    expect(changes).toHaveLength(1);
  });

  it("Multiple select", () => {
    const page = ready(
      `<select id="s" multiple aria-label="Tags"><option value="a">A</option><option value="b">B</option><option value="c">C</option></select>`,
    );
    expect(page.call("select", refOf(page, "Tags"), ["a", "c"]).ok).toBe(true);
    const picked = Array.from(el<HTMLSelectElement>(page, "s").options).map((o) => o.selected);
    expect(picked).toEqual([true, false, true]);
  });

  it("Press Enter in a field", () => {
    const page = ready(`<form id="f"><input id="i" type="text" aria-label="Q"></form>`);
    const input = el<HTMLInputElement>(page, "i");
    const seen = record(input, ["keydown", "keypress", "keyup"]);
    const submit = vi.fn();
    el<HTMLFormElement>(page, "f").requestSubmit = submit;
    input.focus();
    expect(page.call("press", "Enter", null).ok).toBe(true);
    expect(seen.map((e) => e.type)).toEqual(["keydown", "keypress", "keyup"]);
    for (const e of seen) expect((e as KeyboardEvent).key).toBe("Enter");
    expect(submit).toHaveBeenCalledTimes(1);
  });

  it("Key combination", () => {
    const page = ready(`<input id="i" type="text" aria-label="Q" value="hello">`);
    const input = el<HTMLInputElement>(page, "i");
    const seen = record(input, ["keydown"]);
    expect(page.call("press", "Control+A", refOf(page, "Q")).ok).toBe(true);
    const down = seen[0] as KeyboardEvent;
    expect(down.ctrlKey).toBe(true);
    expect(down.key).toBe("a");
    expect([input.selectionStart, input.selectionEnd]).toEqual([0, 5]);
  });

  it("Tab moves focus", () => {
    const page = ready(`<input id="e1" type="text" aria-label="One"><input id="e2" type="text" aria-label="Two">`);
    el<HTMLInputElement>(page, "e1").focus();
    expect(page.call("press", "Tab", null).ok).toBe(true);
    expect(page.document.activeElement).toBe(el(page, "e2"));
  });

  it("Invalid key is rejected", () => {
    const page = ready(`<input id="i" type="text" aria-label="Q">`);
    const seen = record(el(page, "i"), ["keydown", "keypress", "keyup"]);
    const result = page.call("press", "Ctrl+Hyper+Q", refOf(page, "Q"));
    expect(result.ok).toBe(false);
    expect(result.error).toBe("invalid_args");
    expect(seen).toHaveLength(0);
  });
});
