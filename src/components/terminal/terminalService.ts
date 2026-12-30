/// Canvas-based terminal renderer backed by the `wezterm-term` VT emulator
/// running in the Rust backend. State lives outside React's lifecycle: a
/// host `<div>` per pane receives the entry container via `showInPane` and each
/// session owns a canvas entry.
///
/// Flow per frame:
///   1. Backend's emitter task coalesces PTY bytes and sends deltas over this
///      terminal's own channel (attached via `terminal_attach`).
///   2. We apply the changed rows into the local shadow grid.
///   3. Changed rows are redrawn on the canvas using the [`FontAtlas`].
///   4. Cursor is drawn on top (erase old cell, paint new).
///
/// No parsing happens here — all VT state lives in the backend.

import { invoke } from "@/lib/tauri";
import { Channel } from "@tauri-apps/api/core";
import { open as openShell } from "@tauri-apps/plugin-shell";
import { readText as readClipboard } from "@tauri-apps/plugin-clipboard-manager";
import type { CellSnapshot, CursorSnapshot, GridUpdate, ImageRun, TerminalKeyEvent } from "@/lib/types";
import { closeFindAndRefocus, isFindBarEvent, scrollIndicatorText, scrollIndicatorTop, scrollSnapKey } from "./findBarEvent";
import { createFindMount, type FindMount } from "./findMount";
import { shouldFocusTextarea } from "./findState";
import { paintFindMatches } from "./findPaint";
import { tripleClickSelection } from "./lineSelect";
import { mouseUpAction, suppressReleaseOnPress } from "./mouseUpAction";
import { appStore } from "@/stores/jotaiStore";
import { configLoadedAtom } from "@/stores/config";
import { readingTerminalAtom } from "@/stores/readingMode";
import { terminalFontSizeAtom } from "@/stores/textSizeAtoms";
import { toastsAtom } from "@/stores/toast";
import { pendingAsksAtom, pendingAttentionAtom } from "@/stores/askUser";
import { planReviewStatusMapAtom } from "@/stores/plan";
import { programStatusMapAtom } from "@/stores/programStatus";
import { quoteRoute } from "./quoteSelection";
import { FREE_SHELL_OWNER, freeShellKey, freeShellSpawnArgs, isShellAssigned } from "@/lib/shellPane";
import { imageLayers } from "./imageLayers";

import { FontAtlas, measureFont, type FontMetrics } from "./fontAtlas";
import { cellSpan, ownerCol } from "./cellSpan";
import { linkAtCell, rowChain, type LinkKind, type LinkSpan } from "./linkDetect";
import { keyEventPayload } from "./keyEventPayload";
import { cellInSpans, hoverAfter, hoverNeedsRefresh, hyperlinkRun, resolveHover, spanRows, spansEqual, type CacheState } from "./linkHover";
import { normalizeDetected } from "./linkTarget";
import { wordRangeIn } from "./wordRange";
import { clickRoute, handleDeferredPath, openTerminalUri, type ClickCandidate } from "./linkClick";
import { createResolveCache } from "./linkResolveCache";
import { openFileTab, type ResolvedPath } from "@/lib/openFileTab";
import { cwdMapAtom } from "@/stores/workspace";
import { afterResizeFailure, nextResize, pixelGeometry, recordRequest, type Sent } from "./pixelGeometry";
import { auxButtonToForward, keyboardMenuKey, releasePointerCell, reportsMouse, suppressContextMenu, auxReduce, type AuxHeld, type KeyboardMenuKey } from "./mouseButtons";
import { SYMBOLS_FONT_FAMILY, TERM_FONT, TERM_THEME, refreshTermTheme, rgbaToCss } from "./theme";
import { readAnsiPalette } from "./ansiPalette";
import { clearTerminalTitle, programTitleTarget, setTerminalTitle } from "@/stores/terminalTitles";
import { readingLayout } from "./readingCols";
import { clampedCell } from "./cellMapping";
import { createImageCache, headerBlob, headerPixels, type ImageCache } from "./imageCache";
import { decodeAnimated, type AnimatedBitmap } from "./animatedBitmap";
import { createGifPlayer, type GifPlayer } from "./gifPlayer";
import { createDestroyEpochs, disposeResources, hideResources } from "./entryLifecycle";
import { orderSelection, paintSelectionRows } from "./imageSelection";
import { blinkAllowed, createCursorBlink, type CursorBlink } from "./cursorBlink";
import { cellPlan, cursorPlan, type CellGeometry } from "./textDecorations";
import { repaintRows as repaintRowsPure, selectionRowExtent } from "./repaintRows";
import { createWindowShown, isHiddenProbe, onlyFocusGained, type WindowShown } from "./windowShown";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { applyRowImages, drawParams, runRects } from "./imagePlacement";
import { waitUntil } from "./waitUntil";
import { LaunchDroppedError, runGatedSpawn } from "./gatedSpawn";
import { restoreLaunchQueue } from "@/stores/restoreQueue";
import { cssColorToRgb } from "./cssColor";
import { shouldPassThrough } from "./passThrough";
import { isOnScreen } from "./paneVisibility";
import { focusedPaneKey } from "@/lib/paneLayout";
import { paneLayoutAtom } from "@/stores/workspace";
import { reopenSessionState } from "@/stores/sessionScope";

const ATTACH_ATTEMPTS = 20;
const ATTACH_RETRY_MS = 100;

interface CellCoord {
  col: number;
  row: number;
}

interface Selection {
  anchor: CellCoord;
  head: CellCoord;
}

// ── Types ──

/// Rendering surface a terminal lives in. `center` hosts agent sessions,
/// `quake` hosts auxiliary shells; each region has its own host element and
/// its own active terminal so both render simultaneously.
export type Region = "center" | "quake";

type DrawableBitmap = ImageBitmap | AnimatedBitmap;
type BitmapCache = ImageCache<DrawableBitmap>;

interface LinkHover {
  spans: LinkSpan[];
}

interface Entry {
  images: BitmapCache;
  animations: GifPlayer;
  rowImages: ImageRun[][];
  rowsByHash: Map<string, number[]>;
  /// Terminal key used in every backend invoke. The agent terminal's key is
  /// its session id; an aux shell's key is `${sessionId}::${shellId}` (the
  /// backend registers both in the same PTY key space).
  sessionId: string;
  region: Region;
  /// Owning session — equals `sessionId` for center entries; for quake
  /// entries it's the session the shell belongs to, so destroy(session) can
  /// retire them.
  ownerSessionId: string;
  container: HTMLDivElement;
  canvas: HTMLCanvasElement;
  /// Hidden 1x1 textarea overlay used exclusively as the keyboard focus
  /// target so the browser gives us proper `compositionstart/end` events
  /// for dead keys, IME, and accented-character composition. The canvas
  /// itself only handles mouse events.
  textarea: HTMLTextAreaElement;
  /// Floating "you're scrolled up" pill, shown only when scrollOffset > 0.
  scrollIndicator: HTMLDivElement;
  ctx: CanvasRenderingContext2D;
  atlas: FontAtlas;
  metrics: FontMetrics;
  /// Size the metrics were measured at; a start that outlives a size change compares it.
  fontGeneration: number;
  cols: number;
  rows: number;
  /// Last geometry requested, recorded before the invoke so overlapping resizes resolving out
  /// of order cannot make a later fit look unchanged.
  lastRequested: Sent | null;
  totalRows: number;
  grid: CellSnapshot[][];
  cursor: CursorSnapshot;
  cursorBlink: CursorBlink;
  title: string | null;
  destroyEpoch: number;
  scrollOffset: number;
  isAltScreen: boolean;
  mouseTracking: boolean;
  unlisten: () => void;
  selection: Selection | null;
  // scrollOffset at selection time, used by the primary-screen delta sync.
  selectionScrollOffset: number;
  // Text of the anchor row at selection time. Lets us re-find the same
  // content in a later grid (alt-screen TUI redraws have no scrollOffset
  // change to key off of) and shift the selection to follow it.
  selectionAnchorText: string | null;
  // False once the anchor text disappears from the viewport in alt screen;
  // toggled back on when the content scrolls back into view. paintSelectionRows
  // skips while false instead of leaving a stale highlight on top of
  // unrelated content.
  selectionVisible: boolean;
  isDragging: boolean;
  quoteArmed: boolean;
  wrapped: boolean[];
  linkHover: LinkHover | null;
  lastPointer: { cell: CellCoord; ctrl: boolean } | null;
  /// Bumped by every mousedown so a deferred Ctrl+click answer can tell a newer click arrived.
  clickSeq: number;
  composing: boolean;
  /// Last composition result + timestamp. Some browsers fire a trailing
  /// keydown with the composed char after `compositionend`; we suppress
  /// that single ghost event instead of blanket-suppressing keydowns for
  /// a long window (which is what dropped the user's fast-typing chars).
  lastComposed: { text: string; at: number } | null;
  /// Fractional wheel remainder. Hi-res wheels and touchpads emit many
  /// sub-line deltas; without accumulation each one rounds to 0 and the
  /// scroll loses most of its travel.
  wheelAccum: number;
  auxHeld: AuxHeld | null;
  pendingKeyboardMenu: KeyboardMenuKey | null;
  viewportTop: number;
  /// Mirrors the backend reflow epoch so a find snapshot taken before a column change is
  /// recognised as stale.
  reflowEpoch: number;
  find: FindMount | null;
  /// Viewport rows that held a find highlight at the last repaint, so a change can clear them.
  findRows: Set<number>;
  /// A triple click selects on press; the matching release must not reach a mouse-reporting app.
  suppressRelease: boolean;
}

// ── Module state ──

const entries = new Map<string, Entry>();
const destroyEpochs = createDestroyEpochs();
const pending = new Set<string>();
// The backend draws default-colored cells and answers OSC 10/11 and OSC 4 queries from
// these, so the agent CLI picks a palette that matches the app theme.
async function syncDefaultColors(): Promise<void> {
  const fg = cssColorToRgb(TERM_THEME.foreground);
  const bg = cssColorToRgb(TERM_THEME.background);
  if (!fg || !bg) return;
  try {
    await invoke("set_terminal_default_colors", { fg, bg, ansi: readAnsiPalette(TERM_THEME.ansi) });
  } catch (err) {
    console.warn("set_terminal_default_colors failed", err);
  }
}

let windowShownInstance: WindowShown | null = null;

// Built on first use because the document and window APIs it reads do not exist when stores import this module under test.
function windowShown(): WindowShown {
  if (windowShownInstance) return windowShownInstance;
  const created = createWindowShown({
    documentHidden: () => document.hidden,
    onVisibilityChange: (listener) => {
      document.addEventListener("visibilitychange", listener);
      return () => document.removeEventListener("visibilitychange", listener);
    },
    onWindowChange: (listener) => {
      const handles = [getCurrentWindow().onFocusChanged(onlyFocusGained(listener)), getCurrentWindow().onResized(listener)];
      handles.forEach((h) => h.catch((err) => console.warn("window listener registration failed", err)));
      return () => handles.forEach((h) => void h.then((off) => off()).catch(() => {}));
    },
    isMinimized: isHiddenProbe({
      isMinimized: () => getCurrentWindow().isMinimized(),
      isFocused: () => getCurrentWindow().isFocused(),
    }),
  });
  created.subscribe(() => repaintAnimatedImages());
  windowShownInstance = created;
  return created;
}

