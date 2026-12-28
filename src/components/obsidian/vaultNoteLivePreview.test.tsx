// @vitest-environment happy-dom
import { createElement } from "react";
import { afterEach, beforeAll, describe, expect, it } from "vitest";
import { fake } from "@/test/fakeFileBackend";
import { launch, type VaultNoteWorld } from "@/test/vaultNoteWorld";
import { clickAt } from "@/lib/livePreview/harness";

let world: VaultNoteWorld | null = null;

// The first import of the panel tree outlasts the default test timeout on a loaded machine.
beforeAll(async () => {
  await import("@/components/layout/RightPanel");
  await import("@/components/scratchpad/ScratchpadPanel");
}, 120_000);

afterEach(() => {
  world?.dispose();
  world = null;
});

async function editing(text: string) {
  world = await launch({ "Plan.md": text });
  await world.openNote("Plan.md");
  await world.edit();
  return world;
}

const heading = (line: HTMLElement) => /cm-lp-h\d/.exec(line.className)?.[0] ?? null;

const BOLD = ["bold", "600", "700"];
/// The heading color of the light highlight style, which the harness selects.
const HEADING_COLOR = "#7c3aed";

/// The computed style of every element that paints text on the line.
function styles(line: HTMLElement) {
  const leaves = [line, ...line.querySelectorAll<HTMLElement>("*")].filter((el) =>
    [...el.childNodes].some((node) => node.nodeType === Node.TEXT_NODE && node.textContent),
  );
  return leaves.map((el) => {
    const style = getComputedStyle(el);
    return {
      weight: style.fontWeight || "normal",
      color: style.color,
      decoration: style.textDecoration || "none",
    };
  });
}

describe("Live preview in the note editor", () => {
  it("The note editor follows the live preview mode", async () => {
    const w = await editing("text\n## Two");
    await w.select(0);
    expect([w.line(2).textContent, heading(w.line(2))]).toEqual(["Two", "cm-lp-h2"]);

    await w.press("Live preview");

    expect([w.line(2).textContent, heading(w.line(2))]).toEqual(["## Two", null]);
    fake.handlers.set("scratchpad_get_path", () => "/scratch/A");
    fake.handlers.set("scratchpad_get_geometry", () => null);
    fake.handlers.set("scratchpad_list_tabs", () => [{ tab_id: "t1", position: 0, last_modified_ms: 0 }]);
    fake.handlers.set("scratchpad_read_tab", () => "## S\nend");
    const [{ ScratchpadPanel }, scratchpad] = await Promise.all([
      import("@/components/scratchpad/ScratchpadPanel"),
      import("@/stores/scratchpad"),
    ]);
    w.mount(createElement(ScratchpadPanel));
    await w.run(() => w.appStore.set(scratchpad.scratchpadOpenAtom, true));
    await w.tick(100);
    const pad = document.querySelector<HTMLElement>("[data-floating-panel-id='scratchpad']")!;
    expect(pad.querySelector(".cm-line")!.textContent).toBe("## S");
  });

  it("Frontmatter shows as source", async () => {
    const w = await editing("---\ntags: a\n---\n# Plan\n\nplain");
    await w.select(w.text().length);

    for (const mode of ["live preview", "source"]) {
      if (mode === "source") await w.press("Live preview");
      // Without these two the checks below could pass on a style engine that computes nothing.
      expect(styles(w.line(4)).map((s) => s.color), mode).toContain(HEADING_COLOR);
      expect(styles(w.line(4)).some((s) => BOLD.includes(s.weight)), mode).toBe(true);
      expect([1, 2, 3].map((n) => w.line(n).textContent), mode).toEqual(["---", "tags: a", "---"]);
      for (const n of [1, 2, 3]) {
        const where = `${mode}, line ${n}`;
        expect(heading(w.line(n)), where).toBeNull();
        expect(w.line(n).querySelector(".cm-lp-hr"), where).toBeNull();
        for (const style of styles(w.line(n))) {
          expect(BOLD, where).not.toContain(style.weight);
          expect(style.color, where).not.toBe(HEADING_COLOR);
          expect(style.decoration, where).toBe("none");
        }
      }
    }
  });

  it("Links open from the editor", async () => {
    const w = await editing("[[Other]] and [site](https://example.com)\nend");
    await w.select(w.text().length);

    for (const needle of ["Other", "site"]) {
      await w.run(() => clickAt(w.view(), w.text().indexOf(needle) + 1, { ctrlKey: true }));
    }

    expect(w.obsidianUris).toEqual(["obsidian://open?vault=V&file=Other"]);
    expect(w.opened).toEqual(["https://example.com"]);
  });
});
