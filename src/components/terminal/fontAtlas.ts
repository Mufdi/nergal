/// Lazy glyph cache rendered into an offscreen canvas.
///
/// The hot path (draw a cell) is `drawGlyph` — it either blits a previously
/// rasterized glyph via `drawImage`, or rasterizes on demand and caches the
/// resulting tile's coordinates. Bg colors are drawn separately as solid
/// rects by the renderer; the atlas only stores foreground glyph pixels
/// keyed by (char, fg, bold, italic).
///
/// Why not pre-rasterize ASCII: the extra complexity (variants per style,
/// theme-change invalidation, atlas growth) buys little in Phase 4 because
/// the lazy path already caches on first use. Revisit if measurement says so.

export interface FontMetrics {
  /// Cell width in device pixels (DPR-scaled).
  cellWidth: number;
  /// Cell height in device pixels (DPR-scaled).
  cellHeight: number;
  /// Baseline offset (from top of cell, device pixels).
  baseline: number;
  /// CSS pixel sizes for layout.
  cssWidth: number;
  cssHeight: number;
}

interface GlyphSlot {
  x: number;
  y: number;
}

/// Pictographics (emoji) are roughly square at the font's pxSize, but a
/// monospace cell is only ~0.6 × pxSize wide. Painting them into a single
/// cell clips ~30% of each side. Treat them as "wide" cells (the same
/// concept terminals use for CJK and other East-Asian-Wide chars): the
/// glyph occupies two columns, the second of which the snapshot carries as a
/// continuation cell with an empty `ch`.
const EMOJI_RE = /\p{Extended_Pictographic}/u;

export function atlasKey(ch: string, fg: string, bold: boolean, italic: boolean, span: 1 | 2): string {
  return `${ch} ${fg} ${bold ? "1" : "0"} ${italic ? "1" : "0"} ${span}`;
}

export function slotWidthPx(span: 1 | 2, cellWidth: number): number {
  return cellWidth * span;
}

export function isWideCell(ch: string): boolean {
  return ch.length > 0 && EMOJI_RE.test(ch);
}

/// Nerd Font symbols are ~1 em wide against a ~0.6 em cell; the 5% slack keeps
/// ordinary text glyphs on the unscaled path.
export function glyphFitScale(glyphWidth: number, cellWidth: number): number {
  if (glyphWidth <= 0 || glyphWidth <= cellWidth * 1.05) return 1;
  return cellWidth / glyphWidth;
}

export function measureFont(
  family: string,
  cssSize: number,
  lineHeight: number,
  dpr: number,
): FontMetrics {
  const probe = document.createElement("canvas");
  const ctx = probe.getContext("2d");
  if (!ctx) throw new Error("2d context unavailable");

  // `measureText` uses the DPR-scaled font when the probe context is scaled;
  // keep the math symmetric with the renderer so cell sizes line up.
  const pxSize = Math.round(cssSize * dpr);
  ctx.font = `${pxSize}px ${family}`;
  const sample = ctx.measureText("M");
  const cellWidth = Math.max(1, Math.round(sample.width));
  const cellHeight = Math.max(1, Math.round(pxSize * lineHeight));
  // Place the baseline roughly 2/3 down; most monospace fonts read well here.
  const baseline = Math.round(cellHeight * 0.78);

  return {
    cellWidth,
    cellHeight,
    baseline,
    cssWidth: cellWidth / dpr,
    cssHeight: cellHeight / dpr,
  };
}

export class FontAtlas {
  private canvas: HTMLCanvasElement;
  private ctx: CanvasRenderingContext2D;
  private slots = new Map<string, GlyphSlot>();
  private nextX = 0;
  private nextY = 0;
  private readonly family: string;
  private readonly pxSize: number;
  private readonly columns: number;
  private readonly rows: number;

  constructor(
    private readonly metrics: FontMetrics,
    family: string,
    cssSize: number,
    dpr: number,
  ) {
    this.family = family;
    this.pxSize = Math.round(cssSize * dpr);
    // 128 cells per row is plenty wide; 128 rows gives room for ~16k glyph
    // variants which is well past realistic need. Growth strategy is a TODO
    // if this ever gets close to full.
    this.columns = 128;
    this.rows = 128;
    this.canvas = document.createElement("canvas");
    this.canvas.width = metrics.cellWidth * this.columns;
    this.canvas.height = metrics.cellHeight * this.rows;
    const ctx = this.canvas.getContext("2d", { alpha: true });
    if (!ctx) throw new Error("atlas 2d context unavailable");
    this.ctx = ctx;
  }

