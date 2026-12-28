// @vitest-environment happy-dom
import { act, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

vi.mock("@tauri-apps/api/core", async (importOriginal) =>
  (await import("@/test/artifactsBackend")).mockCore(await importOriginal<object>()),
);
vi.mock("@tauri-apps/api/event", async () => (await import("@/test/artifactsBackend")).mockEvent());
vi.mock("@tauri-apps/plugin-shell", async () => (await import("@/test/artifactsBackend")).mockShell());

import { appStore } from "@/stores/jotaiStore";
import { activeSessionIdAtom } from "@/stores/workspace";
import { pageOf, type Entry, type Listing } from "@/test/artifactsBackend";
import { artifact, createArtifactsWorld, deferred, sent, settle } from "@/test/artifactsWorld";

const EMPTY = "No artifacts published in this conversation.";
const CURRENT = "This conversation";
const EARLIER = "Earlier in this session";
const GALLERY = "All account artifacts";
const GALLERY_URL = "https://claude.ai/code/artifacts";

const listing = (...entries: Entry[]): Listing => ({ conversation: "c2", entries });
const earlier = (id: string, over: Partial<Entry> = {}) => artifact(id, { earlier: true, ...over });

function expectInOrder(...texts: string[]) {
  const nodes = texts.map((text) => screen.getByText(text));
  const onPage = [...nodes].sort((a, b) =>
    a.compareDocumentPosition(b) & Node.DOCUMENT_POSITION_FOLLOWING ? -1 : 1,
  );
  expect(onPage.map((node) => node.textContent)).toEqual(texts);
}

describe("two groups", () => {
  it("Earlier publishes appear below the current ones", async () => {
    await createArtifactsWorld({
      list: () => listing(artifact("b2", { title: "Dash" }), earlier("a1", { title: "Report" })),
    });

    expectInOrder(CURRENT, "Dash", EARLIER, "Report");
  });

  it("No earlier publishes shows no headings", async () => {
    await createArtifactsWorld({ list: () => listing(artifact("a1", { earlier: false })) });

    expect(screen.queryByText("Title a1")).not.toBeNull();
    expect(screen.queryByText(CURRENT)).toBeNull();
    expect(screen.queryByText(EARLIER)).toBeNull();
  });

  it("Only earlier publishes", async () => {
    await createArtifactsWorld({ list: () => listing(earlier("a1", { title: "Report" })) });

    expectInOrder(CURRENT, EMPTY, EARLIER, "Report");
  });

  it("Arrow keys cross the two groups", async () => {
    const world = await createArtifactsWorld({ list: () => listing(artifact("A"), earlier("B")) });
    expect(screen.queryByText(EARLIER)).not.toBeNull();
    expect(world.selected()).toContain("Title A");

    await world.keys("{ArrowDown}");
    await world.keys("{Enter}");

    expect(sent.reads).toEqual(["B"]);
    const outer = new DOMParser().parseFromString(world.frame()!.getAttribute("srcdoc")!, "text/html");
    expect(outer.querySelector("iframe")?.getAttribute("srcdoc")).toBe(pageOf("B"));
  });

  it("A reload keeps the selection across groups", async () => {
    let entries = [earlier("B")];
    const world = await createArtifactsWorld({ list: () => listing(...entries) });
    expect(screen.queryByText(EARLIER)).not.toBeNull();
    expect(world.selected()).toContain("Title B");
    entries = [artifact("C"), artifact("B")];

    await world.hook("stop");
    expect(screen.queryByText("Title C")).not.toBeNull();
    await world.keys("o");

    expect(world.selected()).toContain("Title B");
    expect(sent.opened).toEqual(["https://claude.ai/code/artifact/B"]);
  });
});

describe("account gallery", () => {
  const gallery = () => screen.queryByRole("button", { name: GALLERY });

  it("The gallery control opens the fixed address", async () => {
    const world = await createArtifactsWorld({ list: () => listing(artifact("A")) });
    const control = screen.getByRole("button", { name: GALLERY });

    await world.click(control);

    expect(sent.opened).toEqual([GALLERY_URL]);
    expect(sent.reads).toEqual([]);
    expect(world.zone.contains(document.activeElement)).toBe(true);
    // A button that keeps the focus would open the gallery again on Enter.
    expect(document.activeElement).not.toBe(control);
  });

  it.each([
    ["loading", () => deferred<Listing>().promise, "claude-code", "Loading…"],
    ["empty", () => listing(), "claude-code", EMPTY],
    ["failed", () => Promise.reject("failed to read"), "claude-code", "Could not read the artifacts."],
    ["a Codex session", () => listing(), "codex", "Artifacts come from Claude Code sessions."],
  ])("The gallery control shows without publishes (%s)", async (_state, list, agent, message) => {
    await createArtifactsWorld({ list }, agent);

    expect(screen.queryByText(message)).not.toBeNull();
    expect(gallery()).not.toBeNull();
  });

  it("The gallery control shows without publishes (no session)", async () => {
    await createArtifactsWorld({ list: () => listing() });

    act(() => appStore.set(activeSessionIdAtom, null));
    await settle();

    expect(screen.queryByText(EMPTY)).not.toBeNull();
    expect(gallery()).not.toBeNull();
  });
});
