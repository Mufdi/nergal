// @vitest-environment happy-dom
import { createWorld, SESSION, type World } from "@/test/translationWorld";
import { backend } from "@/test/translationBackend";
import { describe, expect, it } from "vitest";

const CHANGED = "The document changed";

function watchForChangedNotice(world: World) {
  const seen: string[] = [];
  const observer = new MutationObserver(() => {
    const text = world.panel().textContent ?? "";
    if (text.includes(CHANGED)) seen.push(text);
  });
  observer.observe(world.panel(), { childList: true, subtree: true, characterData: true });
  return { seen, stop: () => observer.disconnect() };
}

describe("translation in every view", () => {
  it("Each view offers the translation", async () => {
    const views: [string, (world: World) => Promise<void>][] = [
      [
        "spec artifact",
        async (world) => {
          backend.artifacts.set("lean/proposal.md", "Hello");
          await world.openSpec("lean");
        },
      ],
      [
        "vault note",
        async (world) => {
          backend.notes.set("A.md", "Hello");
          await world.openNote("A.md");
        },
      ],
      ["markdown preview", (world) => world.openFile("/work/proj/a.md", "Hello", "preview")],
    ];
    for (const [view, open] of views) {
      const world = await createWorld();
      await open(world);
      expect(world.blocks(), view).toContain("Hello");

      await world.leaderJ();
      expect(backend.requests.map((r) => r.args.passages), view).toEqual([["Hello"]]);
      expect(backend.requests[0].args.sessionId, view).toBe(SESSION);
      await world.answer(0, { Hello: "Hola" });

      expect(world.blocks(), view).toContain("Hola");
      expect(world.blocks(), view).not.toContain("Hello");
      expect(world.notices(), view).toContain("AI translation (Spanish)");
    }
  });

  it("Source and refused previews have no button", async () => {
    const world = await createWorld();
    await world.openFile("/work/proj/small.md", "# Ten char", "source");
    await world.leaderJ();
    expect(world.translateButton()).toBeNull();

    await world.openFile("/work/proj/big.md", "a".repeat(262_145), "preview");
    await world.leaderJ();
    expect(world.translateButton()).toBeNull();
    expect(backend.called("translate_passages")).toEqual([]);

    await world.openFile("/work/proj/small.md", "# Ten char", "preview");
    expect(world.translateButton()).not.toBeNull();
  });

  it("Looking at another document changes nothing", async () => {
    const world = await createWorld();
    await world.enableWikilinks();
    backend.artifacts.set("one/proposal.md", "Proposal one");
    backend.artifacts.set("one/tasks.md", "Tasks one");
    backend.artifacts.set("two/proposal.md", "Proposal two");
    backend.notes.set("A.md", "Alpha note\n\n[[B]]");
    backend.notes.set("B.md", "Bravo note\n\n[[A]]");
    await world.openSpec("one");
    await world.translate();
    await world.answer(0, { "Proposal one": "Propuesta uno" });
    expect(world.blocks()).toContain("Propuesta uno");
    await world.openNote("A.md");
    await world.translate();
    const running = world.sent(1).args;
    expect(running.passages).toContain("Alpha note");

    const watch = watchForChangedNotice(world);
    await world.activate("spec-one");
    await world.click(world.textButton("Tasks"), "Tasks tab");
    expect(world.blocks()).toContain("Tasks one");
    await world.openSpec("two");
    expect(world.blocks()).toContain("Proposal two");
    expect(world.notices()).toBe("");
    await world.activate("spec-one");
    await world.click(world.textButton("Proposal"), "Proposal tab");
    expect(world.blocks()).toContain("Propuesta uno");

    await world.activate("note-A.md");
    const link = (name: string) => world.visible("a").find((a) => a.textContent === name) ?? null;
    await world.click(link("B"), "wikilink B");
    expect(world.blocks()).toContain("Bravo note");
    await world.click(link("A"), "wikilink A");
    watch.stop();

    expect(watch.seen).toEqual([]);
    expect(backend.called("cancel_translation")).toEqual([]);
    expect(backend.requests).toHaveLength(2);
    await world.answer(1, (passage) => (passage === "Alpha note" ? "Nota alfa" : passage));
    expect(world.blocks()).toContain("Nota alfa");
  });

  it("A failed read is not a change", async () => {
    const world = await createWorld();
    backend.artifacts.set("one/proposal.md", "Proposal one");
    await world.openSpec("one");
    await world.translate();
    await world.answer(0, { "Proposal one": "Propuesta uno" });

    const watch = watchForChangedNotice(world);
    await world.click(world.textButton("Tasks"), "Tasks tab");
    expect(world.panel().textContent).toContain("File not found");
    expect(world.translateButton()).toBeNull();
    await world.click(world.textButton("Proposal"), "Proposal tab");
    watch.stop();

    expect(world.blocks()).toContain("Propuesta uno");
    expect(watch.seen).toEqual([]);
    expect(backend.requests).toHaveLength(1);
  });
});
