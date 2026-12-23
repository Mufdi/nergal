// @vitest-environment happy-dom
import { launch, type World } from "@/test/autosaveMocks";
import { fake } from "@/test/fakeFileBackend";
import { closeToast, pressToastAction } from "@/test/fakeToast";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

let w: World;

beforeEach(async () => {
  fake.reset();
  w = await launch();
});

afterEach(async () => {
  await w.dispose();
});

async function conflictWithText(sessionId: string, path: string, text: string): Promise<void> {
  await w.open(sessionId, path, "A");
  await w.replaceText(text);
  w.writeDisk(sessionId, path, "B");
  await w.tick(1000);
}

async function softCloseAndEndGrace(sessionId: string): Promise<void> {
  await w.softClose(sessionId);
  await w.tick(5000);
}

describe("Closing a recovery toast", () => {
  it("Closing the recovery toast resets its count", async () => {
    await conflictWithText("s1", "/p/a.ts", "TA");
    await softCloseAndEndGrace("s1");
    expect(w.lastToast("recovery-saved")?.description).toBe("/p/a.ts");

    await w.run(() => closeToast("recovery-saved"));
    await conflictWithText("s2", "/p/b.ts", "TB");
    await softCloseAndEndGrace("s2");

    expect(w.lastToast("recovery-saved")?.description).toBe("/p/b.ts");
  });

  it("Closing the failed-copy toast keeps the text for the exit", async () => {
    await w.mountApp();
    fake.refuseCopies = () => true;
    await conflictWithText("s1", "/p/a.ts", "TA");
    await softCloseAndEndGrace("s1");
    await w.run(() => closeToast("recovery-failed"));
    await conflictWithText("s2", "/p/b.ts", "TB");
    await softCloseAndEndGrace("s2");

    await w.run(() => pressToastAction("recovery-failed"));
    expect(fake.clipboard).toEqual(["TB"]);

    fake.refuseCopies = null;
    const end = await w.quit();

    expect(end.copies.map((c) => c.content)).toEqual(["TA"]);
  });
});
