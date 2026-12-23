// @vitest-environment happy-dom
import { launch, type World } from "@/test/autosaveMocks";
import { fake } from "@/test/fakeFileBackend";
import { fakeToast, pressToastAction } from "@/test/fakeToast";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

let w: World;

beforeEach(async () => {
  fake.reset();
  w = await launch();
});

afterEach(async () => {
  fake.releaseAll();
  await w.dispose();
});

async function closeWithFailedCopy(sessionId: string, path: string, text: string): Promise<void> {
  await w.open(sessionId, path, "A");
  await w.replaceText(text);
  w.writeDisk(sessionId, path, "B");
  await w.tick(1000);
  await w.softClose(sessionId);
  await w.tick(5000);
}

const failedToast = () => fakeToast.live.find((toast) => toast.id === "recovery-failed");

describe("Text that cannot be saved goes to a recovery copy", () => {
  it("A copy that fails while Copy text runs stays listed", async () => {
    fake.refuseCopies = () => true;
    await closeWithFailedCopy("s1", "/p/a.ts", "TA");
    expect(failedToast()?.description).toBe("/p/a.ts");
    const clipboard = fake.hold("terminal_clipboard_write");
    await w.run(() => pressToastAction("recovery-failed"));
    expect(clipboard.started).toBe(true);

    await closeWithFailedCopy("s2", "/p/b.ts", "TB");
    await w.run(() => clipboard.release());

    expect(failedToast()?.description).toBe("/p/b.ts");
    await w.run(() => pressToastAction("recovery-failed"));
    expect(fake.clipboard).toEqual(["TA", "TB"]);
  });
});
