// @vitest-environment happy-dom
import { launch, type World } from "@/test/autosaveMocks";
import { fake } from "@/test/fakeFileBackend";
import { fakeToast, pressToastAction, resetFakeToast } from "@/test/fakeToast";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

const CHANGED = "This file changed on disk. Autosave is paused.";
const DAY_MS = 24 * 60 * 60 * 1000;

let w: World;

beforeEach(async () => {
  fake.reset();
  w = await launch();
});

afterEach(async () => {
  await w.dispose();
});

async function nextLaunch(): Promise<void> {
  await w.dispose();
  resetFakeToast();
  w = await launch();
  await w.mountApp();
}

const recoveredToasts = () => fakeToast.raised.filter((t) => t.id === "recovery-saved");
const toastText = (id: string) => {
  const toast = w.lastToast(id);
  return `${toast?.message ?? ""}\n${toast?.description ?? ""}`;
};
const copyTexts = () => fake.copies.map((c) => c.content).sort();

async function readOnlyEdit(path: string): Promise<void> {
  await w.open("s1", path, "A");
  fake.readOnly.add(fake.key("s1", path));
  await w.type(" EDITX");
}

async function conflictWithText(path: string, text: string): Promise<void> {
  await w.open("s1", path, "A");
  await w.replaceText(text);
  w.writeDisk("s1", path, "B");
  await w.tick(1000);
}

function seedCopy(path: string, announcedDaysAgo: number | null): void {
  fake.copies.push({
    sessionId: "s1",
    path: `/work/proj/${path}`,
    content: path,
    announcedAt: announcedDaysAgo === null ? null : Date.now() - announcedDaysAgo * DAY_MS,
  });
}

