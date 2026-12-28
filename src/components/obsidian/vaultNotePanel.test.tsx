// @vitest-environment happy-dom
import { fireEvent, within } from "@testing-library/react";
import { afterEach, beforeAll, describe, expect, it } from "vitest";
import { visiblePanelButtonTypes } from "@/components/layout/topBarPanels";
import { fake } from "@/test/fakeFileBackend";
import { launch, type VaultNoteWorld } from "@/test/vaultNoteWorld";

let world: VaultNoteWorld | null = null;

// The first import of the panel tree outlasts the default test timeout on a loaded machine.
beforeAll(async () => {
  await import("@/components/layout/RightPanel");
}, 120_000);

afterEach(() => {
  world?.dispose();
  world = null;
});

const OFFER = "Pinned note updated";

/// A note pinned to the running session `s1`, open in its editor.
async function pinnedInEditor(notes: Record<string, string> = { "Plan.md": "one" }) {
  world = await launch(notes);
  await world.pin("s1", "Plan.md");
  await world.openNote("Plan.md");
  await world.edit();
  return world;
}

describe("Hot reload of pinned notes", () => {
  it("The re-inject offer waits for the editor", async () => {
    const w = await pinnedInEditor();
    await w.type(" two");
    await w.tick(1000);
    await w.type(" three");
    await w.tick(1000);
    expect(w.writes).toHaveLength(2);
    await w.tick(3000);
    await w.type(" four");
    expect(w.raisedToasts(OFFER)).toEqual([]);

    await w.tick(50);
    await w.edit();
    let onDisk: string | null = null;
    for (let ms = 0; ms < 10_000; ms += 100) {
      await w.tick(100);
      if (w.raisedToasts(OFFER).length > 0) onDisk ??= w.read("Plan.md");
    }

    expect(w.raisedToasts(OFFER)).toHaveLength(1);
    expect(onDisk).toBe("one two three four");
  });

  it("Edited pinned note offers re-injection", async () => {
    world = await launch({ "Plan.md": "one" });
    const w = world;
    await w.pin("s1", "Plan.md");
    w.outside("Plan.md", "two");
    await w.tick(1000);

    expect(w.raisedToasts(OFFER)).toHaveLength(1);
    expect(w.liveToast(OFFER)?.action?.label).toBe("Re-inject updated version");
    await w.tick(10_000);
    expect(w.reinjected).toEqual([]);
  });

  it("Re-inject writes the refreshed note to the live session", async () => {
    world = await launch({ "Plan.md": "one" });
    const w = world;
    await w.pin("s1", "Plan.md");
    w.outside("Plan.md", "two");
    await w.tick(1000);

    await w.run(() => w.liveToast(OFFER)!.action!.onClick());

    // The backend reads the file and writes the labeled block; the app asks for it once.
    expect(w.reinjected).toEqual([{ sessionId: "s1", path: w.abs("Plan.md") }]);
  });

  it("A held offer of a stopped session and of an unpinned note does not show", async () => {
    const w = await pinnedInEditor();
    await w.pin("s2", "Plan.md");
    w.pins.set("s3", [w.abs("Plan.md")]);
    await w.run(() => {
      w.appStore.set(w.sessionColors.liveSessionIdsAtom, new Set(["s1", "s2", "s3"]));
      w.appStore.set(w.pinnedNotes.pinnedNotesMapAtom, (prev) => ({ ...prev, s3: [w.abs("Plan.md")] }));
    });
    await w.type(" two");
    await w.tick(1000);
    expect(w.raisedToasts(OFFER)).toEqual([]);

    await w.run(() => {
      w.appStore.set(w.sessionColors.liveSessionIdsAtom, new Set(["s2", "s3"]));
      w.appStore.set(w.pinnedNotes.pinnedNotesMapAtom, (prev) => ({ ...prev, s2: [] }));
    });
    await w.edit();
    await w.tick(5000);

    expect(w.raisedToasts(OFFER).map((toast) => toast.id)).toEqual([`pinned-note:s3:${w.abs("Plan.md")}`]);
  });
});

