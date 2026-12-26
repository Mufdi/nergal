// @vitest-environment happy-dom
import { createPreviewWorld, FIVE_LINES, REPO, tick, type PreviewWorld } from "@/test/markdownPreviewHarness";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { dispatchDeepLink } from "@/lib/deepLinkRouter";
import { fake } from "@/test/fakeFileBackend";

let w: PreviewWorld;

beforeEach(() => {
  vi.useFakeTimers();
  fake.reset();
  w = createPreviewWorld();
});

afterEach(() => {
  vi.useRealTimers();
});

describe("A line number open shows Source", () => {
  it("A terminal link with a line shows Source", async () => {
    await w.open("docs/a.md", FIVE_LINES);
    await w.select("Preview");

    await w.openAtLine("docs/a.md", 3);

    expect(w.pressed("Source")).toBe("true");
    expect(w.editorVisible()).toBe(true);
    expect(w.cursorLine()).toBe(3);
  });

  it("The same line shows Source and does not move", async () => {
    fake.disk.set(fake.key(w.sessionId, "docs/a.md"), FIVE_LINES);
    await w.openAtLine("docs/a.md", 3);
    expect(w.cursorLine()).toBe(3);
    await w.run(() => w.view().dispatch({ selection: { anchor: w.view().state.doc.line(5).from } }));
    await w.select("Preview");

    await w.openAtLine("docs/a.md", 3);

    expect(w.pressed("Source")).toBe("true");
    expect(w.cursorLine()).toBe(5);
  });

  it.each([
    ["A dirty tab with a line shows Source", false],
    ["A dirty tab of another session with a line shows Source", true],
  ])("%s", async (_name, elsewhere) => {
    const owner = elsewhere ? w.otherSessionId : w.sessionId;
    await w.open("docs/a.md", FIVE_LINES, owner);
    // A save that succeeds when the editor detaches would leave no dirty tab to open.
    fake.readOnly.add(fake.key(owner, "docs/a.md"));
    await w.replaceText("unsaved\ntwo\nthree");
    await w.select("Preview");
    // The open comes from the first session; a dirty tab of the other one is brought forward.
    if (elsewhere) await w.open("src/b.ts", "b");
    expect(w.tab("docs/a.md", owner)?.dirty).toBe(true);

    await w.openAtLine("docs/a.md", 3);

    expect(w.pressed("Source")).toBe("true");
    expect(w.view().state.doc.toString()).toBe("unsaved\ntwo\nthree");
  });

  it("A deep link with a line shows Source and one without keeps Preview", async () => {
    const path = `${REPO}/docs/a.md`;
    await w.open(path, FIVE_LINES);
    await w.select("Preview");

    dispatchDeepLink(`nergal://open-file?path=${path}`);
    await tick(50);
    expect(w.pressed("Preview")).toBe("true");

    dispatchDeepLink(`nergal://open-file?path=${path}&line=3`);
    await tick(50);
    expect(w.pressed("Source")).toBe("true");
  });
});

describe("Each tab remembers its mode", () => {
  it("Two tabs keep their own mode", async () => {
    await w.open("a.md", "# A");
    await w.select("Preview");
    await w.open("b.md", "# B");

    await w.activate("b.md");
    expect(w.pressed("Source")).toBe("true");
    await w.activate("a.md");
    expect(w.pressed("Preview")).toBe("true");
  });

  it("A reopened tab starts in Source", async () => {
    await w.open("a.md", "# A");
    await w.select("Preview");

    await w.close("a.md");
    await w.reopen();

    expect(w.pressed("Source")).toBe("true");
    expect(w.editorVisible()).toBe(true);
  });
});