describe("The app saves or copies pending text before it ends", () => {
  it("Quitting saves pending text", async () => {
    await w.mountApp();
    await w.open("s1", "foo.ts", "A");
    await w.type(" EDITX");
    await w.tick(100);

    const end = await w.quit();

    expect(end.disk.get("s1:foo.ts")).toBe("A EDITX");
  });

  it.each([
    { from: "Settings", ends: "relaunch", restart: async () => w.restartFromSettings() },
    { from: "an agent or an update", ends: "restart_ready", restart: async () => w.restartByAgent() },
  ])("Restarting saves pending text: from $from", async ({ ends, restart }) => {
    await w.mountApp();
    await w.open("s1", "foo.ts", "A");
    await w.type(" EDITX");
    await w.tick(100);
    let atEnd: string | undefined;
    fake.handlers.set(ends, () => {
      atEnd = w.disk("s1", "foo.ts");
    });

    await restart();

    expect(atEnd).toBe("A EDITX");
  });

  it("Quitting with a conflict leaves a copy", async () => {
    await w.mountApp();
    await w.conflict("s1", "foo.ts");

    const end = await w.quit();

    expect(end.disk.get("s1:foo.ts")).toBe("B");
    expect(end.copies.map((c) => c.content)).toEqual(["A EDITX"]);

    await nextLaunch();

    expect(recoveredToasts()).toHaveLength(1);
    expect(w.lastToast("recovery-saved")?.message).toBe("Unsaved text recovered");
    expect(toastText("recovery-saved")).toContain("foo.ts");
    expect(w.lastToast("recovery-saved")?.duration).toBeNull();
    expect(fake.copies).toHaveLength(1);
  });

  it("Restarting with a failed save leaves a copy", async () => {
    await w.mountApp();
    await readOnlyEdit("foo.ts");
    let atRelaunch: string[] = [];
    fake.handlers.set("relaunch", () => {
      atRelaunch = copyTexts();
    });

    await w.restartFromSettings();

    expect(atRelaunch).toEqual(["A EDITX"]);
  });

  it("Quitting during a pending session delete", async () => {
    await w.mountApp();
    await w.conflict("s1", "foo.ts");
    await w.switchSession("s2");
    await w.deleteSession("s1");
    await w.tick(1000);

    const end = await w.quit();

    expect(end.copies.map((c) => c.content)).toEqual(["A EDITX"]);
    expect(fake.called("delete_session")).toHaveLength(1);

    await nextLaunch();

    expect(recoveredToasts()).toHaveLength(1);
    expect(toastText("recovery-saved")).toContain("foo.ts");
    expect(fake.copies).toHaveLength(1);
  });

  it("A stuck save does not cost the copy", async () => {
    await w.mountApp();
    await w.open("s1", "a.ts", "A");
    fake.hold("save_file_if_unchanged", "a.ts");
    await w.type(" STUCK");
    await w.tick(1000);
    await w.conflict("s1", "b.ts");

    const end = await w.quit();

    expect(end.copies.map((c) => c.content).sort()).toEqual(["A EDITX", "A STUCK"]);
    expect(end.ms).toBeLessThanOrEqual(5000);
  });

  it("A copy that cannot be written at exit holds neither the exit nor the other copies", async () => {
    await w.mountApp();
    await w.conflict("s1", "a.ts");
    await w.conflict("s1", "b.ts");
    fake.refuseCopies = (path) => path.endsWith("a.ts");

    const end = await w.quit();

    expect(end.copies.map((c) => c.path.split("/").pop())).toEqual(["b.ts"]);
    expect(end.ms).toBeLessThanOrEqual(5000);
  });

  it("A failed restart keeps the tabs", async () => {
    await w.mountApp();
    await w.conflict("s1", "foo.ts");
    fake.handlers.set("relaunch", () => {
      throw "relaunch failed";
    });

    await w.restartFromSettings();

    expect(fake.called("relaunch")).toHaveLength(1);
    expect(w.text()).toBe("A EDITX");
    expect(w.screen()).toContain(CHANGED);

    await w.switchSession("s2");
    await w.deleteSession("s1");
    await w.tick(7000);
    expect(copyTexts()).toEqual(["A EDITX", "A EDITX"]);
  });

  it("No copy without unsaved text", async () => {
    await w.mountApp();
    await w.open("s1", "a.ts", "A");
    await w.type(" EDITX");
    await w.ctrlS();
    await w.conflict("s1", "b.ts");
    expect(w.screen()).toContain(CHANGED);
    await w.agentDiscard("b.ts");

    const end = await w.quit();
    await w.tick(10_000);

    expect(end.disk.get("s1:a.ts")).toBe("A EDITX");
    expect(fake.copies).toEqual([]);
  });
});