  /// Draw a single glyph into the target context at (dx, dy) — rasterizing
  /// it into the atlas first if this is the first time we see this variant.
  /// `span` is the cell width the snapshot gave the glyph (2 when a continuation
  /// cell follows), so the slot, the copy and the cache key all agree with the
  /// grid. Callers that pass none get the emoji heuristic.
  /// Returns the cell-column count consumed.
  drawGlyph(
    target: CanvasRenderingContext2D,
    dx: number,
    dy: number,
    ch: string,
    fg: string,
    bold: boolean,
    italic: boolean,
    span: 1 | 2 = isWideCell(ch) ? 2 : 1,
  ): number {
    if (ch === "" || ch === " ") return 1;

    const drawWidth = slotWidthPx(span, this.metrics.cellWidth);
    const key = atlasKey(ch, fg, bold, italic, span);
    let slot = this.slots.get(key);
    if (!slot) {
      slot = this.rasterize(key, ch, fg, bold, italic, span);
    }
    target.drawImage(
      this.canvas,
      slot.x,
      slot.y,
      drawWidth,
      this.metrics.cellHeight,
      dx,
      dy,
      drawWidth,
      this.metrics.cellHeight,
    );
    return span;
  }

  private rasterize(
    key: string,
    ch: string,
    fg: string,
    bold: boolean,
    italic: boolean,
    span: 1 | 2,
  ): GlyphSlot {
    // Wide glyphs need two contiguous columns. If the current row cannot fit
    // them, wrap to the next row before allocating so the slot stays whole.
    if (span === 2 && this.nextX + span > this.columns) {
      this.nextX = 0;
      this.nextY += 1;
      if (this.nextY >= this.rows) {
        this.nextY = 0;
        this.slots.clear();
      }
    }

    const slot: GlyphSlot = {
      x: this.nextX * this.metrics.cellWidth,
      y: this.nextY * this.metrics.cellHeight,
    };
    this.nextX += span;
    if (this.nextX >= this.columns) {
      this.nextX = 0;
      this.nextY += 1;
      if (this.nextY >= this.rows) {
        // Full: overwrite the oldest line. Simple round-robin eviction.
        this.nextY = 0;
        this.slots.clear();
      }
    }

    const widthPx = slotWidthPx(span, this.metrics.cellWidth);
    this.ctx.clearRect(slot.x, slot.y, widthPx, this.metrics.cellHeight);
    // Fonts ink outside the cell (accents on capitals, box strokes); unclipped,
    // that ink lands in the neighbor slot and marks every copy of its glyph.
    this.ctx.save();
    this.ctx.beginPath();
    this.ctx.rect(slot.x, slot.y, widthPx, this.metrics.cellHeight);
    this.ctx.clip();
    this.ctx.fillStyle = fg;
    if (span === 2 && isWideCell(ch)) {
      // Two cell-widths is enough room for a full pxSize emoji square,
      // so we keep the natural font size and center the glyph in the slot.
      this.ctx.font = `${this.pxSize}px ${this.family}`;
      this.ctx.textBaseline = "middle";
      this.ctx.textAlign = "center";
      this.ctx.fillText(
        ch,
        slot.x + widthPx / 2,
        slot.y + this.metrics.cellHeight / 2,
      );
    } else {
      const style = `${italic ? "italic " : ""}${bold ? "bold " : ""}${this.pxSize}px ${this.family}`;
      this.ctx.font = style;
      const scale = glyphFitScale(this.ctx.measureText(ch).width, widthPx);
      if (scale < 1 || span === 2) {
        this.ctx.translate(slot.x + widthPx / 2, slot.y + this.metrics.cellHeight / 2);
        this.ctx.scale(scale, scale);
        this.ctx.textBaseline = "middle";
        this.ctx.textAlign = "center";
        this.ctx.fillText(ch, 0, 0);
      } else {
        this.ctx.textBaseline = "alphabetic";
        this.ctx.textAlign = "start";
        this.ctx.fillText(ch, slot.x, slot.y + this.metrics.baseline);
      }
    }
    this.ctx.restore();

    this.slots.set(key, slot);
    return slot;
  }
}
