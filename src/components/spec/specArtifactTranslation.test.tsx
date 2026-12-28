// @vitest-environment happy-dom
import { createWorld } from "@/test/translationWorld";
import { backend } from "@/test/translationBackend";
import { acceptWrites, editorOf, nextPoll, restoreBackend } from "@/test/translationEditing";
import { afterEach, describe, expect, it } from "vitest";

afterEach(restoreBackend);

async function translatedProposal() {
  const world = await createWorld();
  acceptWrites((_cmd, content, args) => backend.artifacts.set(`${args.changeName}/${args.artifactPath}`, content));
  backend.artifacts.set("one/proposal.md", "Hello");
  await world.openSpec("one");
  await world.translate();
  await world.answer(0, { Hello: "Hola" });
  expect(world.blocks()).toContain("Hola");
  return { world, editor: editorOf(world) };
}

describe("The translation of a spec artifact", () => {
  it("never takes the text of the editor", async () => {
    const { world, editor } = await translatedProposal();

    await editor.toggle();
    expect(editor.shown()).toBe(true);
    expect(world.translateButton()).toBeNull();
    expect(world.notices()).toBe("");
    await editor.type(" world");
    await world.leaderJ();
    expect(world.translateButton()).toBeNull();
    expect(backend.requests).toHaveLength(1);

    await editor.toggle();
    expect(world.blocks()).toContain("Hello world");
    expect(world.notices()).toContain("The document changed");
    await world.translate();
    expect(world.sent(1).args.passages).toEqual(["Hello world"]);
  });

  it("is stale after the file changes on disk", async () => {
    const { world } = await translatedProposal();

    backend.artifacts.set("one/proposal.md", "Bye");
    await nextPoll();

    expect(world.blocks()).toContain("Bye");
    expect(world.notices()).toContain("The document changed");
    expect(backend.requests).toHaveLength(1);
  });
});
