// @vitest-environment happy-dom
import { launch, type World } from "@/test/autosaveMocks";
import { fake } from "@/test/fakeFileBackend";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

const FIRST = "/work/proj/first.ts";
const SECOND = "/work/proj/second.ts";

let w: World;
let answer: string;

beforeEach(async () => {
  fake.reset();
  answer = FIRST;
  fake.handlers.set("file_save_target", () => answer);
  w = await launch();
});

afterEach(async () => {
  await w.dispose();
});

const targets = () => fake.called("save_file_if_unchanged").map((c) => c.args.target);

async function typeAndSave(): Promise<void> {
  await w.type(" EDITX");
  await w.tick(1000);
}

async function refreshTo(text: string, target: string): Promise<void> {
  w.writeDisk("s1", "foo.ts", text);
  answer = target;
  await w.note("foo.ts");
  await w.tick(100);
}

describe("A save names the file the tab last read", () => {
  it("after the first load", async () => {
    await w.open("s1", "foo.ts", "A");
    answer = SECOND;

    await typeAndSave();
    await w.type(" MORE");
    await w.tick(1000);

    expect(targets()).toEqual([FIRST, FIRST]);
  });

  it("after a refresh of a clean tab", async () => {
    await w.open("s1", "foo.ts", "A");
    await refreshTo("B", SECOND);
    expect(w.text()).toBe("B");

    await typeAndSave();

    expect(targets()).toEqual([SECOND]);
  });

  it("after Load disk version", async () => {
    await w.conflict("s1", "foo.ts");
    answer = SECOND;
    await w.press("Load disk version");
    expect(w.text()).toBe("B");

    await typeAndSave();

    expect(targets()).toEqual([FIRST, SECOND]);
  });

  it.each(["file_save_target", "read_file_content"])(
    "keeps the old answer when typing beats a refresh held at %s",
    async (held) => {
      await w.open("s1", "foo.ts", "A");
      const gate = fake.hold(held, "foo.ts");
      await refreshTo("B", SECOND);
      expect(gate.started).toBe(true);

      await w.type(" EDITX");
      gate.release();
      await w.tick(1000);
      await w.press("Keep mine");

      expect(w.disk("s1", "foo.ts")).toBe("A EDITX");
      expect(targets()).toEqual([FIRST, FIRST]);
    },
  );

  it("opens the tab and sends null when the command fails", async () => {
    fake.handlers.set("file_save_target", () => {
      throw "path escapes the session directory";
    });

    await w.open("s1", "foo.ts", "A");
    expect(w.text()).toBe("A");
    await typeAndSave();

    expect(targets()).toEqual([null]);
    expect(w.disk("s1", "foo.ts")).toBe("A EDITX");
  });
});

describe("The target is asked before the read that fills the tab", () => {
  const reads = () => fake.calls.filter((c) => c.cmd === "file_save_target" || c.cmd === "read_file_content");
  const pair = ["file_save_target", "read_file_content"].map((cmd) => ({
    cmd,
    args: { sessionId: "s1", path: "foo.ts" },
  }));

  it.each([
    { by: "the first load", fill: async () => void (await w.open("s1", "foo.ts", "A")), before: async () => {} },
    {
      by: "a refresh",
      before: async () => void (await w.open("s1", "foo.ts", "A")),
      fill: async () => refreshTo("B", SECOND),
    },
    {
      by: "Load disk version",
      before: async () => void (await w.conflict("s1", "foo.ts")),
      fill: async () => void (await w.press("Load disk version")),
    },
  ])("on $by", async ({ before, fill }) => {
    await before();
    fake.calls.length = 0;

    await fill();

    expect(reads()).toEqual(pair);
  });
});