const failureToasted = new Set<string>();
const hosts = new Map<Region, HTMLDivElement | null>();
const activeIds = new Map<Region, string | null>();
const hiddenRegions = new Set<Region>();
const paneHosts = new Map<string, HTMLDivElement>();
/// Recorded while a key is still spawning, so a spawn that ends after the user
/// moved on lands in the pane that holds the key at that moment.
const paneKeys = new Map<string, string>();
let centerFocusListener: ((key: string) => void) | null = null;
let findZoneListener: ((region: Region, key: string) => void) | null = null;
let deferredFocusGuard: (() => boolean) | null = null;
let terminalReadyListener: ((key: string) => void) | null = null;

// Prime TERM_THEME from CSS tokens before the first session can paint.
// The atlas keys glyphs by `(ch, fg, …)` so a later color flip lazily
// rasterizes new variants — no manual cache invalidation needed.
refreshTermTheme();
void syncDefaultColors();

let reducedMotion: MediaQueryList | undefined;

let cellWidthCache: { dpr: number; width: number } | null = null;
// A terminal builds its atlas before its spawn resolves, so a font that changes in between misses it.
let fontGeneration = 0;

function blinkShouldRun(entry: Entry): boolean {
  return blinkAllowed({
    focused: hasInputFocus(entry),
    onScreen: entryOnScreen(entry),
    cursorVisible: entry.cursor.visible,
    reducedMotion: reducedMotion?.matches === true,
  });
}

function reconcileBlink(entry: Entry): void {
  entry.cursorBlink.reconcile(entry.cursor.blink === true);
}

// Window-level so a middle/right release off the pane still reaches the app
// (CC pastes on release); one listener for all terminals instead of one per
// press, which leaked when a release never arrived.
if (typeof window !== "undefined") {
  window.addEventListener("mouseup", (e) => {
    for (const entry of entries.values()) {
      const { held, send } = auxReduce(entry.auxHeld, { type: "release", button: e.button, cell: releasePointerCell(mouseToCell(entry, e), entry.scrollOffset) });
      entry.auxHeld = held;
      if (send) sendMouseButton(entry, send.aux, send.kind, send.col, send.row, e);
    }
  });
  window.addEventListener("blur", () => {
    for (const entry of entries.values()) {
      entry.auxHeld = auxReduce(entry.auxHeld, { type: "blur" }).held;
      entry.quoteArmed = false;
      reconcileBlink(entry);
      applyHoverExit(entry, "blur");
    }
  });
  // Capture: leader raw mode stops propagation of bare modifiers before a bubble listener sees them.
  const onCtrlChange = (e: KeyboardEvent) => {
    if (e.code !== "ControlLeft" && e.code !== "ControlRight") return;
    for (const entry of entries.values()) {
      if (!entry.lastPointer || entry.isDragging) continue;
      refreshLinkHover(entry, entry.lastPointer.cell, e.type === "keydown");
    }
  };
  window.addEventListener("keydown", onCtrlChange, { capture: true });
  window.addEventListener("keyup", onCtrlChange, { capture: true });
  window.addEventListener("focus", () => {
    for (const entry of entries.values()) reconcileBlink(entry);
  });
  reducedMotion = window.matchMedia("(prefers-reduced-motion: reduce)");
  reducedMotion.addEventListener("change", () => {
    for (const entry of entries.values()) reconcileBlink(entry);
  });
}

if (typeof document !== "undefined") {
  // Re-theme every live terminal: repoint the surface color and, when the
  // family changed, rebuild the family-keyed metrics + atlas and refit.
  const restyleTerminals = (): void => {
    refreshTermTheme();
    void syncDefaultColors();
    const dpr = window.devicePixelRatio || 1;
    for (const entry of entries.values()) {
      // The container's inline `background` was set imperatively at create
      // time; repoint it so the area outside the canvas (during fit() races)
      // matches the new surface.
      entry.container.style.background = TERM_THEME.background;
      // If the theme also swapped the terminal font family, the cached
      // metrics + atlas were keyed to the previous family. Rebuild both
      // and refit the canvas so glyphs render at the right cell size.
      const nextMetrics = measureFont(
        TERM_FONT.family,
        TERM_FONT.size,
        TERM_FONT.lineHeight,
        dpr,
      );
      // Different font families almost always produce different cell
      // metrics — using metrics as the change signal avoids tracking the
      // previous family string explicitly.
      const fontChanged =
        nextMetrics.cellWidth !== entry.metrics.cellWidth ||
        nextMetrics.cellHeight !== entry.metrics.cellHeight;
      if (fontChanged) {
        entry.metrics = nextMetrics;
        entry.atlas = new FontAtlas(
          nextMetrics,
          TERM_FONT.family,
          TERM_FONT.size,
          dpr,
        );
        fit(entry);
      }
      paintAll(entry);
    }
  };

  // Canvas ctx.font never triggers a webfont load, so glyphs rasterized before
  // their face is ready stay wrong in the cached atlas.
  const reloadAtlases = (): void => {
    fontGeneration += 1;
    cellWidthCache = null;
    for (const entry of entries.values()) {
      const { cellWidth, cellHeight } = entry.metrics;
      rebuildFont(entry);
      if (entry.metrics.cellWidth !== cellWidth || entry.metrics.cellHeight !== cellHeight) {
        fit(entry);
      }
      paintAll(entry);
    }
  };

  // Each font is split into faces by unicode-range, and load() only fetches the
  // ones its sample text touches: the default sample (a space) reaches neither
  // the Private Use Area icons nor the box-drawing and arrow faces.
  const terminalFaces = (): [font: string, sample: string][] => [
    [`${TERM_FONT.size}px "${SYMBOLS_FONT_FAMILY}"`, "\uE0B0"],
    [`${TERM_FONT.size}px ${TERM_FONT.family}`, "a\u2500\u2192"],
  ];
  let loadedFamily = "";
  const loadTerminalFaces = (): void => {
    if (typeof document.fonts === "undefined") return;
    loadedFamily = TERM_FONT.family;
    void Promise.allSettled(
      terminalFaces().map(([font, sample]) => document.fonts.load(font, sample)),
    ).then((results) => {
      for (const result of results) {
        if (result.status === "rejected") console.error("terminal font load failed", result.reason);
      }
      reloadAtlases();
    });
  };
  loadTerminalFaces();

  TERM_FONT.size = appStore.get(terminalFontSizeAtom);
  appStore.sub(terminalFontSizeAtom, () => {
    TERM_FONT.size = appStore.get(terminalFontSizeAtom);
    fontGeneration += 1;
    cellWidthCache = null;
    // Off-screen terminals too: a closed quake is reopened without a fit.
    for (const entry of entries.values()) {
      rebuildFont(entry);
      fit(entry);
      if (entry.container.style.display !== "none") paintAll(entry);
    }
  });

  const observer = new MutationObserver(() => {
    restyleTerminals();
    // Self-hosted web fonts (e.g. Ioskeley Mono Term) load lazily via
    // `font-display: swap`, so the first switch to such a family measures the
    // fallback and rasterizes the atlas with the wrong glyphs. The observer also
    // fires on same-value writes, which a colour picker drag repeats: a rebuild
    // of every atlas there would stall the app.
    if (typeof document.fonts === "undefined") return;
    if (
      TERM_FONT.family !== loadedFamily ||
      terminalFaces().some(([font, sample]) => !document.fonts.check(font, sample))
    ) {
      loadTerminalFaces();
    }
  });
  observer.observe(document.documentElement, {
    attributes: true,
    attributeFilter: ["data-theme"],
  });
}

// ── Public API ──

export function setHost(el: HTMLDivElement | null, region: Region): void {
  hosts.set(region, el);
  if (!el) {
    for (const entry of entries.values()) {
      if (entry.region === region) reportUnfocused(entry);
    }
  }
  // React can re-mount the host (e.g. after a layout swap). Existing
  // session containers were attached to the previous host — re-parent them
  // to the new one so the terminal remains visible.
  if (el) {
    for (const entry of entries.values()) {
      if (entry.region === region && entry.container.parentElement !== el) {
        el.appendChild(entry.container);
      }
    }
  }
}

/// Containers stay alive so a soft-close undo re-shows them instantly; only
/// finalize destroys them.
export function hideAll(region: Region): void {
  activeIds.set(region, null);
  for (const [, entry] of entries) {
    if (entry.region !== region) continue;
    hideEntry(entry);
  }
}

/// The quake overlay hides with `visibility`, so its shell containers keep
/// `display: flex` and would keep decoding images nobody can see.
export function setRegionVisible(region: Region, visible: boolean): void {
  const wasHidden = hiddenRegions.has(region);
  if (visible) hiddenRegions.delete(region);
  else hiddenRegions.add(region);
  if (wasHidden === !visible) return;
  for (const entry of entries.values()) {
    if (entry.region !== region) continue;
    if (!visible) {
      entry.find?.controller.releaseFocus();
      hideResources(entry);
    } else if (entry.container.style.display !== "none") paintAll(entry);
    reconcileBlink(entry);
  }
}

function hideEntry(entry: Entry): void {
  if (entry.container.style.display === "none") return;
  reportUnfocused(entry);
  // The release of a held drag can still arrive, and must not type into a hidden terminal.
  entry.quoteArmed = false;
  entry.find?.controller.releaseFocus();
  entry.container.style.display = "none";
  hideResources(entry);
  reconcileBlink(entry);
}

function isAssigned(key: string): boolean {
  for (const assigned of paneKeys.values()) if (assigned === key) return true;
  return false;
}

function assignedPaneOf(key: string): string | undefined {
  for (const [paneId, assigned] of paneKeys) if (assigned === key) return paneId;
  return undefined;
}

/// Resolved from the layout at call time, never from a pushed copy: a click
/// handler that focuses a pane and then calls `focusActive()` in the same tick
/// must already see the new focused pane.
function focusedCenterKey(): string | null {
  const key = focusedPaneKey(appStore.get(paneLayoutAtom));
  return key && isAssigned(key) ? key : null;
}

function activeEntry(region: Region): Entry | undefined {
  const key = region === "center" ? focusedCenterKey() : activeIds.get(region);
  return key ? entries.get(key) : undefined;
}

export function setPaneHost(paneId: string, el: HTMLDivElement | null): void {
  const key = paneKeys.get(paneId);
  const entry = key ? entries.get(key) : undefined;
  if (el) {
    paneHosts.set(paneId, el);
    if (entry && entry.container.parentElement !== el) el.appendChild(entry.container);
    return;
  }
  paneHosts.delete(paneId);
  if (key) {
    paneKeys.delete(paneId);
    if (entry) {
      reportUnfocused(entry);
      if (!isAssigned(key)) hideEntry(entry);
    }
  }
}

export function setDeferredFocusGuard(fn: (() => boolean) | null): void {
  deferredFocusGuard = fn;
}

export function setTerminalReadyListener(fn: ((key: string) => void) | null): void {
  terminalReadyListener = fn;
}

export function setCenterFocusListener(fn: ((key: string) => void) | null): void {
  centerFocusListener = fn;
}

export function clearPane(paneId: string): void {
  const key = paneKeys.get(paneId);
  if (!key) return;
  paneKeys.delete(paneId);
  const entry = entries.get(key);
  if (entry && !isAssigned(key)) hideEntry(entry);
}

