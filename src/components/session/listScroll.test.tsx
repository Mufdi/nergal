// @vitest-environment happy-dom
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { createStore, Provider } from "jotai";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@/lib/tauri", () => ({
  invoke: vi.fn(async () => undefined),
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));

import { ProjectPickerModal } from "@/components/session/ProjectPickerModal";
import type { Workspace } from "@/stores/workspace";

const workspaces = Array.from({ length: 20 }, (_, i) => ({
  id: `w${i + 1}`,
  name: `project-${i + 1}`,
  sessions: [],
})) as unknown as Workspace[];

let scrolled: (string | null)[] = [];

beforeEach(() => {
  scrolled = [];
  vi.spyOn(Element.prototype, "scrollIntoView").mockImplementation(function (this: Element, options) {
    // Any other alignment moves rows that are already visible.
    if (JSON.stringify(options) === '{"block":"nearest"}') scrolled.push(this.textContent);
  });
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

function renderPicker(preselectedId?: string) {
  render(
    <Provider store={createStore()}>
      <ProjectPickerModal
        open
        onOpenChange={() => {}}
        workspaces={workspaces}
        preselectedId={preselectedId}
        onPick={() => {}}
      />
    </Provider>,
  );
}

const lastScrolled = () => scrolled[scrolled.length - 1];

describe("ProjectPickerModal list scroll", () => {
  it.each([
    { name: "the next row on ArrowDown", key: "ArrowDown", row: "2project-20 sessions" },
    { name: "the last row on ArrowUp from the first", key: "ArrowUp", row: "project-200 sessions" },
  ])("scrolls $name", async ({ key, row }) => {
    renderPicker();
    const first = await screen.findByText("project-1");
    await vi.waitFor(() => expect(lastScrolled()).toBe("1project-10 sessions"));

    fireEvent.keyDown(first, { key });

    await vi.waitFor(() => expect(lastScrolled()).toBe(row));
  });

  it("scrolls the preselected row on open", async () => {
    renderPicker("w15");

    await vi.waitFor(() => expect(lastScrolled()).toBe("project-150 sessions"));
  });
});
