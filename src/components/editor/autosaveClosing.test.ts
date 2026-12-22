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

async function unsaveable(sessionId: string, path: string): Promise<void> {
  await w.open(sessionId, path, "A");
  fake.readOnly.add(fake.key(sessionId, path));
  await w.type(" EDITX");
}

function tabElement(host: HTMLElement, label: string): HTMLElement {
  const tab = [...host.querySelectorAll<HTMLElement>("[data-tab-active]")].find((el) => el.textContent?.includes(label));
  if (!tab) throw new Error(`no tab ${label}`);
  return tab;
}

describe("Unsaved changes indicator", () => {
  it("Plan with edits shows dot", async () => {
    await w.openPlanTab("plan:p", "p.md");
    await w.setDirty("plan:p");

    const bar = await w.showTabBar();

    expect(tabElement(bar, "p.md").querySelector(".rounded-full")).not.toBeNull();
  });

  it("Closing saves without asking", async () => {
    await w.open("s1", "foo.ts", "A");
    const bar = await w.showTabBar();
    await w.type(" EDITX");
    await w.tick(100);

    const dot = tabElement(bar, "foo.ts").querySelector("button");
    expect(dot?.getAttribute("aria-label")).toMatch(/close/i);
    await w.run(() => dot?.click());
    await w.tick(100);

    expect(w.disk("s1", "foo.ts")).toBe("A EDITX");
    expect(w.isOpen("s1", "foo.ts")).toBe(false);
    expect(w.dialog()).toBeNull();
  });

  it("Close unsaved tab confirms", async () => {
    await unsaveable("s1", "foo.ts");

    await w.closeTab("foo.ts");
    await w.tick(100);
    expect(w.dialog()).toMatchObject({ title: "Discard unsaved changes?", confirmLabel: "Discard" });
    expect(w.dialog()?.cancelLabel ?? "Cancel").toBe("Cancel");
    await w.answer(false);

    expect(w.isOpen("s1", "foo.ts")).toBe(true);
    expect(w.text()).toBe("A EDITX");

    await w.closeTab("foo.ts");
    await w.tick(100);
    await w.answer(true);

    expect(w.isOpen("s1", "foo.ts")).toBe(false);
  });

  it("The dialog stays bound to its session", async () => {
    await unsaveable("s2", "src/foo.ts");
    await unsaveable("s1", "src/foo.ts");
    await w.closeTab("src/foo.ts");
    await w.tick(100);
    expect(w.dialog()).not.toBeNull();

    await w.switchSession("s2");
    await w.closeTab("src/foo.ts");
    await w.tick(100);
    await w.answer(true);

    expect(w.isOpen("s1", "src/foo.ts")).toBe(false);
    expect(w.isOpen("s2", "src/foo.ts")).toBe(true);
    expect(w.dialog()).toBeNull();
  });

  it("An agent close never asks", async () => {
    await w.open("s1", "foo.ts", "A");
    await w.type(" EDITX");

    const result = await w.agentCloseActiveTab();
    await w.tick(100);

    expect(result).toMatchObject({ effect: false, reason: "tab_dirty" });
    expect(w.dialog()).toBeNull();
    expect(w.text()).toBe("A EDITX");
  });

  it("Agent closes that still work", async () => {
    await w.open("s1", "b.ts", "bee");
    await w.type(" DROP");
    expect(w.dirty("s1", "b.ts")).toBe(true);
    await w.agentDiscard("b.ts");
    await w.open("s1", "a.ts", "ay");

    const result = await w.agentCloseActiveTab();
    await w.tick(2000);

    expect(result).toMatchObject({ effect: true });
    expect(w.isOpen("s1", "a.ts")).toBe(false);
    expect(w.isOpen("s1", "b.ts")).toBe(false);
    expect(w.disk("s1", "b.ts")).toBe("bee");
  });
});

describe("A discarded tab reopened with Ctrl+Shift+T", () => {
  async function expectFreshTab(): Promise<void> {
    await w.reopen();
    await w.tick(100);
    expect(w.text()).toBe("A");
    expect(w.dirty("s1", "foo.ts")).toBe(false);
    expect(w.screen()).not.toContain("Not saved: ");
    expect(w.screen()).not.toContain("Autosave is paused");
  }

  it("shows the disk text after the Discard button", async () => {
    await unsaveable("s1", "foo.ts");
    await w.closeTab("foo.ts");
    await w.tick(100);
    await w.answer(true);
    fake.readOnly.clear();

    await expectFreshTab();
    await w.tick(2000);
    expect(w.disk("s1", "foo.ts")).toBe("A");
  });

  it("shows the disk text after an agent discard, and the old save that ends later leaves it alone", async () => {
    await w.open("s1", "foo.ts", "A");
    const gate = fake.hold("save_file_if_unchanged", "foo.ts");
    await w.type(" EDITX");
    await w.tick(1000);
    expect(gate.started).toBe(true);
    await w.agentDiscard("foo.ts");

    await expectFreshTab();
    gate.release("No space left on device (os error 28)");
    await w.tick(2000);

    expect(w.text()).toBe("A");
    expect(w.dirty("s1", "foo.ts")).toBe(false);
    expect(w.screen()).not.toContain("Not saved: ");
  });
});
