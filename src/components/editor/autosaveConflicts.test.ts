// @vitest-environment happy-dom
import { launch, type World } from "@/test/autosaveMocks";
import { fake } from "@/test/fakeFileBackend";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

const CHANGED = "This file changed on disk. Autosave is paused.";
const DELETED = "This file was deleted. Autosave is paused.";

let w: World;

beforeEach(async () => {
  fake.reset();
  w = await launch();
});

afterEach(async () => {
  await w.dispose();
});

async function deletedUnderTheEdit(): Promise<void> {
  await w.open("s1", "foo.ts", "A");
  await w.type(" EDITX");
  fake.disk.delete(fake.key("s1", "foo.ts"));
  await w.tick(1000);
}

describe("Autosave never overwrites another version", () => {
  it("An agent changed the file under the edit", async () => {
    await w.conflict("s1", "foo.ts");

    expect(w.disk("s1", "foo.ts")).toBe("B");
    expect(w.text()).toBe("A EDITX");
    expect(w.dirty("s1", "foo.ts")).toBe(true);
    expect(w.screen()).toContain(CHANGED);
  });

  it("Keep mine writes the user's text", async () => {
    await w.conflict("s1", "foo.ts");

    await w.press("Keep mine");

    expect(w.disk("s1", "foo.ts")).toBe("A EDITX");
    expect(w.screen()).not.toContain(CHANGED);
    expect(w.dirty("s1", "foo.ts")).toBe(false);
  });

  it("Keep mine over a version newer than the reported one raises the conflict again", async () => {
    await w.conflict("s1", "foo.ts");
    w.writeDisk("s1", "foo.ts", "C");

    await w.press("Keep mine");

    expect(w.disk("s1", "foo.ts")).toBe("C");
    expect(w.screen()).toContain(CHANGED);
    expect(w.dirty("s1", "foo.ts")).toBe(true);
  });

  it("Load disk version drops the user's text", async () => {
    await w.conflict("s1", "foo.ts");

    await w.press("Load disk version");

    expect(w.text()).toBe("B");
    expect(w.screen()).not.toContain(CHANGED);
    expect(w.dirty("s1", "foo.ts")).toBe(false);
  });

  it("A conflict survives hiding the tab", async () => {
    await w.open("s1", "other.ts", "o");
    await w.conflict("s1", "foo.ts");

    await w.ctrlS();
    await w.show("s1", "other.ts");
    await w.tick(2000);
    await w.show("s1", "foo.ts");

    expect(w.disk("s1", "foo.ts")).toBe("B");
    expect(w.text()).toBe("A EDITX");
    expect(w.screen()).toContain(CHANGED);
  });

  it("A deleted file is not created again by itself", async () => {
    await deletedUnderTheEdit();

    expect(w.disk("s1", "foo.ts")).toBeUndefined();
    expect(w.text()).toBe("A EDITX");
    expect(w.screen()).toContain(DELETED);
    expect(w.screen()).not.toContain("Load disk version");
  });

  it("Keep mine creates a deleted file", async () => {
    await deletedUnderTheEdit();

    await w.press("Keep mine");

    expect(w.disk("s1", "foo.ts")).toBe("A EDITX");
    expect(w.screen()).not.toContain(DELETED);
    expect(w.dirty("s1", "foo.ts")).toBe(false);
  });

  it("A deleted file that came back", async () => {
    await deletedUnderTheEdit();
    w.writeDisk("s1", "foo.ts", "C");

    await w.press("Keep mine");

    expect(w.disk("s1", "foo.ts")).toBe("C");
    expect(w.screen()).toContain(CHANGED);
    expect(w.screen()).not.toContain(DELETED);
  });
});
