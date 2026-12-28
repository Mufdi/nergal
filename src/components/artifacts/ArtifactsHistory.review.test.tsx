// @vitest-environment happy-dom
import { screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

vi.mock("@tauri-apps/api/core", async (importOriginal) =>
  (await import("@/test/artifactsBackend")).mockCore(await importOriginal<object>()),
);
vi.mock("@tauri-apps/api/event", async () => (await import("@/test/artifactsBackend")).mockEvent());
vi.mock("@tauri-apps/plugin-shell", async () => (await import("@/test/artifactsBackend")).mockShell());

import { artifact, createArtifactsWorld } from "@/test/artifactsWorld";

describe("two groups in a long list", () => {
  it("The first row brings its heading into view", async () => {
    const world = await createArtifactsWorld({
      list: () => ({ conversation: "c2", entries: [artifact("A"), artifact("B", { earlier: true })] }),
    });
    const list = screen.getByText("This conversation").closest("ul")!;
    await world.keys("{ArrowDown}");
    expect(world.selected()).toContain("Title B");
    // happy-dom has no layout, so the scrolled state is set by hand.
    list.scrollTop = 200;

    await world.keys("{ArrowUp}");

    expect(world.selected()).toContain("Title A");
    expect(list.scrollTop).toBe(0);
  });
});
