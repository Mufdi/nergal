// @vitest-environment happy-dom
import { EditorView } from "@codemirror/view";
import { act, render, screen } from "@testing-library/react";
import { Provider } from "jotai";
import { describe, expect, it, vi } from "vitest";

const MERGED = "a\n<<<<<<< HEAD\nours\n=======\ntheirs\n>>>>>>> branch\nb\n";

vi.mock("@/lib/tauri", () => ({
  invoke: vi.fn(async (cmd: string) => {
    if (cmd === "get_conflicted_files") return ["a.ts"];
    if (cmd === "get_file_conflict_versions") return { ours: "a\nours\nb\n", theirs: "a\ntheirs\nb\n", merged: MERGED };
    return false;
  }),
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));

import { ConflictsPanel } from "@/components/git/ConflictsPanel";
import { configAtom } from "@/stores/config";
import { conflictedFilesMapAtom } from "@/stores/git";
import { appStore } from "@/stores/jotaiStore";
import { activeSessionIdAtom } from "@/stores/workspace";

const frames = () =>
  act(async () => {
    for (let i = 0; i < 6; i += 1) await new Promise((resolve) => requestAnimationFrame(resolve));
  });

describe("conflict connectors on a text scale change", { timeout: 30_000 }, () => {
  it("are recomputed after the editors measure", async () => {
    const log: string[] = [];
    const measure = EditorView.prototype.requestMeasure;
    vi.spyOn(EditorView.prototype, "requestMeasure").mockImplementation(function (this: EditorView, request) {
      if (!request) log.push("measure");
      measure.call(this, request);
    });
    const blockAt = EditorView.prototype.lineBlockAt;
    vi.spyOn(EditorView.prototype, "lineBlockAt").mockImplementation(function (this: EditorView, pos) {
      log.push("block");
      return blockAt.call(this, pos);
    });
    appStore.set(activeSessionIdAtom, "s1");
    // The panel breaks its hook order when the list fills after the first render, so it starts filled.
    appStore.set(conflictedFilesMapAtom, { s1: ["a.ts"] });
    render(
      <Provider store={appStore}>
        <ConflictsPanel sessionId="s1" />
      </Provider>,
    );
    await screen.findByText("Merged (editable)");
    await frames();
    // The strips draw from line positions, so this proves the probe sees them.
    expect(log).toContain("block");
    log.length = 0;

    act(() => appStore.set(configAtom, (cfg) => ({ ...cfg, panel_text_scale: 150 })));
    await frames();

    expect(log).toContain("measure");
    expect(log.slice(log.lastIndexOf("measure"))).toContain("block");
  });
});