export async function showInPane(
  paneId: string,
  sessionId: string,
  cwd: string,
  mode: "new" | "continue" = "new",
): Promise<void> {
  const previous = paneKeys.get(paneId);
  for (const [other, key] of paneKeys) {
    if (other !== paneId && key === sessionId) paneKeys.delete(other);
  }
  paneKeys.set(paneId, sessionId);
  if (previous && previous !== sessionId && !isAssigned(previous)) {
    const entry = entries.get(previous);
    if (entry) hideEntry(entry);
  }
  await showTerminal({
    key: sessionId,
    region: "center",
    ownerSessionId: sessionId,
    paneId,
    gated: true,
    spawn: (cols, rows, geometry) =>
      invoke("start_claude_session", {
        sessionId,
        cwd,
        cols,
        rows,
        pixelWidth: geometry.pixelWidth,
        pixelHeight: geometry.pixelHeight,
        resume: mode === "new" ? null : mode,
      }),
  });
}

export async function showShellInPane(paneId: string, shellId: string): Promise<void> {
  const key = freeShellKey(shellId);
  const previous = paneKeys.get(paneId);
  paneKeys.set(paneId, key);
  if (previous && previous !== key && !isAssigned(previous)) {
    const entry = entries.get(previous);
    if (entry) hideEntry(entry);
  }
  await showTerminal({
    key,
    region: "center",
    ownerSessionId: FREE_SHELL_OWNER,
    paneId,
    spawn: (cols, rows, geometry) =>
      invoke("spawn_aux_shell", {
        ...freeShellSpawnArgs(shellId, { cols, rows }),
        pixelWidth: geometry.pixelWidth,
        pixelHeight: geometry.pixelHeight,
      }),
  });
  if (!isShellAssigned(paneKeys.values(), shellId)) {
    invoke("kill_aux_shell", { sessionId: FREE_SHELL_OWNER, shellId }).catch(() => {});
    dropShellEntry(FREE_SHELL_OWNER, shellId);
  }
}

export function disposeShellPane(shellId: string): void {
  const key = freeShellKey(shellId);
  for (const [paneId, assigned] of [...paneKeys]) if (assigned === key) paneKeys.delete(paneId);
  dropShellEntry(FREE_SHELL_OWNER, shellId);
}

export function fitPane(paneId: string): void {
  const key = paneKeys.get(paneId);
  const entry = key ? entries.get(key) : undefined;
  if (!entry) return;
  fit(entry);
  paintAll(entry);
}

export function fitAllPanes(): void {
  for (const paneId of paneKeys.keys()) fitPane(paneId);
}

function rebuildFont(entry: Entry): void {
  const dpr = window.devicePixelRatio || 1;
  entry.metrics = measureFont(TERM_FONT.family, TERM_FONT.size, TERM_FONT.lineHeight, dpr);
  entry.atlas = new FontAtlas(entry.metrics, TERM_FONT.family, TERM_FONT.size, dpr);
  entry.fontGeneration = fontGeneration;
}

export function cellCssWidth(): number {
  const dpr = window.devicePixelRatio || 1;
  if (cellWidthCache?.dpr !== dpr) {
    const width = measureFont(TERM_FONT.family, TERM_FONT.size, TERM_FONT.lineHeight, dpr).cssWidth;
    cellWidthCache = { dpr, width };
  }
  return cellWidthCache.width;
}

/// Show (spawning on first call) an auxiliary shell in the quake region.
export async function showShell(opts: {
  sessionId: string;
  shellId: string;
  cwd: string;
  shellCwd?: string | null;
  /// Workspace root — base for relative shellCwd paths.
  baseDir?: string | null;
  command?: string | null;
  autorun?: boolean;
}): Promise<void> {
  const key = `${opts.sessionId}::${opts.shellId}`;
  await showTerminal({
    key,
    region: "quake",
    ownerSessionId: opts.sessionId,
    // Session switches with the quake open must not steal focus from the
    // zone the user is typing in — the caller asserts focus explicitly when
    // the quake zone owns it.
    focus: false,
    spawn: (cols, rows, geometry) =>
      invoke("spawn_aux_shell", {
        sessionId: opts.sessionId,
        shellId: opts.shellId,
        cwd: opts.cwd,
        shellCwd: opts.shellCwd ?? null,
        baseDir: opts.baseDir ?? null,
        cols,
        rows,
        pixelWidth: geometry.pixelWidth,
        pixelHeight: geometry.pixelHeight,
        command: opts.command ?? null,
        autorun: opts.autorun ?? false,
      }),
  });
}

async function showTerminal(opts: {
  key: string;
  region: Region;
  ownerSessionId: string;
  paneId?: string;
  focus?: boolean;
  gated?: boolean;
  spawn: (
    cols: number,
    rows: number,
    geometry: { pixelWidth: number; pixelHeight: number },
  ) => Promise<unknown>;
}): Promise<void> {
  const { key, region, ownerSessionId, paneId, spawn, focus = true, gated = false } = opts;
  const mayFocus = () => focus && (region !== "center" || focusedCenterKey() === key);

  if (region === "quake") {
    activeIds.set(region, key);
    for (const [id, entry] of entries) {
      if (entry.region !== region) continue;
      if (id === key) entry.container.style.display = "flex";
      else hideEntry(entry);
    }
  }

  if (entries.has(key)) {
    const entry = entries.get(key)!;
    if (region === "center") {
      const host = paneId ? paneHosts.get(paneId) : undefined;
      if (host && entry.container.parentElement !== host) host.appendChild(entry.container);
      entry.container.style.display = "flex";
    }
    requestAnimationFrame(() => {
      fit(entry);
      paintAll(entry);
      if (mayFocus()) focusCanvas(entry);
      reconcileBlink(entry);
    });
    return;
  }

  if (pending.has(key)) return;
  const hostElement = region === "center" ? (paneId ? paneHosts.get(paneId) : undefined) ?? null : hosts.get(region) ?? null;
  if (!hostElement) return;
  const currentHost = () => {
    if (region !== "center") return hosts.get(region) ?? null;
    const assigned = assignedPaneOf(key);
    return (assigned ? paneHosts.get(assigned) : undefined) ?? null;
  };

  await runGatedSpawn({
    key,
    gated,
    queue: restoreLaunchQueue,
    pending,
    body: async (report) => {
      const target = gated ? currentHost() : hostElement;
      if (!target) throw new LaunchDroppedError();
      let container: HTMLDivElement | null = null;
      try {
        container = document.createElement("div");
        container.style.cssText =
          "position:absolute;inset:0;display:flex;overflow:hidden;background:" +
          TERM_THEME.background +
          ";";
        target.appendChild(container);

        await waitForLayout(container);
        if (region === "center") await waitForConfig();

        const canvas = document.createElement("canvas");
        canvas.style.cssText = "outline:none;display:block;";
        container.appendChild(canvas);

        // Hidden focus target. 1×1 px positioned at origin keeps it unobtrusive
        // but still a first-class input surface so IME popovers (if the OS
        // shows them) appear near the top-left instead of floating offscreen.
        const textarea = document.createElement("textarea");
        textarea.setAttribute("aria-label", "Terminal input");
        textarea.autocapitalize = "off";
        textarea.autocomplete = "off";
        textarea.spellcheck = false;
        textarea.style.cssText = [
          "position:absolute",
          "top:0",
          "left:0",
          "width:1px",
          "height:1px",
          "opacity:0",
          "resize:none",
          "border:0",
          "padding:0",
          "margin:0",
          "outline:none",
          "overflow:hidden",
          "z-index:1",
          "pointer-events:none",
        ].join(";") + ";";
        container.appendChild(textarea);

        const scrollIndicator = document.createElement("div");
        scrollIndicator.textContent = scrollIndicatorText(false);
        scrollIndicator.style.cssText = [
          "position:absolute",
          "top:8px",
          "right:12px",
          "padding:4px 10px",
          "border-radius:9999px",
          "font-family:" + TERM_FONT.family,
          "font-size:11px",
          "color:#fff",
          "background:rgba(20,20,20,0.85)",
          "border:1px solid rgba(255,255,255,0.15)",
          "pointer-events:none",
          "z-index:2",
          "display:none",
          "user-select:none",
        ].join(";") + ";";
        container.appendChild(scrollIndicator);

        const dpr = window.devicePixelRatio || 1;
        const metrics = measureFont(TERM_FONT.family, TERM_FONT.size, TERM_FONT.lineHeight, dpr);
        const atlas = new FontAtlas(metrics, TERM_FONT.family, TERM_FONT.size, dpr);
        const atlasGeneration = fontGeneration;

        const { cols, rows, centered } = computeLayout(container, metrics, region);
        container.style.justifyContent = centered ? "center" : "";
        sizeCanvas(canvas, cols, rows, metrics);

        const ctx = canvas.getContext("2d", { alpha: false });
        if (!ctx) throw new Error("terminal canvas 2d context unavailable");

        const animations = createGifPlayer({
          now: () => performance.now(),
          setTimeout: (fn, ms) => window.setTimeout(fn, ms),
          clearTimeout: (handle) => window.clearTimeout(handle),
          shouldRun: (hash) => isAnimationVisible(entry, hash),
          onFrame: (hash) => repaintImageRows(entry, hash),
        });
        const cursorBlink = createCursorBlink({
          shouldRun: () => blinkShouldRun(entry),
          repaint: () => repaintRows(entry, [entry.cursor.y]),
          setInterval: (fn, ms) => window.setInterval(fn, ms),
          clearInterval: (id) => window.clearInterval(id),
        });
        const entry: Entry = {
          animations,
          images: createImageCache<DrawableBitmap>({
            key,
            fetch: (imageKey, hash) => invoke<ArrayBuffer>("terminal_image", { sessionId: imageKey, hash }),
            decode: (header) => {
              if (header.kind === 2) {
                return decodeAnimated(header, (pixels, width, height) =>
                  createImageBitmap(new ImageData(pixels, width, height)),
                );
              }
              if (header.kind === 0) {
                return createImageBitmap(new ImageData(headerPixels(header), header.width, header.height));
              }
              return createImageBitmap(headerBlob(header), { imageOrientation: "none" });
            },
            onReady: (hash) => repaintImageRows(entry, hash),
            onDrop: (hash) => animations.forget(hash),
          }),
          rowImages: [],
          rowsByHash: new Map(),
          sessionId: key,
          region,
          ownerSessionId,
          container,
          canvas,
          textarea,
          scrollIndicator,
          ctx,
          atlas,
          metrics,
          fontGeneration: atlasGeneration,
          cols,
          rows,
          lastRequested: null,
          totalRows: rows,
          grid: emptyGrid(cols, rows),
          cursor: { x: 0, y: 0, visible: true },
          cursorBlink,
          title: null,
          destroyEpoch: destroyEpochs.current(ownerSessionId),
          scrollOffset: 0,
          isAltScreen: false,
          mouseTracking: false,
          unlisten: () => {},
          selection: null,
          selectionScrollOffset: 0,
          selectionAnchorText: null,
          selectionVisible: true,
          isDragging: false,
          quoteArmed: false,
          wrapped: new Array<boolean>(rows).fill(false),
          linkHover: null,
          lastPointer: null,
          clickSeq: 0,
          composing: false,
          lastComposed: null,
          wheelAccum: 0,
          auxHeld: null,
          pendingKeyboardMenu: null,
          viewportTop: 0,
          reflowEpoch: 0,
          find: null,
          findRows: new Set(),
          suppressRelease: false,
        };

        wireInput(entry);

        report.checkLive();
        await spawn(cols, rows, pixelGeometry(cols, rows, metrics));
        report.started();

        // spawn is idempotent for a live PTY (re-attach, headless autorun at a placeholder grid), so
        // it never applied this geometry; the backend treats an unchanged size as a no-op.
        await sendResize(entry);

        const channel = new Channel<GridUpdate>((update) => {
          applyUpdate(entry, update);
          report.output(update);
        });
        entry.unlisten = () => {
          channel.onmessage = () => {};
        };

        // Attaching also seeds the shadow grid with whatever state the backend
        // already holds (resumed sessions, reopened windows). Updates only flow
        // through an attached channel, so retry while a concurrent spawn of the
        // same session is still between reserving its slot and registering it.
        for (let attempt = 0; attempt < ATTACH_ATTEMPTS; attempt++) {
          try {
            const initial = await invoke<GridUpdate>("terminal_attach", { sessionId: key, onUpdate: channel });
            applyUpdate(entry, initial);
            report.output(initial);
            break;
          } catch (err) {
            if (attempt === ATTACH_ATTEMPTS - 1) console.error("terminal: attach failed", key, err);
            else await new Promise((resolve) => setTimeout(resolve, ATTACH_RETRY_MS));
          }
        }

        // A theme change during the spawn only reached the terminals already in `entries`.
        container.style.background = TERM_THEME.background;
        paintAll(entry);
        entries.set(key, entry);
        reopenSessionState(key);
        let hiddenAtEnd = false;
        if (region === "center") {
          const assigned = assignedPaneOf(key);
          const host = assigned ? paneHosts.get(assigned) : undefined;
          if (host) {
            if (container.parentElement !== host) host.appendChild(container);
            container.style.display = "flex";
          } else {
            container.style.display = "none";
            hiddenAtEnd = true;
          }
        }
        // The pane may differ in size from the one the spawn measured; the resize
        // dedups when nothing changed.
        if (entry.fontGeneration !== fontGeneration) rebuildFont(entry);
        fit(entry);
        paintAll(entry);
        failureToasted.delete(key);
        if (!hiddenAtEnd && mayFocus() && (!report.queued || (deferredFocusGuard?.() ?? false))) focusCanvas(entry);
        // wezterm starts out "focused"; align it so an app enabling DECSET 1004
        // later in an unfocused terminal gets `CSI I` on the first real focus.
        sendFocus(entry, hasInputFocus(entry));
        if (region === "center" && !hiddenAtEnd) terminalReadyListener?.(key);

        if (region === "quake" && activeIds.get(region) !== key) {
          container.style.display = "none";
        }
        reconcileBlink(entry);
      } catch (err) {
        container?.remove();
        throw err;
      }
    },
    onFailure: (err) => {
      console.error("wezterm: failed to create terminal", key, err);
      if (!failureToasted.has(key)) {
        failureToasted.add(key);
        appStore.set(toastsAtom, {
          message: "Could not start the terminal",
          description: err instanceof Error ? err.message : String(err),
          type: "error",
        });
      }
    },
  });
}

