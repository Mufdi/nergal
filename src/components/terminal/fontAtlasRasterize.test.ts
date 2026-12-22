import { afterEach, describe, expect, it, vi } from "vitest";
import { FontAtlas, type FontMetrics } from "./fontAtlas";

interface Box {
  x: number;
  y: number;
  w: number;
  h: number;
}

const NERD_SYMBOL = "\u{f121}";
const GLYPH_WIDTHS: Record<string, number> = { "É": 8, [NERD_SYMBOL]: 14, "😀": 16 };

function recordingContext() {
  const clipStack: (Box | null)[] = [];
  let clip: Box | null = null;
  let lastRect: Box | null = null;
  const fills: { ch: string; clip: Box | null }[] = [];
  const ctx = {
    fillStyle: "",
    font: "",
    textBaseline: "",
    textAlign: "",
    clearRect: () => {},
    beginPath: () => {
      lastRect = null;
    },
    rect: (x: number, y: number, w: number, h: number) => {
      lastRect = { x, y, w, h };
    },
    clip: () => {
      clip = lastRect;
    },
    save: () => {
      clipStack.push(clip);
    },
    restore: () => {
      clip = clipStack.pop() ?? null;
    },
    translate: () => {},
    scale: () => {},
    measureText: (ch: string) => ({ width: GLYPH_WIDTHS[ch] ?? 8 }),
    fillText: (ch: string) => {
      fills.push({ ch, clip });
    },
  };
  return { ctx, fills, openClip: () => clip };
}

function atlasWith(ctx: ReturnType<typeof recordingContext>["ctx"]) {
  vi.stubGlobal("document", {
    createElement: () => ({ width: 0, height: 0, getContext: () => ctx }),
  });
  const metrics: FontMetrics = { cellWidth: 8, cellHeight: 16, baseline: 12, cssWidth: 8, cssHeight: 16 };
  return new FontAtlas(metrics, "monospace", 13, 1);
}

const target = { drawImage: () => {} } as unknown as CanvasRenderingContext2D;

describe("FontAtlas rasterize", () => {
  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it("Normal glyph stays in its slot", () => {
    const rec = recordingContext();
    const atlas = atlasWith(rec.ctx);
    atlas.drawGlyph(target, 0, 0, "É", "#fff", false, false, 1);
    expect(rec.fills).toEqual([{ ch: "É", clip: { x: 0, y: 0, w: 8, h: 16 } }]);
    expect(rec.openClip()).toBeNull();
  });

  it("Scaled and wide glyphs stay in their slots", () => {
    const rec = recordingContext();
    const atlas = atlasWith(rec.ctx);
    atlas.drawGlyph(target, 0, 0, NERD_SYMBOL, "#fff", false, false, 1);
    atlas.drawGlyph(target, 0, 0, "😀", "#fff", false, false, 2);
    expect(rec.fills).toEqual([
      { ch: NERD_SYMBOL, clip: { x: 0, y: 0, w: 8, h: 16 } },
      { ch: "😀", clip: { x: 8, y: 0, w: 16, h: 16 } },
    ]);
    expect(rec.openClip()).toBeNull();
  });
});