describe("A closed session leaves a copy of unsaved text", () => {
  it.each([
    { how: "its tab was closed", close: async () => w.softClose("s1"), grace: 5000 },
    { how: "it was deleted", close: async () => w.deleteSession("s1"), grace: 7000 },
    { how: "its workspace was deleted", close: async () => w.deleteWorkspace(), grace: 7000 },
  ])("Closing the session leaves a copy: $how", async ({ close, grace }) => {
    await w.conflict("s1", "foo.ts");
    await w.switchSession("s2");
    await close();
    await w.tick(grace - 1000);
    expect(fake.copies).toEqual([]);

    await w.tick(1000);

    expect(copyTexts()).toEqual(["A EDITX"]);
    expect(w.lastToast("recovery-saved")?.message).toBe("Unsaved text recovered");
    expect(toastText("recovery-saved")).toContain("foo.ts");
    expect(fake.copies[0].announcedAt).not.toBeNull();
  });

  it("Closing the session leaves a copy: none when the close is undone, and the tab keeps its text", async () => {
    await w.conflict("s1", "foo.ts");
    await w.switchSession("s2");
    await w.softClose("s1");
    await w.tick(2000);
    await w.undoClose("s1");
    await w.tick(10_000);
    await w.show("s1", "foo.ts");

    expect(fake.copies).toEqual([]);
    expect(w.text()).toBe("A EDITX");
    expect(w.screen()).toContain(CHANGED);
  });

  it("A recovery toast that is still showing counts the earlier files too", async () => {
    await w.conflict("s1", "a.ts");
    await w.switchSession("s2");
    await w.softClose("s1");
    await w.tick(5000);
    await w.conflict("s2", "b.ts");
    await w.softClose("s2");
    await w.tick(5000);

    expect(fake.copies).toHaveLength(2);
    expect(w.lastToast("recovery-saved")?.message).toBe("Unsaved text recovered");
    expect(w.lastToast("recovery-saved")?.description).toMatch(/^2 files: .*a\.ts.*b\.ts/);
  });

  it("A recovery copy that fails offers the text", async () => {
    await w.conflict("s1", "foo.ts");
    fake.refuseCopies = () => true;
    await w.switchSession("s2");
    await w.deleteSession("s1");

    await w.tick(7000);

    expect(fake.called("delete_session")).toHaveLength(1);
    expect(w.lastToast("recovery-failed")?.message).toBe("Could not save a recovery copy");
    expect(toastText("recovery-failed")).toContain("foo.ts");
    expect(w.lastToast("recovery-failed")?.action?.label).toBe("Copy text");
    await w.run(() => pressToastAction("recovery-failed"));
    expect(fake.clipboard).toEqual(["A EDITX"]);
  });

  it("Recovery toasts are not replaced", async () => {
    await conflictWithText("a.ts", "TA");
    await conflictWithText("b.ts", "TB");
    fake.refuseCopies = () => true;
    fake.handlers.set("delete_session", () => [{ kind: "branch_deleted", message: "wt/s1" }]);
    await w.switchSession("s2");
    await w.deleteSession("s1");

    await w.tick(7000);
    await w.tick(10_000);

    expect(fakeToast.raised.some((t) => t.message === "Branch deleted")).toBe(true);
    expect(w.lastToast("recovery-failed")?.message).toBe("Could not save a recovery copy");
    expect(w.lastToast("recovery-failed")?.description).toMatch(/^2 files: /);
    expect(fakeToast.live.map((t) => t.id)).toContain("recovery-failed");
    expect(w.lastToast("recovery-failed")?.duration).toBeNull();
    expect(fakeToast.dismissed).not.toContain("recovery-failed");
    await w.run(() => pressToastAction("recovery-failed"));
    expect(fake.clipboard).toHaveLength(1);
    expect(fake.clipboard[0]).toMatch(/a\.ts[^\n]*\nTA/);
    expect(fake.clipboard[0]).toMatch(/b\.ts[^\n]*\nTB/);
  });
});

describe("Recovered copies are announced at launch", () => {
  it.each([
    { copies: ["page.html"], shown: "/work/proj/page.html" },
    { copies: ["page.html", "other.ts"], shown: "2 files: " },
  ])("Show copy opens the folder: toast shows $shown", async ({ copies, shown }) => {
    for (const path of copies) seedCopy(path, null);
    await w.mountApp();
    expect(toastText("recovery-saved")).toContain(shown);
    expect(w.lastToast("recovery-saved")?.action?.label).toBe("Show copy");

    await w.run(() => pressToastAction("recovery-saved"));

    expect(fake.called("open_recovery_folder")).toHaveLength(1);
    expect(fake.opened).toEqual([]);
    const openers = fake.calls.filter((c) => /open/i.test(c.cmd) && JSON.stringify(c.args).includes("page.html"));
    expect(openers).toEqual([]);
  });

  it("An old copy the user never saw is kept", async () => {
    seedCopy("seen.ts", 5);
    seedCopy("unseen.ts", null);
    seedCopy("stale.ts", 31);

    await w.mountApp();

    expect(fake.copies.map((c) => c.content)).toEqual(["seen.ts", "unseen.ts"]);
    expect(recoveredToasts()).toHaveLength(1);
    expect(toastText("recovery-saved")).toContain("unseen.ts");

    await nextLaunch();

    expect(fake.copies).toHaveLength(2);
    expect(recoveredToasts()).toEqual([]);
  });
});