/// Destroy a session's terminals: the agent terminal AND its aux shells.
/// kill_session_pty tears down both backend-side.
export function destroy(sessionId: string): void {
  restoreLaunchQueue.drop(sessionId);
  destroyEpochs.bump(sessionId);
  clearTerminalTitle(sessionId);
  for (const [paneId, key] of [...paneKeys]) if (key === sessionId) paneKeys.delete(paneId);
  for (const [id, entry] of [...entries]) {
    if (entry.ownerSessionId !== sessionId) continue;
    entry.unlisten();
    entry.find?.dispose();
    disposeResources(entry);
    entry.container.remove();
    entries.delete(id);
  }
  invoke("kill_session_pty", { sessionId }).catch(() => {});
}

/// Retire a single aux shell's frontend entry. Callers always pair it with
/// kill_aux_shell — even on shell:exited, where the PTY is gone but the
/// backend deliberately leaves its map entries for the frontend to clean
/// (otherwise a respawn with the same shell_id idempotent-returns against
/// the dead PTY).
export function dropShellEntry(sessionId: string, shellId: string): void {
  const key = `${sessionId}::${shellId}`;
  const entry = entries.get(key);
  if (!entry) return;
  entry.unlisten();
  entry.find?.dispose();
  disposeResources(entry);
  entry.container.remove();
  entries.delete(key);
  if (activeIds.get("quake") === key) activeIds.set("quake", null);
}

export function hasActiveTerminal(): boolean {
  return activeEntry("center") !== undefined;
}

export function fitActive(region: Region): void {
  const entry = activeEntry(region);
  if (!entry) return;
  fit(entry);
  paintAll(entry);
}

/// With no live terminal in the focused pane (empty, still spawning, or a
/// completed session) the other panes' inputs are blurred, so keys typed in
/// that window never reach a pane that is not focused.
export function focusActive(region: Region = "center", options: { force?: boolean } = {}): void {
  const entry = activeEntry(region);
  if (entry) {
    const force = options.force ?? false;
    if (!shouldFocusTextarea({ ownsFocus: entry.find?.controller.findOwnsFocus() ?? false, force })) return;
    if (force) entry.find?.controller.releaseFocus();
    focusCanvas(entry);
    return;
  }
  if (region !== "center") return;
  for (const other of entries.values()) {
    if (other.region !== "center" || other.container.style.display === "none") continue;
    other.textarea.blur();
    reportUnfocused(other);
  }
}

export function isActiveShell(sessionId: string, shellId: string): boolean {
  const key = `${sessionId}::${shellId}`;
  return activeIds.get("quake") === key && entries.has(key);
}

export async function writeToSession(sessionId: string, text: string): Promise<void> {
  await invoke("write_to_session_pty", { sessionId, data: text });
}

export function hasTerminal(sessionId: string): boolean {
  return entries.has(sessionId);
}

/// Forward a synthesized special key (e.g. Tab, Shift+Tab) to the active
/// PTY without requiring the textarea to own DOM focus. Used by the global
/// shortcut dispatcher when a terminal-reserved key fires while focus lives
/// in a different zone.
export function sendSpecialKeyToActive(code: string, key: string, modifiers: { ctrl?: boolean; shift?: boolean; alt?: boolean } = {}, region: Region = "center"): void {
  const entry = activeEntry(region);
  if (!entry) return;
  const payload: TerminalKeyEvent = {
    code,
    key,
    text: undefined,
    ctrl: modifiers.ctrl ?? false,
    shift: modifiers.shift ?? false,
    alt: modifiers.alt ?? false,
    meta: false,
  };
  invoke("terminal_input", { sessionId: entry.sessionId, event: payload }).catch(
    (err: unknown) => console.error("terminal_input failed", err),
  );
}

function sendMouseButton(
  entry: Entry,
  button: "left" | "middle" | "right" | "none",
  kind: "press" | "release" | "move",
  col: number,
  row: number,
  mods: Pick<MouseEvent, "shiftKey" | "ctrlKey" | "altKey">,
): void {
  invoke("terminal_mouse_button", {
    sessionId: entry.sessionId,
    button,
    kind,
    col,
    row,
    mods: {
      shift: mods.shiftKey,
      ctrl: mods.ctrlKey,
      alt: mods.altKey,
    },
  }).catch((err: unknown) => console.error("terminal_mouse_button failed", err));
}

const FOCUS_SETTLE_MS = 100;

// A window-level blur leaves the textarea as document.activeElement, so
// activeElement alone would miss it.
function hasInputFocus(entry: Entry): boolean {
  return document.hasFocus() && document.activeElement === entry.textarea;
}

// wezterm synthesizes a release for every held button on focus loss, so the
// held slot must be dropped with it or the real release would act twice.
function sendFocus(entry: Entry, focused: boolean): void {
  if (!focused) entry.auxHeld = auxReduce(entry.auxHeld, { type: "blur" }).held;
  reconcileBlink(entry);
  invoke("terminal_focus", { sessionId: entry.sessionId, focused }).catch(
    (err: unknown) => console.error("terminal_focus failed", err),
  );
}

// WebKitGTK does not reliably fire `blur` when a focused element's container
// goes display:none, so hiding a terminal reports the focus loss itself.
function reportUnfocused(entry: Entry): void {
  sendFocus(entry, false);
}

// The quake overlay stays mounted, so closing it no longer goes through
// setHost(null) and the textarea blur alone is not reliable under WebKitGTK.
export function reportRegionUnfocused(region: Region): void {
  const entry = activeEntry(region);
  if (entry && !hasInputFocus(entry)) reportUnfocused(entry);
}

function findView(entry: Entry) {
  return {
    viewportTop: entry.viewportTop,
    rows: entry.rows,
    reflowEpoch: entry.reflowEpoch,
    isAltScreen: entry.isAltScreen,
  };
}

function findRowsNow(entry: Entry): Set<number> {
  return new Set(entry.find?.controller.segments().map((segment) => segment.row));
}

function repaintFindRows(entry: Entry): void {
  const next = findRowsNow(entry);
  const stale = entry.findRows;
  entry.findRows = next;
  repaintRows(entry, new Set([...stale, ...next]));
}

function onFindChange(entry: Entry): void {
  const find = entry.find;
  if (!find) return;
  find.render();
  const findOpen = find.controller.isOpen();
  entry.scrollIndicator.style.top = scrollIndicatorTop(findOpen);
  entry.scrollIndicator.textContent = scrollIndicatorText(findOpen);
  repaintFindRows(entry);
}

function syncFindView(entry: Entry, viewportMoved: boolean, touchedRows: Set<number>): void {
  const find = entry.find;
  if (!find) return;
  const before = entry.findRows;
  find.controller.setView(findView(entry));
  const after = findRowsNow(entry);
  entry.findRows = after;
  if (!viewportMoved) return;
  for (const y of before) touchedRows.add(y);
  for (const y of after) touchedRows.add(y);
}

function closeFind(entry: Entry): void {
  closeFindAndRefocus(entry.find?.controller, entry.textarea);
}

function ensureFind(entry: Entry): FindMount {
  if (entry.find) return entry.find;
  const mount = createFindMount({
    sessionId: entry.sessionId,
    container: entry.container,
    invoke: (command, args) => invoke(command, args),
    isRegistered: () => entries.get(entry.sessionId) === entry,
    isOnScreen: () => entryOnScreen(entry),
    onChange: () => onFindChange(entry),
    onClose: () => closeFind(entry),
    onHostMouseDown: () => findZoneListener?.(entry.region, entry.sessionId),
  });
  entry.find = mount;
  mount.controller.setView(findView(entry));
  return mount;
}

export function hasFindEntry(region: Region): boolean {
  const entry = activeEntry(region);
  return entry !== undefined && entryOnScreen(entry);
}

export function openTerminalFind(region: Region): void {
  const entry = activeEntry(region);
  if (!entry) return;
  ensureFind(entry).controller.open();
}

export function setFindZoneListener(fn: ((region: Region, key: string) => void) | null): void {
  findZoneListener = fn;
}

