// @vitest-environment happy-dom
import { launch, type World } from "@/test/autosaveMocks";
import { fake } from "@/test/fakeFileBackend";
import { fakeToast, pressToastAction, type RaisedToast } from "@/test/fakeToast";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

const CHANGED = "This file changed on disk. Autosave is paused.";

let w: World;

beforeEach(async () => {
  fake.reset();
  w = await launch();
});

afterEach(async () => {
  await w.dispose();
});

const titled = (title: string): RaisedToast[] => fakeToast.raised.filter((t) => t.message === title);
const focusedEditor = () => document.activeElement?.closest(".cm-editor") ?? null;

function seedCopy(path: string): void {
  fake.copies.push({ sessionId: "s1", path: `/work/proj/${path}`, content: path, announcedAt: null });
}

async function failCopiesOf(paths: string[]): Promise<void> {
  for (const path of paths) await w.conflict("s1", path);
  fake.refuseCopies = () => true;
  await w.switchSession("s2");
  await w.deleteSession("s1");
  await w.tick(7000);
}

describe("Resolving a conflict gives the editor the focus back", () => {
  it.each(
    ["Keep mine", "Load disk version"].flatMap((label) => [
      { label, from: "with the button focused by the click", focusButton: true },
      { label, from: "with nothing focused", focusButton: false },
    ]),
  )("after $label, $from", async ({ label, focusButton }) => {
    await w.conflict("s1", "foo.ts");
    w.view().focus();
    expect(focusedEditor(), "the DOM under test can focus the editor").not.toBeNull();
    w.view().contentDOM.blur();
    if (focusButton) {
      const button = [...document.querySelectorAll("button")].find((b) => b.textContent?.trim() === label);
      button?.focus();
      expect(document.activeElement).toBe(button);
    }
    expect(focusedEditor()).toBeNull();

    await w.press(label);
    await w.tick(100);

    expect(w.screen()).not.toContain(CHANGED);
    expect(focusedEditor(), "focus is inside the editor").not.toBeNull();
  });
});

describe("The discard dialog names the file", () => {
  it.each([
    { name: "foo.ts", shown: "foo.ts" },
    { name: "<b>x.ts", shown: "&lt;b&gt;x.ts" },
  ])("$name", async ({ name, shown }) => {
    await w.conflict("s1", name);

    await w.closeTab(name);
    await w.tick(100);

    expect(w.dialog()?.title).toBe("Discard unsaved changes?");
    expect(w.dialog()?.body ?? "").toContain(shown);
    expect(w.dialog()?.body ?? "").not.toContain("<b>");
    expect(w.dialog()?.enterConfirms).toBe(false);
  });
});

describe("Recovery toasts have a fixed title and name the files below it", () => {
  const cases = [
    { paths: ["foo.ts"], description: /^\/work\/proj\/foo\.ts$/ },
    { paths: ["foo.ts", "bar.ts"], description: /^2 files: .*foo\.ts.*bar\.ts/ },
  ];

  it.each(cases)("recovered: $paths", async ({ paths, description }) => {
    for (const path of paths) seedCopy(path);

    await w.mountApp();

    expect(w.lastToast("recovery-saved")?.message).toBe("Unsaved text recovered");
    expect(w.lastToast("recovery-saved")?.description).toMatch(description);
  });

  it.each([
    { paths: ["foo.ts"], description: /^foo\.ts$/ },
    { paths: ["foo.ts", "bar.ts"], description: /^2 files: .*foo\.ts.*bar\.ts/ },
  ])("failed: $paths", async ({ paths, description }) => {
    await failCopiesOf(paths);

    expect(w.lastToast("recovery-failed")?.message).toBe("Could not save a recovery copy");
    expect(w.lastToast("recovery-failed")?.description).toMatch(description);
  });
});

describe("Copy text reports its result", () => {
  it("says Copied once the text is on the clipboard", async () => {
    await failCopiesOf(["foo.ts"]);
    expect(titled("Copied")).toEqual([]);

    await w.run(() => pressToastAction("recovery-failed"));

    expect(fake.clipboard).toEqual(["A EDITX"]);
    expect(titled("Copied")).toHaveLength(1);
    expect(titled("Copied")[0].duration).not.toBeNull();
  });

  it("offers the text again, without Copied, when the clipboard write fails", async () => {
    await failCopiesOf(["foo.ts"]);
    const offered = () => fakeToast.raised.filter((t) => t.id === "recovery-failed").length;
    const before = offered();
    const write = fake.hold("terminal_clipboard_write");

    await w.run(() => pressToastAction("recovery-failed"));
    expect(write.started).toBe(true);
    await w.run(() => write.release("clipboard unavailable"));

    expect(titled("Copied")).toEqual([]);
    expect(offered()).toBe(before + 1);
    expect(w.lastToast("recovery-failed")?.action?.label).toBe("Copy text");
  });
});