/// The Obsidian panel with no note tab open: the finder.
async function finder(options: { searchSubdir?: string | null } = {}) {
  world = await launch({ "Plan.md": "# Plan" }, options);
  const w = world;
  const found = [{ path: w.abs("Plan.md"), lineNumber: null, lineText: "Plan", scope: "vault", score: 1, title: null }];
  fake.handlers.set("search", () => found);
  await w.run(() => w.appStore.set(w.rightPanel.activePanelViewAtom, "obsidiannote"));
  await w.tick(50);
  const input = () => within(w.panel()).getByRole("textbox", { name: "Find a vault note" });
  return {
    w,
    async query(text: string) {
      await w.run(() => void fireEvent.change(input(), { target: { value: text } }));
      await w.tick(300);
    },
    async key(init: KeyboardEventInit) {
      await w.run(() => void fireEvent.keyDown(input(), init));
      await w.tick(300);
    },
    lastSubdir: () => w.called("search").slice(-1)[0]?.args.vaultSubdir,
  };
}

const CTRL_D = { key: "d", code: "KeyD", ctrlKey: true };

describe("Obsidian reading panel", () => {
  it("Open the panel and read a pinned note", async () => {
    world = await launch({ "Plan.md": "# Heading\n\n[[Other]]", "Todo.md": "todo" });
    const w = world;
    w.pins.set("s1", [w.abs("Plan.md"), w.abs("Todo.md")]);
    await w.run(() => void w.appStore.set(w.pinnedNotes.loadPinnedNotesAtom, "s1"));
    await w.run(() => w.appStore.set(w.rightPanel.activePanelViewAtom, "obsidiannote"));
    await w.tick(50);
    expect(w.screen()).toContain("Plan");
    expect(w.screen()).toContain("Todo");

    await w.activate("Plan.md");
    expect(w.heading()).toBe("Heading");
    expect(w.reading()!.querySelector("a")?.textContent).toBe("Other");

    const secret = "/elsewhere/Secret.md";
    w.files.set(secret, "secret text");
    await w.run(() =>
      w.appStore.set(w.rightPanel.openTabAction, {
        tab: { id: `obsidiannote:${secret}`, type: "obsidiannote", label: "Secret", data: { path: secret } },
      }),
    );
    await w.tick(50);
    expect(w.screen()).not.toContain("secret text");
    expect(`${w.screen()} ${w.toasts().join(" ")}`).toContain("note is outside the configured vault");
  });

  it("Finder scope defaults to whole vault and toggles to the configured subdir", async () => {
    const scoped = await finder({ searchSubdir: "Notes" });
    await scoped.query("Pl");
    expect(scoped.lastSubdir()).toBeNull();
    await scoped.key(CTRL_D);
    expect(scoped.lastSubdir()).toBe("Notes");
    await scoped.key(CTRL_D);
    expect(scoped.lastSubdir()).toBeNull();
    scoped.w.dispose();
    const { cleanup } = await import("@testing-library/react");
    cleanup();

    const whole = await finder();
    await whole.query("Pl");
    const searches = whole.w.called("search").length;
    await whole.key(CTRL_D);
    expect(whole.lastSubdir()).toBeNull();
    expect(whole.w.called("search")).toHaveLength(searches);
  });

  it("Pinning from the panel feeds the injection set", async () => {
    const { w, query, key } = await finder();
    await query("Pl");

    await key({ key: "Enter", code: "Enter", shiftKey: true });

    const args = { sessionId: "s1", path: w.abs("Plan.md") };
    expect(w.called("pin_vault_note").map((call) => call.args)).toEqual([args]);
    expect(w.appStore.get(w.pinnedNotes.pinnedNotesMapAtom).s1).toEqual([w.abs("Plan.md")]);
  });

  it("Panel entry point hidden without a vault", async () => {
    world = await launch({}, { vaultRoot: null });
    const w = world;
    const buttons = () =>
      visiblePanelButtonTypes({
        planAvailable: true,
        obsidianEnabled: w.appStore.get(w.obsidian.obsidianEnabledAtom),
        clickupConfigured: false,
        linearConfigured: false,
        crossSessionEnabled: false,
        agentControlEnabled: false,
      });
    expect(buttons()).not.toContain("obsidiannote");

    await w.run(() =>
      w.appStore.set(w.obsidian.obsidianConfigAtom, { ...w.obsidian.obsidianDefaultConfig, vault_root: w.abs("") }),
    );
    expect(buttons()).toContain("obsidiannote");
  });
});