// ── Private: input wiring ──

function wireInput(entry: Entry): void {
  // ── Keyboard: lives on the hidden textarea so we get composition events ──

  entry.textarea.addEventListener("keydown", (e) => {
    // Bare modifier / dead-key presses never reach the PTY. Without this,
    // `key="Control"` would fall into the backend's Char fallback and send
    // Ctrl+C to the shell on every Control keypress.
    if (isModifierOrDead(e)) return;

    // While the browser is composing an IME sequence, let the textarea
    // accumulate; we'll forward the result via `compositionend`.
    if (e.isComposing || entry.composing) return;

    // Ghost keydown trailing a composition: some browsers fire a final
    // keydown with the composed character right after compositionend.
    // Suppress exactly one, only when it matches, within a tight window.
    if (
      entry.lastComposed
      && e.key === entry.lastComposed.text
      && Date.now() - entry.lastComposed.at < 60
    ) {
      entry.lastComposed = null;
      e.preventDefault();
      return;
    }

    // Ctrl+Shift+C stays with nergal's global `commit-session` binding —
    // we cannot block it here anyway because `useKeyboardShortcuts` listens
    // in capture phase, ahead of our bubble-phase listener. Instead, copy
    // is triggered automatically on selection release (see mouseup).
    if (e.ctrlKey && !e.altKey && e.code === "KeyV") {
      e.preventDefault();
      e.stopPropagation();
      void pasteFromClipboard(entry);
      return;
    }

    // Plain End snaps only while scrolled back; at the live bottom it still
    // reaches the shell as "move cursor to end of line".
    if (scrollSnapKey(e, entry.scrollOffset)) {
      e.preventDefault();
      invoke("terminal_scroll_to_bottom", { sessionId: entry.sessionId }).catch(
        (err: unknown) => console.error("terminal_scroll_to_bottom failed", err),
      );
      return;
    }

    const menuKey = keyboardMenuKey(e);
    if (menuKey) {
      entry.pendingKeyboardMenu = menuKey;
      return;
    }

    if (shouldPassThrough(e)) return;

    // Any typing implicitly commits the selection — matches every mainstream
    // terminal's "type to clear highlight" behavior.
    if (entry.selection) {
      entry.selection = null;
      paintAll(entry);
    }

    e.preventDefault();
    sendKeyEvent(entry, e);
    // Keep the textarea empty so the browser never paints a stray char
    // under our canvas nor accumulates stale state.
    entry.textarea.value = "";
  });

  // A real right click always passes mousedown before contextmenu, so this
  // drops a stale keyboard mark; clearing on keyup instead would race engines
  // that fire the keyboard contextmenu after the key is released.
  entry.container.addEventListener("mousedown", () => {
    entry.pendingKeyboardMenu = null;
  }, { capture: true });

  entry.textarea.addEventListener("compositionstart", () => {
    entry.composing = true;
  });

  entry.textarea.addEventListener("compositionend", (e) => {
    entry.composing = false;
    const composed = e.data ?? entry.textarea.value;
    entry.textarea.value = "";
    if (composed) {
      entry.lastComposed = { text: composed, at: Date.now() };
      sendText(entry, composed);
    }
  });

  // The app only receives these when it enabled DECSET 1004; wezterm drops
  // them otherwise. The blur is re-checked after a beat because the auto-copy
  // toast steals focus for a frame and the textarea takes it back, which
  // would otherwise flap `CSI O`/`CSI I` to the app on every copy.
  entry.textarea.addEventListener("focus", () => {
    sendFocus(entry, true);
    if (entry.region === "center" && isAssigned(entry.sessionId)) centerFocusListener?.(entry.sessionId);
  });
  entry.textarea.addEventListener("blur", () => {
    setTimeout(() => {
      if (entries.get(entry.sessionId) !== entry) return;
      if (!hasInputFocus(entry)) sendFocus(entry, false);
    }, FOCUS_SETTLE_MS);
  });

  // ── Mouse: lives on the visible canvas ──

  entry.canvas.addEventListener("mousedown", (e) => {
    entry.clickSeq += 1;
    applyHoverExit(entry, "mousedown");
    const aux = auxButtonToForward(e.button, reportsMouse(entry.mouseTracking, entry.scrollOffset, e.shiftKey));
    if (aux) {
      e.preventDefault();
      focusCanvas(entry);
      const cell = mouseToCell(entry, e);
      if (!cell) return;
      const { held, send } = auxReduce(entry.auxHeld, { type: "press", press: { button: e.button, aux, ...cell } });
      entry.auxHeld = held;
      if (send) sendMouseButton(entry, send.aux, send.kind, send.col, send.row, e);
      return;
    }
    if (e.button !== 0) return;
    e.preventDefault();
    focusCanvas(entry);
    // First press only: a double click starts every triple click, so a later press would paste twice.
    // Never a shell pane: Enter on a `> word` line at a shell prompt truncates a file.
    entry.quoteArmed =
      e.detail === 1 && e.shiftKey && !e.ctrlKey && !e.altKey && !e.metaKey && !entry.sessionId.includes("::");
    entry.suppressRelease = suppressReleaseOnPress(e.detail);
    const cell = mouseToCell(entry, e);
    if (!cell) return;

    if (e.detail === 3) {
      selectLine(entry, cell);
      return;
    }

    // Always start selection bookkeeping, even over a TUI in alt screen. A real
    // drag becomes an auto-copy (the plain select-to-copy the user expects); a
    // click without movement is delivered to the TUI as a full press+release on
    // mouseup (see finishSelectionDrag), so Ink menus / pickers still respond.
    // Deferring the click to release means a drag never leaks stray reports.
    entry.isDragging = true;
    entry.selection = { anchor: cell, head: cell };
    entry.selectionScrollOffset = entry.scrollOffset;
    entry.selectionAnchorText = rowText(entry, cell.row);
    entry.selectionVisible = true;
    paintAll(entry);
  });

  // On the container so a drag into the centered canvas's margins keeps extending the selection.
  entry.container.addEventListener("mousemove", (e) => {
    if (isFindBarEvent(e.target)) {
      applyHoverExit(entry, "margin");
      return;
    }
    if (entry.isDragging && entry.selection) {
      const cell = pointerCell(entry, e);
      const delta = entry.scrollOffset - entry.selectionScrollOffset;
      const head = { row: cell.row - delta, col: cell.col };
      entry.selection = { anchor: entry.selection.anchor, head };
      paintAll(entry);
      return;
    }

    const cell = mouseToCell(entry, e);
    if (!cell) {
      applyHoverExit(entry, "margin");
      return;
    }

    if (entry.isAltScreen && (e.buttons & 1) === 1) {
      sendMouseButton(entry, "left", "move", cell.col, cell.row, e);
    }

    refreshLinkHover(entry, cell, e.ctrlKey);
  });

  entry.container.addEventListener("mouseleave", () => applyHoverExit(entry, "mouseleave"));

  // Resolve a finished selection drag: plain click → hyperlink, real drag →
  // auto-copy. Shared by the canvas mouseup and the window-level mouseup that
  // catches releases outside the pane (drag-to-end-of-output rolls off the edge).
  function finishSelectionDrag(e: MouseEvent) {
    if (!entry.selection) return;
    const { anchor, head } = entry.selection;
    const isClick = anchor.col === head.col && anchor.row === head.row;

    if (isClick) {
      entry.selection = null;
      const cell = mouseToCell(entry, e);
      if (cell) routeClick(entry, cell, e);
      paintAll(entry);
      return;
    }

    // Ghostty-style auto-copy: selected text goes straight to the clipboard and
    // a toast confirms. Sidesteps the Ctrl+Shift+C shortcut (bound to
    // commit-session globally, intercepted in capture phase before the canvas).
    const text = serializeSelection(entry);
    if (!text) return;
    if (entry.quoteArmed && e.button === 0) {
      quoteIntoPrompt(entry, text);
      return;
    }

    // The toast mounts a focusable <button> at the viewport edge; in WebKitGTK a
    // layout-triggered paint can momentarily steal focus from our textarea.
    appStore.set(toastsAtom, {
      message: "Copied to clipboard",
      type: "success",
    });
    // Own command (spawn_blocking) instead of plugin-clipboard-manager — avoids
    // stalling the tokio runtime on Wayland where arboard's blocking
    // wl-clipboard I/O would delay subsequent async commands like terminal_input.
    invoke("terminal_clipboard_write", { text }).catch((err: unknown) => {
      console.error("auto-copy failed", err);
    });
    entry.textarea.focus({ preventScroll: true });
    requestAnimationFrame(() => {
      entry.textarea.focus({ preventScroll: true });
    });
  }

  entry.canvas.addEventListener("mouseup", (e) => {
    if (e.button !== 0) return;
    const action = mouseUpAction({
      isDragging: entry.isDragging,
      isAltScreen: entry.isAltScreen,
      suppressRelease: entry.suppressRelease,
    });
    if (action === "finish-drag") {
      entry.isDragging = false;
      finishSelectionDrag(e);
    } else if (action === "send-release") {
      const cell = mouseToCell(entry, e);
      if (cell) sendMouseButton(entry, "left", "release", cell.col, cell.row, e);
    }
  });

  // A right click forwarded to the app (paste on release) must not also open
  // the webview's native context menu over it. Shift is the escape hatch, as
  // in wezterm/xterm: it bypasses reporting and keeps the native menu. On the
  // container because the keyboard-opened menu fires on the focused textarea,
  // a sibling of the canvas.
  entry.container.addEventListener("contextmenu", (e) => {
    if (isFindBarEvent(e.target)) return;
    const suppress = suppressContextMenu({
      tracking: entry.mouseTracking,
      offset: entry.scrollOffset,
      shift: e.shiftKey,
      keyboard: entry.pendingKeyboardMenu,
    });
    entry.pendingKeyboardMenu = null;
    if (suppress) e.preventDefault();
  });

  // A drag can end with the pointer off the canvas (selecting to the bottom/right
  // edge). Don't drop the drag on mouseleave — finish it on the window mouseup so
  // the copy still fires. Whichever mouseup runs first flips isDragging; the
  // other no-ops via the guard, so there's no double-copy.
  entry.canvas.addEventListener("mouseleave", () => {
    if (!entry.isDragging) return;
    const onWindowUp = (e: MouseEvent) => {
      if (!entry.isDragging) return;
      entry.isDragging = false;
      finishSelectionDrag(e);
    };
    window.addEventListener("mouseup", onWindowUp, { once: true });
  });

  entry.canvas.addEventListener("dblclick", (e) => {
    if (e.button !== 0) return;
    e.preventDefault();
    const cell = mouseToCell(entry, e);
    if (!cell) return;
    const word = wordRangeAt(entry, cell);
    if (!word) return;
    entry.selection = {
      anchor: { row: cell.row, col: word.startCol },
      head: { row: cell.row, col: word.endCol },
    };
    entry.selectionScrollOffset = entry.scrollOffset;
    entry.selectionAnchorText = rowText(entry, cell.row);
    entry.selectionVisible = true;
    paintAll(entry);
    const text = serializeSelection(entry);
    if (!text) return;
    copyWithToast(entry, text);
  });

  // ── Wheel: scrollback (primary screen) or PTY forward (alt screen) ──
  // The viewport is canvas-only — the browser has no native scroll. We
  // translate wheel pixels into terminal lines and let the backend route:
  // primary screen → local scrollback navigation, alt screen → mouse
  // report or arrow-key fallback to the running TUI app (claude, vim, …).
  entry.container.addEventListener(
    "wheel",
    (e) => {
      e.preventDefault();
      // Terminal standard (VTE, kitty, Ghostty): 3 lines per wheel notch.
      // WebKitGTK reports one notch as a 40px pixel delta (its
      // pixelsPerLineStep), and hi-res wheels split that into many sub-line
      // events — so map 40px → 3 lines uniformly and carry the fractional
      // remainder in an accumulator instead of rounding each event (rounding
      // dropped most hi-res travel: each fragment rounded to 0). Touchpads
      // ride the same mapping, like every GTK terminal.
      let raw: number;
      switch (e.deltaMode) {
        case WheelEvent.DOM_DELTA_LINE:
          raw = e.deltaY * 3;
          break;
        case WheelEvent.DOM_DELTA_PAGE:
          raw = e.deltaY * entry.rows;
          break;
        default:
          raw = (e.deltaY / 40) * 3;
          break;
      }
      // Direction change discards the leftover so it can't fight the new
      // gesture's first event.
      if (Math.sign(raw) !== Math.sign(entry.wheelAccum)) entry.wheelAccum = 0;
      entry.wheelAccum += raw;
      const lines = Math.trunc(entry.wheelAccum);
      entry.wheelAccum -= lines;
      if (lines === 0) return;
      const cell = pointerCell(entry, e);
      invoke("terminal_scroll", {
        sessionId: entry.sessionId,
        delta: -lines,
        col: cell.col,
        row: cell.row,
      }).catch((err: unknown) => console.error("terminal_scroll failed", err));
    },
    { passive: false },
  );
}

