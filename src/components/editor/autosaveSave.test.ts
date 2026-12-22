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

const saves = () => [...fake.called("save_file_if_unchanged"), ...fake.called("write_file_content")];

describe("File tabs save by themselves", () => {
  it("A pause saves the change", async () => {
    await w.open("s1", "foo.ts", "A");
    await w.type(" ED");
    await w.tick(600);
    await w.type("ITX");
    await w.tick(900);
    expect(w.disk("s1", "foo.ts")).toBe("A");

    await w.tick(100);

    expect(w.disk("s1", "foo.ts")).toBe("A EDITX");
    expect(w.dirty("s1", "foo.ts")).toBe(false);
  });

  it("Hiding the tab saves at once", async () => {
    await w.open("s1", "other.ts", "o");
    await w.open("s1", "foo.ts", "A");
    await w.type(" EDITX");
    await w.tick(100);

    await w.show("s1", "other.ts");
    expect(w.disk("s1", "foo.ts")).toBe("A EDITX");

    await w.show("s1", "foo.ts");
    expect(w.text()).toBe("A EDITX");
  });

  it("A session switch saves in the right session", async () => {
    await w.open("s2", "src/foo.ts", "two");
    await w.open("s1", "src/foo.ts", "A");
    await w.type(" EDITX");
    await w.tick(100);

    await w.switchSession("s2");
    await w.tick(2000);

    expect(w.disk("s1", "src/foo.ts")).toBe("A EDITX");
    expect(w.disk("s2", "src/foo.ts")).toBe("two");
    expect(w.text()).toBe("two");
    expect(w.dirty("s2", "src/foo.ts")).toBe(false);
  });

  it.each([
    { later: "types more", last: "A EDITX MORE" },
    { later: "restores the original", last: "A" },
  ])("Text typed during a save is saved too: the user $later", async ({ last }) => {
    await w.open("s1", "other.ts", "o");
    await w.open("s1", "foo.ts", "A");
    const gate = fake.hold("save_file_if_unchanged", "foo.ts");
    await w.type(" EDITX");
    await w.tick(1000);
    expect(gate.started).toBe(true);

    await w.replaceText(last);
    await w.show("s1", "other.ts");
    gate.release();
    await w.tick(2000);

    expect(w.disk("s1", "foo.ts")).toBe(last);
    expect(w.dirty("s1", "foo.ts")).toBe(false);
    expect(fake.maxSaving).toBe(1);
  });

  it.each([
    { file: "every ending CRLF", before: "a\r\nb\r\n", after: "aX\r\nb\r\n" },
    { file: "mostly CRLF", before: "a\r\nb\r\nc\nd\r\n", after: "aX\r\nb\r\nc\r\nd\r\n" },
    { file: "mostly LF", before: "a\nb\nc\r\nd\n", after: "aX\nb\nc\nd\n" },
  ])("Windows line endings survive a save: $file", async ({ before, after }) => {
    await w.open("s1", "foo.ts", before);
    await w.type("X", 1);

    await w.tick(1000);

    expect(w.disk("s1", "foo.ts")).toBe(after);
    expect(w.dirty("s1", "foo.ts")).toBe(false);
  });

  it("Looking at a file does not write it", async () => {
    await w.open("s1", "foo.ts", "a\r\nb\n");
    await w.tick(2000);
    await w.hide();
    await w.tick(2000);

    expect(saves()).toEqual([]);
  });
});

describe("A failed save keeps the text", () => {
  it.each([
    { retry: "Ctrl+S", last: "A EDITX", act: async () => w.ctrlS() },
    { retry: "the next change", last: "A EDITX!", act: async () => w.type("!") },
    { retry: "hiding the tab", last: "A EDITX", act: async () => w.hide() },
  ])("A failed save keeps the text on screen, and $retry tries again", async ({ last, act }) => {
    await w.open("s1", "foo.ts", "A");
    fake.readOnly.add(fake.key("s1", "foo.ts"));
    await w.type(" EDITX");

    await w.tick(1000);

    expect(w.text()).toBe("A EDITX");
    expect(w.dirty("s1", "foo.ts")).toBe(true);
    expect(w.screen()).toContain("Not saved: Permission denied");
    expect(w.disk("s1", "foo.ts")).toBe("A");

    fake.readOnly.clear();
    await act();
    await w.tick(1000);

    expect(w.disk("s1", "foo.ts")).toBe(last);
    expect(w.dirty("s1", "foo.ts")).toBe(false);
    expect(w.screen()).not.toContain("Not saved: ");
  });
});
