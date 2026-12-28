// @vitest-environment happy-dom
import { fireEvent } from "@testing-library/react";
import { afterEach, beforeAll, describe, expect, it } from "vitest";
import { launch, type SpecArtifactWorld } from "@/test/specArtifactWorld";

let world: SpecArtifactWorld | null = null;

beforeAll(async () => {
  await import("@/components/layout/RightPanel");
}, 120_000);

afterEach(() => {
  world?.dispose();
  world = null;
});

const FILES = { "demo/proposal.md": "# Why", "demo/tasks.md": "# Tasks", "demo/specs/alpha/spec.md": "# Alpha" };

async function open() {
  world = await launch(FILES);
  await world.openChange("demo");
  return world;
}

const readingView = () => world!.panel().querySelector<HTMLElement>("[data-saved-doc] [data-scrollable]")!;
const focusInPanel = () => world!.panel().contains(document.activeElement);

describe("Another artifact keeps the focus in the panel", () => {
  it("stays in the panel after Shift+Left from the reading view", async () => {
    const w = await open();
    await w.run(() => readingView().focus());

    await w.keyDown({ key: "ArrowLeft", code: "ArrowLeft", shiftKey: true });
    await w.tick(50);

    expect(w.heading()).toBe("Tasks");
    expect(focusInPanel()).toBe(true);
  });

  it("stays in the panel after Enter on a spec of the list", async () => {
    const w = await open();
    await w.choose("Specs");

    await w.keyDown({ key: "Enter", code: "Enter" });
    await w.tick(50);

    expect(w.heading()).toBe("Alpha");
    expect(focusInPanel()).toBe(true);
  });
});

describe("The global comment box keeps its keys and gives the focus back", () => {
  async function commenting() {
    const w = await open();
    await w.annotate();
    await w.pressIcon("message-square");
    const input = w.globalInput()!;
    const scrollable = w.panel().querySelector<HTMLElement>("[data-scrollable], .overflow-y-auto")!;
    Object.defineProperty(scrollable, "scrollHeight", { value: 1000 });
    Object.defineProperty(scrollable, "clientHeight", { value: 100 });
    await w.run(() => input.focus());
    return { w, input };
  }

  it("keeps the keys that move its cursor", async () => {
    const { w, input } = await commenting();

    for (const key of ["ArrowUp", "ArrowDown", "Home", "End"]) {
      let passed = false;
      await w.run(() => void (passed = fireEvent.keyDown(input, { key, code: key })));
      expect(passed, key).toBe(true);
    }
  });

  it.each([
    ["Escape", { key: "Escape", code: "Escape" }],
    ["Ctrl+Enter", { key: "Enter", code: "Enter", ctrlKey: true }],
  ])("gives the focus back to the view on %s", async (_name, key) => {
    const { w, input } = await commenting();
    await w.run(() => void fireEvent.change(input, { target: { value: "why" } }));

    await w.run(() => void fireEvent.keyDown(input, key));

    expect(w.globalInput()).toBeNull();
    expect(focusInPanel()).toBe(true);
  });
});

describe("Deleting an annotation from the drawer keeps the spec open", () => {
  it("does not leave the open spec", async () => {
    world = await launch(FILES);
    world.stored("demo/specs/alpha/spec.md");
    await world.openChange("demo");
    await world.choose("Specs");
    await world.press(/alpha/);
    await world.tick(50);
    const opener = [...document.querySelectorAll("button")].find((b) => b.textContent === "1 annotation")!;
    await world.click(opener);
    const drawer = document.querySelector<HTMLElement>("[data-annotations-drawer]")!;
    await world.run(() => drawer.focus());

    await world.keyDown({ key: "Backspace", code: "Backspace" });
    await world.tick(50);

    expect(world.heading()).toBe("Alpha");
  });
});