function quoteIntoPrompt(entry: Entry, text: string): void {
  const owner = entry.ownerSessionId;
  const route = quoteRoute(text, {
    planReview: appStore.get(planReviewStatusMapAtom)[owner],
    pendingAsk: Boolean(appStore.get(pendingAsksAtom)[owner]),
    pendingAttention: Boolean(appStore.get(pendingAttentionAtom)[owner]),
    root: appStore.get(programStatusMapAtom)[owner],
  });
  if (route.kind === "waiting") {
    copyWithToast(entry, text, "Session may be waiting for an answer. Copied to clipboard instead", "info");
  } else if (route.kind === "paste") {
    invoke("terminal_paste", { sessionId: entry.sessionId, text: route.quote, requireBracketed: true }).catch(
      (err: unknown) => {
        console.error("quote paste failed", err);
        copyWithToast(entry, text, "Could not quote. Copied to clipboard instead", "info");
      },
    );
  }
}

function copyWithToast(
  entry: Entry,
  text: string,
  message = "Copied to clipboard",
  type: "success" | "info" = "success",
): void {
  appStore.set(toastsAtom, { message, type });
  invoke("terminal_clipboard_write", { text }).catch((err: unknown) => {
    console.error("auto-copy failed", err);
  });
  entry.textarea.focus({ preventScroll: true });
}

function selectLine(entry: Entry, cell: CellCoord): void {
  const line = tripleClickSelection(entry.grid, entry.wrapped, cell.row, entry.cols, entry.scrollOffset);
  entry.selection = { anchor: line.anchor, head: line.head };
  entry.selectionScrollOffset = line.scrollOffset;
  entry.selectionAnchorText = rowText(entry, line.anchorRow);
  entry.selectionVisible = true;
  paintAll(entry);
  if (line.text) copyWithToast(entry, line.text);
}

function rowText(entry: Entry, row: number): string | null {
  const cells = entry.grid[row];
  if (!cells) return null;
  let text = "";
  for (const c of cells) text += c.ch ?? " ";
  return text.replace(/ +$/, "");
}

function syncSelectionToContent(entry: Entry): void {
  if (!entry.isAltScreen || !entry.selection || !entry.selectionAnchorText) return;
  const target = entry.selectionAnchorText;
  const oldAnchorRow = entry.selection.anchor.row;
  let bestRow = -1;
  let bestDistance = Infinity;
  for (let r = 0; r < entry.rows; r += 1) {
    if (rowText(entry, r) !== target) continue;
    const d = Math.abs(r - oldAnchorRow);
    if (d < bestDistance) {
      bestDistance = d;
      bestRow = r;
    }
  }
  if (bestRow === -1) {
    entry.selectionVisible = false;
    return;
  }
  entry.selectionVisible = true;
  const delta = bestRow - oldAnchorRow;
  if (delta === 0) return;
  entry.selection = {
    anchor: { row: entry.selection.anchor.row + delta, col: entry.selection.anchor.col },
    head: { row: entry.selection.head.row + delta, col: entry.selection.head.col },
  };
}

const resolveCache = createResolveCache<ResolvedPath>({ now: () => Date.now() });

function linkCwdHint(entry: Entry): string | null {
  return appStore.get(cwdMapAtom)[entry.ownerSessionId] ?? null;
}

function resolveKey(entry: Entry, token: string): string {
  return `${entry.ownerSessionId}\u0000${linkCwdHint(entry) ?? ""}\u0000${token}`;
}

function invokeResolve(owner: string, cwdHint: string | null, token: string): Promise<ResolvedPath | null> {
  return invoke<ResolvedPath | null>("resolve_terminal_path", { sessionId: owner, cwdHint, token }).catch(
    (err: unknown) => {
      console.error("resolve_terminal_path failed", err);
      return null;
    },
  );
}

interface LinkTarget {
  osc8Uri: string | null;
  osc8Spans: LinkSpan[] | null;
  detected: { kind: LinkKind; text: string; spans: LinkSpan[] } | null;
  cacheState: CacheState;
}

function linkTargetAt(entry: Entry, cell: CellCoord, withDetection: boolean): LinkTarget {
  const row = entry.grid[cell.row];
  const target: LinkTarget = { osc8Uri: null, osc8Spans: null, detected: null, cacheState: "unknown" };
  if (!row) return target;
  const col = ownerCol(row, cell.col);
  const run = hyperlinkRun(row, col);
  if (run) {
    target.osc8Uri = row[col].hyperlink;
    target.osc8Spans = [{ row: cell.row, ...run }];
    return target;
  }
  if (!withDetection) return target;
  const raw = linkAtCell(entry.grid, entry.wrapped, cell.row, cell.col);
  const match = raw ? normalizeDetected(raw, entry.ownerSessionId === FREE_SHELL_OWNER) : null;
  if (!match) return target;
  if (match.kind === "path") target.cacheState = resolveCache.get(resolveKey(entry, match.text)).state;
  target.detected = match;
  return target;
}

function computeLinkHover(entry: Entry, cell: CellCoord, ctrl: boolean): LinkHover | null {
  const target = linkTargetAt(entry, cell, ctrl);
  const spans = resolveHover({
    cell,
    ctrl,
    osc8: target.osc8Spans,
    detected: target.detected,
    cacheState: target.cacheState,
  });
  const { detected } = target;
  if (detected?.kind === "path" && target.cacheState === "unknown" && ctrl) requestResolve(entry, detected.text);
  return spans.length > 0 ? { spans } : null;
}

function requestResolve(entry: Entry, token: string): void {
  const key = resolveKey(entry, token);
  const owner = entry.ownerSessionId;
  void resolveCache.request(key, () => invokeResolve(owner, linkCwdHint(entry), token)).then((answer) => {
    resolveCache.put(key, answer);
    if (entries.get(entry.sessionId) !== entry || !entry.lastPointer || entry.isDragging) return;
    refreshLinkHover(entry, entry.lastPointer.cell, entry.lastPointer.ctrl);
  });
}

function setLinkHover(entry: Entry, next: LinkHover | null): number[] {
  const rows = new Set([...spanRows(entry.linkHover?.spans), ...spanRows(next?.spans)]);
  const unchanged = spansEqual(entry.linkHover?.spans, next?.spans);
  entry.linkHover = next;
  entry.canvas.style.cursor = next ? "pointer" : "default";
  return unchanged ? [] : [...rows];
}

function refreshLinkHover(entry: Entry, cell: CellCoord, ctrl: boolean): void {
  entry.lastPointer = { cell, ctrl };
  const ys = setLinkHover(entry, computeLinkHover(entry, cell, ctrl));
  if (ys.length > 0) repaintRows(entry, ys);
}

function applyHoverExit(entry: Entry, event: "margin" | "mousedown" | "drag-start" | "mouseleave" | "blur"): void {
  const after = hoverAfter(event);
  if (after.clearPointer) entry.lastPointer = null;
  if (after.hover === "clear") {
    const ys = setLinkHover(entry, null);
    if (ys.length > 0) repaintRows(entry, ys);
  }
}

function routeClick(entry: Entry, cell: CellCoord, e: MouseEvent): void {
  const target = linkTargetAt(entry, cell, e.ctrlKey);
  const candidate: ClickCandidate | null = target.detected
    ? { kind: target.detected.kind, cached: target.detected.kind === "path" ? target.cacheState : "unknown" }
    : null;
  const { route } = clickRoute({
    osc8Uri: target.osc8Uri,
    ctrl: e.ctrlKey,
    shift: e.shiftKey,
    candidate,
    altScreen: entry.isAltScreen,
  });
  const ctx = { ownerSessionId: entry.ownerSessionId, isFreeShell: entry.ownerSessionId === FREE_SHELL_OWNER };
  const uriDeps = {
    shellOpen: (uri: string) => openShell(uri),
    resolveFile: (owner: string, path: string) => invokeResolve(owner, null, path),
    openFileTab,
    warn: (message: string) => console.warn(message),
  };
  const report = (err: unknown) => console.error("terminal link open failed", err);

  switch (route) {
    case "open-osc8":
      if (target.osc8Uri) void openTerminalUri(target.osc8Uri, ctx, uriDeps).catch(report);
      return;
    case "open-detected": {
      const detected = target.detected;
      if (!detected) return;
      if (detected.kind !== "path") {
        void openTerminalUri(detected.text, ctx, uriDeps).catch(report);
        return;
      }
      void openDetectedPath(entry, detected.text);
      return;
    }
    case "defer-path": {
      const detected = target.detected;
      if (!detected) return;
      void handleDeferredPath(
        {
          token: detected.text,
          ownerSessionId: entry.ownerSessionId,
          cell: { row: cell.row, col: cell.col },
          modifiers: { ctrl: e.ctrlKey, shift: e.shiftKey, alt: e.altKey },
          clickSeqAtClick: entry.clickSeq,
        },
        {
          resolve: (owner, token) => invokeResolve(owner, linkCwdHint(entry), token),
          isStillRegistered: () => entries.get(entry.sessionId) === entry,
          isAltScreenNow: () => entry.isAltScreen,
          clickSeqNow: () => entry.clickSeq,
          sendMouseButton: (kind, at, m) =>
            sendMouseButton(entry, "left", kind, at.col, at.row, { shiftKey: m.shift, ctrlKey: m.ctrl, altKey: m.alt }),
          openFileTab,
          cachePut: (token, value) => resolveCache.put(resolveKey(entry, token), value),
        },
      ).catch(report);
      return;
    }
    case "forward-to-app":
      sendMouseButton(entry, "left", "press", cell.col, cell.row, e);
      sendMouseButton(entry, "left", "release", cell.col, cell.row, e);
      return;
    case "none":
      return;
  }
}

