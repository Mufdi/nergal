// @vitest-environment happy-dom
import { launch, type World } from "@/test/autosaveMocks";
import { fake } from "@/test/fakeFileBackend";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

let w: World;

beforeEach(async () => {
  fake.reset();
  w = await launch();
});

afterEach(async () => {
  await w.dispose();
});

const cursorLine = () => w.view().state.doc.lineAt(w.view().state.selection.main.head).number;

describe("A clean file tab follows the disk", () => {
  it.each([
    {
      by: "the agent listener with an absolute path",
      report: async () => {
        await w.mountApp();
        await w.run(() => fake.emit("files:modified", { session_id: "s1", path: "/work/proj/foo.ts", tool: "Edit" }));
      },
    },
    { by: "a path relative to the session root", report: async () => w.note("foo.ts") },
  ])("A visible clean tab shows an agent change: reported by $by", async ({ report }) => {
    await w.open("s1", "foo.ts", "one\ntwo\nA\nfour");
    await w.run(() => w.view().dispatch({ selection: { anchor: w.view().state.doc.line(3).from } }));
    w.writeDisk("s1", "foo.ts", "one\ntwo\nB\nfour");

    await report();
    await w.tick(100);

    expect(w.text()).toBe("one\ntwo\nB\nfour");
    expect(w.dirty("s1", "foo.ts")).toBe(false);
    expect(cursorLine()).toBe(3);
  });

  it("A clean tab reads the file again each time it shows", async () => {
    await w.open("s1", "other.ts", "o");
    await w.open("s1", "foo.ts", "A");
    await w.show("s1", "other.ts");
    w.writeDisk("s1", "foo.ts", "B");

    await w.show("s1", "foo.ts");

    expect(w.text()).toBe("B");
    expect(w.dirty("s1", "foo.ts")).toBe(false);
  });

  it("Typing during a refresh wins", async () => {
    await w.open("s1", "foo.ts", "A");
    w.writeDisk("s1", "foo.ts", "B");
    const gate = fake.hold("read_file_content", "foo.ts");
    await w.note("foo.ts");
    expect(gate.started).toBe(true);

    await w.type(" EDITX");
    gate.release();
    await w.tick();
    expect(w.text()).toBe("A EDITX");

    await w.tick(1000);

    expect(w.disk("s1", "foo.ts")).toBe("B");
    expect(w.screen()).toContain("This file changed on disk. Autosave is paused.");
  });
});
