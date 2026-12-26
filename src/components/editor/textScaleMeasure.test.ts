// @vitest-environment happy-dom
import { EditorView } from "@codemirror/view";
import { describe, expect, it, vi } from "vitest";

vi.mock("@/lib/tauri", () => ({
  invoke: vi.fn(async () => undefined),
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));

import { remeasureOnTextScale } from "@/components/editor/textScaleMeasure";
import { configAtom } from "@/stores/config";
import { appStore } from "@/stores/jotaiStore";

const variable = () => document.documentElement.style.getPropertyValue("--panel-text-scale");
const scale = (percent: number) => appStore.set(configAtom, (cfg) => ({ ...cfg, panel_text_scale: percent }));
const nextFrames = () => new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)));

// No App is mounted here: the variable has to be in place without waiting for a React render.
describe("editor measure on a text scale change", () => {
  it("measures with the new scale already on the root, from startup on", async () => {
    scale(120);
    const view = new EditorView({ doc: "a", extensions: [remeasureOnTextScale], parent: document.body });
    expect(variable()).toBe("1.2");

    await nextFrames();
    const measured: string[] = [];
    vi.spyOn(view, "requestMeasure").mockImplementation(() => void measured.push(variable()));
    scale(150);
    await nextFrames();

    expect(measured).toContain("1.5");
    expect(measured.filter((value) => value !== "1.5")).toEqual([]);
    view.destroy();
  });
});