async function openDetectedPath(entry: Entry, token: string): Promise<void> {
  const resolved = await invokeResolve(entry.ownerSessionId, linkCwdHint(entry), token);
  resolveCache.put(resolveKey(entry, token), resolved);
  if (!resolved || entries.get(entry.sessionId) !== entry) return;
  openFileTab({ resolved, sessionId: entry.ownerSessionId, line: resolved.line });
}

function wordRangeAt(entry: Entry, cell: CellCoord): { startCol: number; endCol: number } | null {
  const row = entry.grid[cell.row];
  return row ? wordRangeIn(row, entry.cols, cell.col) : null;
}

function pointerCell(entry: Entry, e: MouseEvent): CellCoord {
  const rect = entry.canvas.getBoundingClientRect();
  return clampedCell(
    e.clientX - rect.left,
    e.clientY - rect.top,
    entry.metrics.cssWidth,
    entry.metrics.cssHeight,
    entry.cols,
    entry.rows,
  );
}

function mouseToCell(entry: Entry, e: MouseEvent): CellCoord | null {
  const rect = entry.canvas.getBoundingClientRect();
  const x = e.clientX - rect.left;
  const y = e.clientY - rect.top;
  if (x < 0 || y < 0) return null;
  const col = Math.floor(x / entry.metrics.cssWidth);
  const row = Math.floor(y / entry.metrics.cssHeight);
  if (col >= entry.cols || row >= entry.rows) return null;
  return { col, row };
}

async function pasteFromClipboard(entry: Entry): Promise<void> {
  try {
    const text = await readClipboard().catch(() => "");
    if (text && text.length > 0) {
      await invoke("terminal_paste", { sessionId: entry.sessionId, text });
      return;
    }
    // No text in clipboard: forward Ctrl+V (\x16) so the underlying agent CLI
    // can handle non-text payloads (image paste in Claude Code, etc.).
    await invoke("write_to_session_pty", { sessionId: entry.sessionId, data: "\x16" });
  } catch (err) {
    console.error("clipboard read / paste failed", err);
  }
}

/// Walk the selection rectangle row-by-row, trimming trailing blanks per row
/// (matches how xterm.js and wezterm both serialize selected regions).
function serializeSelection(entry: Entry): string {
  if (!entry.selection) return "";
  const { startRow, endRow, startCol, endCol } = orderSelection(entry.selection);
  const delta = entry.scrollOffset - entry.selectionScrollOffset;
  const lines: string[] = [];
  for (let row = startRow; row <= endRow; row += 1) {
    const displayRow = row + delta;
    const cells = entry.grid[displayRow];
    if (!cells) continue;
    const from = row === startRow ? startCol : 0;
    const to = row === endRow ? endCol : entry.cols - 1;
    let text = "";
    for (let col = from; col <= to; col += 1) {
      text += cells[col]?.ch ?? " ";
    }
    lines.push(text.replace(/ +$/, ""));
  }
  return lines.join("\n");
}

function sendKeyEvent(entry: Entry, e: KeyboardEvent): void {
  const payload = keyEventPayload(e);
  invoke("terminal_input", { sessionId: entry.sessionId, event: payload }).catch(
    (err: unknown) => console.error("terminal_input failed", err),
  );
}

/// Send a composed string of text (from an IME `input` event or
/// `compositionend`). Encoded as a single-char-per-call stream so the
/// backend's encoder sees each grapheme independently — matches how native
/// keyboard input arrives.
function sendText(entry: Entry, text: string): void {
  for (const ch of text) {
    const payload: TerminalKeyEvent = {
      code: "IME",
      key: ch,
      text: ch,
      ctrl: false,
      shift: false,
      alt: false,
      meta: false,
    };
    invoke("terminal_input", { sessionId: entry.sessionId, event: payload }).catch(
      (err: unknown) => console.error("terminal_input failed", err),
    );
  }
  if (entry.selection) {
    entry.selection = null;
    paintAll(entry);
  }
}

/// Keys that carry no user intent for the PTY and must be dropped before
/// invoking `terminal_input`. Includes lone modifier keydowns (whose `key`
/// is the modifier's name and would otherwise be letter-mapped — e.g.
/// bare Ctrl as `Char('C')` which the backend encodes as Ctrl+C = SIGINT),
/// dead keys (accent lead-ins), and browser placeholders.
const DROPPED_CODES = new Set([
  "ControlLeft",
  "ControlRight",
  "ShiftLeft",
  "ShiftRight",
  "AltLeft",
  "AltRight",
  "MetaLeft",
  "MetaRight",
  "OSLeft",
  "OSRight",
]);

const DROPPED_KEYS = new Set([
  "Dead",
  "Unidentified",
  "Process",
  "Control",
  "Shift",
  "Alt",
  "Meta",
  "Super",
]);

function isModifierOrDead(e: KeyboardEvent): boolean {
  return DROPPED_CODES.has(e.code) || DROPPED_KEYS.has(e.key);
}

function focusCanvas(entry: Entry): void {
  // Input focus lives on the hidden textarea so IME/composition events
  // reach us; the canvas is purely visual + mouse.
  entry.textarea.focus({ preventScroll: true });
  reconcileBlink(entry);
}

// ── Private: resize + layout ──

function computeLayout(container: HTMLElement, metrics: FontMetrics, region: Region) {
  const rect = container.getBoundingClientRect();
  return readingLayout(rect.width, rect.height, metrics, region, appStore.get(readingTerminalAtom));
}

/// Poll the container until it has real dimensions, capped at ~1s. A few
/// RAFs are usually enough; in rare cases (pane animated in, React Suspense
/// boundary just resolved) the extra budget prevents us from seeding the
/// PTY with placeholder dimensions.
async function waitForLayout(container: HTMLElement): Promise<void> {
  for (let i = 0; i < 60; i += 1) {
    const rect = container.getBoundingClientRect();
    if (rect.width >= 100 && rect.height >= 50) return;
    await new Promise<void>((resolve) => requestAnimationFrame(() => resolve()));
  }
}

function waitForConfig(): Promise<void> {
  return waitUntil(() => appStore.get(configLoadedAtom), 1000, {
    now: () => performance.now(),
    nextFrame: () => new Promise<void>((resolve) => requestAnimationFrame(() => resolve())),
  });
}

function sizeCanvas(
  canvas: HTMLCanvasElement,
  cols: number,
  rows: number,
  metrics: FontMetrics,
): void {
  const { pixelWidth, pixelHeight } = pixelGeometry(cols, rows, metrics);
  canvas.width = pixelWidth;
  canvas.height = pixelHeight;
  canvas.style.width = `${cols * metrics.cssWidth}px`;
  canvas.style.height = `${rows * metrics.cssHeight}px`;
}

async function sendResize(entry: Entry): Promise<void> {
  const payload = nextResize(
    entry.lastRequested,
    entry.sessionId,
    entry.cols,
    entry.rows,
    entry.metrics,
  );
  if (!payload) return;
  const requested = recordRequest(payload);
  entry.lastRequested = requested;
  try {
    await invoke("resize_session_terminal", { ...payload });
  } catch (err) {
    entry.lastRequested = afterResizeFailure(entry.lastRequested, requested);
    console.error("resize_session_terminal failed", err);
  }
}

function fit(entry: Entry): void {
  // A display:none container measures 0x0; computeLayout would size it to its 80x24 fallback.
  const rect = entry.container.getBoundingClientRect();
  if (rect.width === 0 || rect.height === 0) return;
  const { cols, rows, centered } = computeLayout(entry.container, entry.metrics, entry.region);
  entry.container.style.justifyContent = centered ? "center" : "";
  const { pixelWidth, pixelHeight } = pixelGeometry(cols, rows, entry.metrics);
  if (cols !== entry.cols || rows !== entry.rows) {
    entry.cols = cols;
    entry.rows = rows;
    entry.grid = reshapeGrid(entry.grid, cols, rows);
    entry.wrapped = resizeWrapped(entry.wrapped, rows);
  }
  if (entry.canvas.width !== pixelWidth || entry.canvas.height !== pixelHeight) {
    sizeCanvas(entry.canvas, cols, rows, entry.metrics);
  }
  void sendResize(entry);
}

// ── Private: grid maintenance ──

function emptyCell(): CellSnapshot {
  return {
    ch: " ",
    fg: null,
    bg: null,
    bold: false,
    italic: false,
    underline: false,
    reverse: false,
    hyperlink: null,
  };
}

function emptyGrid(cols: number, rows: number): CellSnapshot[][] {
  const grid: CellSnapshot[][] = new Array(rows);
  for (let r = 0; r < rows; r += 1) {
    const row: CellSnapshot[] = new Array(cols);
    for (let c = 0; c < cols; c += 1) row[c] = emptyCell();
    grid[r] = row;
  }
  return grid;
}

function reshapeGrid(
  prev: CellSnapshot[][],
  cols: number,
  rows: number,
): CellSnapshot[][] {
  const next = emptyGrid(cols, rows);
  const copyRows = Math.min(prev.length, rows);
  for (let r = 0; r < copyRows; r += 1) {
    const copyCols = Math.min(prev[r].length, cols);
    for (let c = 0; c < copyCols; c += 1) next[r][c] = prev[r][c];
  }
  return next;
}

function resizeWrapped(prev: boolean[], rows: number): boolean[] {
  const next = prev.slice(0, rows);
  while (next.length < rows) next.push(false);
  return next;
}

function applyUpdate(entry: Entry, update: GridUpdate): void {
  if (update.totalRows !== entry.totalRows) {
    entry.totalRows = update.totalRows;
    entry.grid = reshapeGrid(entry.grid, entry.cols, update.totalRows);
    entry.wrapped = resizeWrapped(entry.wrapped, update.totalRows);
  }
  if (update.cols !== entry.cols) {
    // The backend's cols won the race; we rely on the next fit() cycle.
    entry.cols = update.cols;
    entry.grid = reshapeGrid(entry.grid, update.cols, entry.totalRows);
    sizeCanvas(entry.canvas, entry.cols, entry.totalRows, entry.metrics);
  }

  const previousCursor = entry.cursor;
  const touchedRows = new Set<number>();
  const previousSelection = entry.selection;
  const previousScrollDelta = entry.scrollOffset - entry.selectionScrollOffset;

  for (const row of update.rows) {
    if (row.index >= entry.grid.length) continue;
    entry.grid[row.index] = normalizeRow(row.cells, entry.cols);
    entry.wrapped[row.index] = row.wrapped === true;
    touchedRows.add(row.index);
  }

  const incomingImages = update.rows.some((row) => row.images !== undefined && row.images.length > 0);
  if (entry.rowsByHash.size > 0 || incomingImages) {
    entry.rowImages = applyRowImages(entry.rowImages, update);
    const previousHashes = [...entry.rowsByHash.keys()];
    entry.rowsByHash = indexRowsByHash(entry.rowImages);
    for (const hash of previousHashes) {
      if (!entry.rowsByHash.has(hash)) entry.animations.stop(hash);
    }
    entry.images.setVisible(new Set(entry.rowsByHash.keys()));
  }

  entry.cursor = update.cursor;
  entry.title = update.title;
  const titleTarget = programTitleTarget(entry.sessionId);
  if (titleTarget !== null && !destroyEpochs.isStale(entry.ownerSessionId, entry.destroyEpoch)) {
    setTerminalTitle(titleTarget, update.title);
  }
  const scrollChanged = entry.scrollOffset !== update.scrollOffset;
  if (scrollChanged) {
    entry.scrollOffset = update.scrollOffset;
    entry.scrollIndicator.style.display = update.scrollOffset > 0 ? "block" : "none";
  }
  entry.isAltScreen = update.isAltScreen;
  entry.mouseTracking = update.mouseTracking;
  const viewportMoved = entry.viewportTop !== update.viewportTop;
  entry.viewportTop = update.viewportTop;
  entry.reflowEpoch = update.reflowEpoch;
  syncFindView(entry, viewportMoved, touchedRows);
  syncSelectionToContent(entry);

  if (entry.linkHover) {
    const first = entry.linkHover.spans[0];
    const needs = hoverNeedsRefresh({
      spans: entry.linkHover.spans,
      chain: first ? rowChain(entry.wrapped, first.row, entry.grid.length) : null,
      touchedRows: update.rows.map((r) => r.index),
      scrollChanged,
      isDragging: entry.isDragging,
    });
    if (needs) {
      const next = entry.lastPointer ? computeLinkHover(entry, entry.lastPointer.cell, entry.lastPointer.ctrl) : null;
      for (const y of setLinkHover(entry, next)) touchedRows.add(y);
    }
  }

  const selectionMoved = entry.selection !== previousSelection || entry.scrollOffset - entry.selectionScrollOffset !== previousScrollDelta;
  if (selectionMoved) {
    if (previousSelection) for (const y of selectionRowExtent(previousSelection, previousScrollDelta, entry.rows)) touchedRows.add(y);
    if (entry.selection) {
      for (const y of selectionRowExtent(entry.selection, entry.scrollOffset - entry.selectionScrollOffset, entry.rows)) touchedRows.add(y);
    }
  }

  // The cursor area needs repainting whenever the cursor moves, even if the
  // underlying row did not otherwise change.
  if (
    previousCursor.x !== update.cursor.x ||
    previousCursor.y !== update.cursor.y ||
    previousCursor.visible !== update.cursor.visible ||
    previousCursor.shape !== update.cursor.shape ||
    previousCursor.blink !== update.cursor.blink
  ) {
    touchedRows.add(previousCursor.y);
    touchedRows.add(update.cursor.y);
    entry.cursorBlink.activity();
  }

  repaintRows(entry, touchedRows);
  reconcileBlink(entry);
}

function normalizeRow(cells: CellSnapshot[], cols: number): CellSnapshot[] {
  if (cells.length === cols) return cells;
  if (cells.length > cols) return cells.slice(0, cols);
  const extended = cells.slice();
  while (extended.length < cols) extended.push(emptyCell());
  return extended;
}

// ── Private: painting ──

function paintAll(entry: Entry): void {
  entry.ctx.fillStyle = TERM_THEME.background;
  entry.ctx.fillRect(0, 0, entry.canvas.width, entry.canvas.height);
  const all: number[] = [];
  for (let y = 0; y < entry.rows; y += 1) {
    paintRow(entry, y);
    all.push(y);
  }
  paintOverlays(entry, all);
  paintCursor(entry);
}

function paintOverlays(entry: Entry, ys: number[]): void {
  paintFindMatches({ ctx: entry.ctx, metrics: entry.metrics, grid: entry.grid, find: entry.find?.controller ?? null }, ys);
  paintSelectionRows(entry, ys);
}

function repaintRows(entry: Entry, ys: Iterable<number>): void {
  repaintRowsPure(ys, entry.rows, entry.cursor.y, {
    paintRow: (y) => paintRow(entry, y),
    paintOverlays: (rows) => paintOverlays(entry, rows),
    paintCursor: () => paintCursor(entry),
  });
}

function paintRow(entry: Entry, y: number): void {
  const { ctx, metrics, atlas, cols } = entry;
  const row = entry.grid[y];
  const dyCell = y * metrics.cellHeight;

  // Clear the row background first.
  ctx.fillStyle = TERM_THEME.background;
  ctx.fillRect(0, dyCell, cols * metrics.cellWidth, metrics.cellHeight);

  const layers = imageLayers(entry.rowImages[y] ?? []);
  drawImageRuns(entry, layers.underBackground, y);

  for (let x = 0; x < cols; x += 1) {
    const cell = row[x];
    const span = cellSpan(row, x);
    let bg = rgbaToCss(cell.bg, TERM_THEME.background);
    if (cell.reverse) bg = rgbaToCss(cell.fg, TERM_THEME.foreground);
    if (bg !== TERM_THEME.background) {
      ctx.fillStyle = bg;
      ctx.fillRect(x * metrics.cellWidth, dyCell, metrics.cellWidth * span, metrics.cellHeight);
    }
    if (span === 2) x += 1;
  }

  drawImageRuns(entry, layers.underText, y);

  for (let x = 0; x < cols; x += 1) {
    const cell = row[x];
    const dxCell = x * metrics.cellWidth;
    const span = cellSpan(row, x);

    const geometry: CellGeometry = {
      origin: dxCell,
      cellWidth: metrics.cellWidth,
      cellHeight: metrics.cellHeight,
      baseline: metrics.baseline,
      thickness: Math.max(1, Math.floor(metrics.cellHeight / 16)),
      span,
    };
    const hovered = !cell.underline && cellInSpans(entry.linkHover?.spans, y, x);
    const plan = cellPlan(hovered ? { ...cell, underline: true } : cell, geometry, { fg: TERM_THEME.foreground, bg: TERM_THEME.background });
    ctx.globalAlpha = plan.alpha;

    if (plan.drawGlyph && cell.ch && cell.ch !== " ") {
      atlas.drawGlyph(ctx, dxCell, dyCell, cell.ch, plan.glyphColor, cell.bold, cell.italic, span);
    }

    if (plan.underline) {
      ctx.fillStyle = plan.underlineColor;
      if (plan.underline.kind === "segments") {
        for (const seg of plan.underline.segments) ctx.fillRect(dxCell + seg.x, dyCell + seg.y, seg.w, seg.h);
      } else {
        ctx.strokeStyle = plan.underlineColor;
        ctx.lineWidth = geometry.thickness;
        const offset = geometry.thickness % 2 === 1 ? 0.5 : 0;
        ctx.save();
        ctx.beginPath();
        ctx.rect(dxCell, dyCell, geometry.cellWidth * geometry.span, geometry.cellHeight);
        ctx.clip();
        ctx.beginPath();
        plan.underline.points.forEach((pt, i) => {
          const px = dxCell + pt.x;
          const py = dyCell + pt.y + offset;
          if (i === 0) ctx.moveTo(px, py);
          else ctx.lineTo(px, py);
        });
        ctx.stroke();
        ctx.restore();
      }
    }

    if (plan.strike) {
      ctx.fillStyle = plan.glyphColor;
      ctx.fillRect(dxCell + plan.strike.x, dyCell + plan.strike.y, plan.strike.w, plan.strike.h);
    }
    ctx.globalAlpha = 1;

    // The snapshot carries an empty continuation cell after a wide cell. Skip it
    // so we do not paint over the right half of the glyph we just drew.
    if (span === 2) x += 1;
  }

  drawImageRuns(entry, layers.overText, y);
}

function indexRowsByHash(rowImages: ImageRun[][]): Map<string, number[]> {
  const byHash = new Map<string, number[]>();
  rowImages.forEach((runs, y) => {
    for (const run of runs) {
      const rows = byHash.get(run.hash);
      if (!rows) byHash.set(run.hash, [y]);
      else if (rows[rows.length - 1] !== y) rows.push(y);
    }
  });
  return byHash;
}

function entryOnScreen(entry: Entry): boolean {
  return isOnScreen({
    regionHidden: hiddenRegions.has(entry.region),
    displayed: entry.container.style.display !== "none",
    region: entry.region,
    isActiveQuakeKey: activeIds.get("quake") === entry.sessionId,
    assignedToPane: isAssigned(entry.sessionId),
  });
}

function drawImageRuns(entry: Entry, runs: ImageRun[], y: number): void {
  if (runs.length === 0 || !entryOnScreen(entry)) return;
  const { ctx, metrics, images } = entry;
  const smoothingBefore = ctx.imageSmoothingEnabled;
  for (const run of runs) {
    const bitmap = images.get(run.hash);
    if (!bitmap) continue;
    const r = runRects(run, bitmap.width, bitmap.height, metrics.cellWidth, metrics.cellHeight, y * metrics.cellHeight);
    if (!r) continue;
    images.touch(run.hash);
    const p = drawParams(r);
    ctx.imageSmoothingEnabled = p.smooth;
    if ("frames" in bitmap) {
      const frame = bitmap.frames[entry.animations.frameOf(run.hash)] ?? bitmap.frames[0];
      ctx.drawImage(frame as ImageBitmap, p.sx, p.sy, p.sw, p.sh, r.dx, r.dy, r.dw, r.dh);
      if (windowShown().isShown()) entry.animations.start(run.hash, bitmap.delays);
      else windowShown().recheck();
    } else {
      ctx.drawImage(bitmap, p.sx, p.sy, p.sw, p.sh, r.dx, r.dy, r.dw, r.dh);
    }
  }
  ctx.imageSmoothingEnabled = smoothingBefore;
}

function repaintImageRows(entry: Entry, hash: string): void {
  const rows = entry.rowsByHash.get(hash);
  if (!rows) return;
  repaintRows(entry, rows);
}

function isAnimationVisible(entry: Entry, hash: string): boolean {
  const shown = windowShown();
  if (!shown.isShown()) {
    shown.recheck();
    return false;
  }
  return entry.rowsByHash.has(hash) && entryOnScreen(entry);
}

function repaintAnimatedImages(): void {
  for (const entry of entries.values()) {
    if (entry.container.style.display === "none" || hiddenRegions.has(entry.region)) continue;
    for (const hash of entry.rowsByHash.keys()) {
      const bitmap = entry.images.get(hash);
      if (bitmap && "frames" in bitmap) repaintImageRows(entry, hash);
    }
  }
}

function paintCursor(entry: Entry): void {
  if (!entry.cursor.visible || !entry.cursorBlink.visible()) return;
  const { ctx, metrics, cursor, cols, rows } = entry;
  if (cursor.x < 0 || cursor.x >= cols || cursor.y < 0 || cursor.y >= rows) return;

  const cell = entry.grid[cursor.y]?.[cursor.x] ?? emptyCell();
  const plan = cursorPlan(cursor.shape ?? "block", cell, cursor.x, cursor.y, metrics);

  const span = cellSpan(entry.grid[cursor.y] ?? [], cursor.x);
  ctx.fillStyle = TERM_THEME.cursor;
  ctx.fillRect(plan.rect.x, plan.rect.y, plan.drawGlyph ? plan.rect.w * span : plan.rect.w, plan.rect.h);

  if (plan.drawGlyph && cell.ch && cell.ch !== " ") {
    entry.atlas.drawGlyph(
      ctx,
      plan.rect.x,
      plan.rect.y,
      cell.ch,
      TERM_THEME.cursorAccent,
      cell.bold,
      cell.italic,
      span,
    );
  }
}
