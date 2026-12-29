import { useState, useEffect, useCallback, useMemo, useRef } from "react";
import { focusIfPanelZone } from "@/lib/panelFocus";
import { ProgressBar } from "@/components/ui/ProgressBar";
import { DiffRows, type DiffRowsHandle } from "@/components/diff/DiffRows";
import { buildDiffModel, mapChunks, type DiffModel, type ModelSection } from "@/lib/diffModel";
import type { NoChunkReason } from "@/lib/prDiff";
import { useAtomValue, useSetAtom } from "jotai";
import { invoke } from "@tauri-apps/api/core";
import { activeSessionFilesAtom } from "@/stores/files";
import { zenModeAtom, zenActiveZoneAtom, prZenAtom, type CommitScope } from "@/stores/zenMode";
import { conflictsZenOpenAtom } from "@/stores/conflict";
import { filePickerOpenAtom } from "@/stores/rightPanel";
import { toastsAtom } from "@/stores/toast";
import { ChevronUp, ChevronDown, ChevronRight, ChevronLeft, Copy, Maximize2 } from "lucide-react";
import {
  Tooltip,
  TooltipTrigger,
  TooltipContent,
} from "@/components/ui/tooltip";
import { useShortcutHints } from "@/hooks/useShortcutHints";
import { withHint } from "@/lib/shortcutHint";

function relativePath(filePath: string): string {
  const parts = filePath.split("/");
  const wtIdx = parts.indexOf(".worktrees");
  if (wtIdx >= 0 && wtIdx + 3 < parts.length) {
    return parts.slice(wtIdx + 3).join("/");
  }
  const projIdx = parts.findIndex((_p, i) => i > 2 && parts[i - 1] === "Projects");
  if (projIdx >= 0 && projIdx + 1 < parts.length) {
    return parts.slice(projIdx + 1).join("/");
  }
  return parts.slice(-3).join("/");
}

const NO_CHUNK_MESSAGE: Record<Exclude<NoChunkReason, "rename">, string> = {
  binary: "Binary file: no text diff",
  "empty-new": "Empty file added",
  "empty-deleted": "Empty file deleted",
  mode: "File mode changed",
};

function noChunkMessage(sections: ModelSection[]): string {
  const section = sections.find((s) => s.reason !== null);
  if (!section?.reason) return "No changes";
  if (section.reason !== "rename") return NO_CHUNK_MESSAGE[section.reason];
  return `Renamed from ${section.renamedFrom} to ${section.ownFile}`;
}

interface ShownDiff {
  source: string;
  model: DiffModel;
  active: number;
  collapsed: Set<number>;
}

function nextShown(previous: ShownDiff | null, source: string, model: DiffModel): ShownDiff {
  if (previous?.source !== source) return { source, model, active: 0, collapsed: new Set() };
  const mapped = mapChunks(previous.model.chunks, model.chunks, previous.active, previous.collapsed);
  return { source, model, ...mapped };
}

const NOTHING_COLLAPSED: ReadonlySet<number> = new Set();

interface DiffViewProps {
  filePath: string;
  sessionId: string;
  sideBySide?: boolean;
  onOpenZen?: () => void;
  /// Mark `true` when this DiffView is rendered inside Zen's viewer zone.
  /// Used to gate the keyboard listener via the zenActiveZoneAtom so the
  /// underlying (non-Zen) DiffView stops handling keys while Zen is open
  /// and the in-Zen copy fires only when zone === "viewer".
  inZen?: boolean;
  /// Optional file navigation callback. When provided, DiffView renders prev/
  /// next chevrons in its header and binds Ctrl+Left/Right to call it. Owner
  /// decides what "next file" means — e.g., next entry in the Zen state.files
  /// list, or next entry in `activeSessionFilesAtom` for a Diff tab.
  onNavFile?: (direction: "prev" | "next") => void;
  commit?: { hash: string; scope: CommitScope } | null;
}

export function DiffView({ filePath, sessionId, sideBySide = false, onOpenZen, inZen = false, onNavFile, commit = null }: DiffViewProps) {
  const { hint } = useShortcutHints();
  const [shown, setShown] = useState<ShownDiff | null>(null);
  const model = shown?.model ?? null;
  const chunks = useMemo(() => model?.chunks ?? [], [model]);
  const activeHunk = shown?.active ?? 0;
  const collapsedHunks = shown?.collapsed ?? NOTHING_COLLAPSED;
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const files = useAtomValue(activeSessionFilesAtom);
  const setToasts = useSetAtom(toastsAtom);
  const scrollRef = useRef<HTMLDivElement>(null);
  const listRef = useRef<DiffRowsHandle>(null);
  const requestRef = useRef(0);

  const fileTimestamp = commit ? 0 : (files.find((f) => f.path === filePath)?.timestamp ?? 0);

  const fetchDiff = useCallback(() => {
    setLoading(true);
    setError(null);

    const source = JSON.stringify([sessionId, filePath, commit?.scope, commit?.hash]);
    const id = ++requestRef.current;
    const request = commit
      ? invoke<{ diff_text: string }>("get_commit_file_diff", {
          scope: commit.scope,
          hash: commit.hash,
          filePath,
        })
      : invoke<{ diff_text: string }>("get_file_diff", { sessionId, filePath });
    request
      .then((res) => {
        if (id !== requestRef.current) return;
        const next = buildDiffModel(res.diff_text);
        setShown((previous) => nextShown(previous, source, next));
        setLoading(false);
      })
      .catch((err: unknown) => {
        if (id !== requestRef.current) return;
        setError(String(err));
        setLoading(false);
      });
  }, [filePath, sessionId, commit?.hash, commit?.scope]);

  useEffect(() => {
    fetchDiff();
  }, [fetchDiff, fileTimestamp]);

  const selectChunk = useCallback((index: number) => {
    setShown((previous) => previous && { ...previous, active: index });
  }, []);

  const navigateHunk = useCallback((direction: -1 | 1) => {
    const next = Math.max(0, Math.min(chunks.length - 1, activeHunk + direction));
    if (next === activeHunk) return;
    selectChunk(next);
    listRef.current?.scrollToChunk(next);
  }, [chunks.length, activeHunk, selectChunk]);

  const toggleCollapse = useCallback((index: number) => {
    setShown((previous) => {
      if (!previous) return previous;
      const collapsed = new Set(previous.collapsed);
      if (!collapsed.delete(index)) collapsed.add(index);
      return { ...previous, collapsed };
    });
  }, []);

  // Steal focus when the panel zone wrapper gets focused (Alt+Left/Right)
  useEffect(() => {
    const el = scrollRef.current;
    if (!el) return;

    const panel = el.closest("[data-focus-zone='panel']") as HTMLElement | null;
    if (!panel) return;

    function handleFocus(e: FocusEvent) {
      if (e.target === panel) {
        scrollRef.current?.focus();
      }
    }

    panel.addEventListener("focus", handleFocus, true);
    return () => panel.removeEventListener("focus", handleFocus, true);
  });

  // Focus on mount
  useEffect(() => {
    focusIfPanelZone(scrollRef.current);
  }, [filePath]);

  // Keyboard: J/K and Alt+Up/Down for hunks, Space for collapse.
  //
  // The listener is window-level so DOM focus doesn't gate it (Tauri's WebKit
  // on Linux drops `tabIndex=-1` focus across rapid React commits). Activity
  // is gated by Zen state instead: when Zen is open, only the in-Zen DiffView
  // (zone="viewer") fires; when Zen is closed, only the regular tab copy
  // fires. Result: exactly one DiffView listener live at any moment, no
  // race with FilesChip / PrViewer in the Zen sidebar.
  const zenState = useAtomValue(zenModeAtom);
  const conflictsZen = useAtomValue(conflictsZenOpenAtom);
  const prZen = useAtomValue(prZenAtom);
  const zenZone = useAtomValue(zenActiveZoneAtom);
  const filePickerOpen = useAtomValue(filePickerOpenAtom);
  const anyZenOpen = zenState.open || conflictsZen || prZen !== null;
  // The Diff panel's file picker (Ctrl+Shift+K) needs the arrow keys for its
  // own j/k+Enter cursor. DiffView's window-capture listener fires before
  // the picker's React onKeyDown, so we bail here whenever the picker is up.
  // Zen's in-viewer DiffView ignores this — the picker is panel-scoped.
  const listenerActive = inZen
    ? anyZenOpen && zenZone === "viewer"
    : !anyZenOpen && !filePickerOpen;

  useEffect(() => {
    if (!listenerActive) return;

    function handleKeyDown(e: KeyboardEvent) {
      if (document.querySelector('[data-slot="dialog-content"]')) return;
      const target = e.target as HTMLElement | null;
      const inField = target?.tagName === "INPUT"
        || target?.tagName === "TEXTAREA"
        || !!target?.closest(".cm-editor")
        || target?.getAttribute("contenteditable") === "true";
      if (inField) return;
      // Ctrl+←/→ — file prev/next when the owner wired a callback. Captured
      // before the modifier-bail below so this is the only Ctrl combo we
      // claim from the global registry.
      if (onNavFile && e.ctrlKey && !e.metaKey && !e.altKey && !e.shiftKey) {
        if (e.code === "ArrowLeft") {
          e.preventDefault();
          e.stopPropagation();
          onNavFile("prev");
          return;
        }
        if (e.code === "ArrowRight") {
          e.preventDefault();
          e.stopPropagation();
          onNavFile("next");
          return;
        }
      }
      if (e.ctrlKey || e.metaKey || e.shiftKey) return;
      if (chunks.length > 1) {
        if (e.code === "KeyK" || e.code === "ArrowUp") {
          e.preventDefault();
          e.stopPropagation();
          navigateHunk(-1);
          return;
        }
        if (e.code === "KeyJ" || e.code === "ArrowDown") {
          e.preventDefault();
          e.stopPropagation();
          navigateHunk(1);
          return;
        }
      }
      if (e.code === "Space" && !e.altKey) {
        e.preventDefault();
        toggleCollapse(activeHunk);
      }
    }

    window.addEventListener("keydown", handleKeyDown, true);
    return () => window.removeEventListener("keydown", handleKeyDown, true);
  }, [chunks.length, activeHunk, navigateHunk, toggleCollapse, listenerActive, onNavFile]);

  if (loading && !shown) {
    return (
      <div className="flex h-full flex-col items-center justify-center gap-2 px-6">
        <ProgressBar className="max-w-32" />
        <span className="text-[11px] text-muted-foreground">Loading diff...</span>
      </div>
    );
  }

  if (error || !shown) {
    return (
      <div className="flex h-full items-center justify-center">
        <span className="text-[11px] text-red-400">{error}</span>
      </div>
    );
  }

  const { sections } = shown.model;
  const shownFiles = new Set(chunks.map((chunk) => chunk.ownFile));
  const copied = chunks.length > 0 ? sections.filter((s) => shownFiles.has(s.ownFile)) : sections;
  const renamedFrom = copied.find((s) => s.renamedFrom !== null)?.renamedFrom;
  const changed = chunks.flatMap((chunk) => chunk.body);
  const adds = changed.filter((l) => l.type === "add").length;
  const removes = changed.filter((l) => l.type === "remove").length;
  const relPath = relativePath(filePath);

  function copyDiff() {
    const text = copied.map((section) => section.text).join("");
    void invoke("terminal_clipboard_write", { text })
      .then(() => setToasts({ message: "Diff copied", type: "success", skipHistory: true }))
      .catch(() => setToasts({ message: "Copy failed", type: "error", skipHistory: true }));
  }

  return (
    <div className="flex h-full min-h-0 flex-col overflow-hidden">
      {/* File header + hunk navigation */}
      <div className="flex shrink-0 items-center justify-between border-b border-border/50 px-3 py-1.5">
        <div className="flex min-w-0 items-center gap-1">
          {onNavFile && (
            <>
              <Tooltip>
                <TooltipTrigger
                  render={
                    <button
                      onClick={() => onNavFile("prev")}
                      className="flex size-5 shrink-0 items-center justify-center rounded text-muted-foreground hover:bg-secondary hover:text-foreground transition-colors"
                      aria-label="Previous file"
                    />
                  }
                >
                  <ChevronLeft size={12} />
                </TooltipTrigger>
                <TooltipContent side="bottom" className="text-[10px]">Previous file (Ctrl+←)</TooltipContent>
              </Tooltip>
              <Tooltip>
                <TooltipTrigger
                  render={
                    <button
                      onClick={() => onNavFile("next")}
                      className="flex size-5 shrink-0 items-center justify-center rounded text-muted-foreground hover:bg-secondary hover:text-foreground transition-colors"
                      aria-label="Next file"
                    />
                  }
                >
                  <ChevronRight size={12} />
                </TooltipTrigger>
                <TooltipContent side="bottom" className="text-[10px]">Next file (Ctrl+→)</TooltipContent>
              </Tooltip>
            </>
          )}
          <Tooltip>
            <TooltipTrigger className="cursor-default min-w-0">
              <span className="block truncate text-[11px] font-medium text-foreground/80 font-mono">
                {renamedFrom ? `${renamedFrom} → ${relPath}` : relPath}
              </span>
            </TooltipTrigger>
            <TooltipContent side="bottom" className="max-w-md">
              <p className="font-mono text-xs break-all">{filePath}</p>
            </TooltipContent>
          </Tooltip>
        </div>
        <div className="flex shrink-0 items-center gap-2 ml-2">
          <span className="text-[10px] text-green-400">+{adds}</span>
          <span className="text-[10px] text-red-400">-{removes}</span>
          {chunks.length > 1 && (
            <div className="flex items-center gap-0.5 ml-1">
              <span className="text-[10px] text-muted-foreground">
                {activeHunk + 1}/{chunks.length}
              </span>
              <Tooltip>
                <TooltipTrigger
                  render={
                    <button
                      onClick={() => navigateHunk(-1)}
                      disabled={activeHunk <= 0}
                      className="flex size-5 items-center justify-center rounded text-muted-foreground hover:bg-secondary disabled:opacity-30 transition-colors"
                      aria-label="Previous change (K)"
                    />
                  }
                >
                  <ChevronUp size={12} />
                </TooltipTrigger>
                <TooltipContent side="bottom" className="text-[10px]">Previous change (K)</TooltipContent>
              </Tooltip>
              <Tooltip>
                <TooltipTrigger
                  render={
                    <button
                      onClick={() => navigateHunk(1)}
                      disabled={activeHunk >= chunks.length - 1}
                      className="flex size-5 items-center justify-center rounded text-muted-foreground hover:bg-secondary disabled:opacity-30 transition-colors"
                      aria-label="Next change (J)"
                    />
                  }
                >
                  <ChevronDown size={12} />
                </TooltipTrigger>
                <TooltipContent side="bottom" className="text-[10px]">Next change (J)</TooltipContent>
              </Tooltip>
            </div>
          )}
          {copied.length > 0 && (
            <Tooltip>
              <TooltipTrigger
                render={
                  <button
                    onClick={copyDiff}
                    className="flex size-5 items-center justify-center rounded text-muted-foreground hover:bg-secondary hover:text-foreground transition-colors"
                    aria-label="Copy diff"
                  />
                }
              >
                <Copy size={11} />
              </TooltipTrigger>
              <TooltipContent side="bottom" className="text-[10px]">Copy diff</TooltipContent>
            </Tooltip>
          )}
          {onOpenZen && (
            <Tooltip>
              <TooltipTrigger
                render={
                  <button
                    onClick={onOpenZen}
                    className="flex size-5 items-center justify-center rounded text-muted-foreground hover:bg-secondary hover:text-foreground transition-colors"
                    aria-label="Expand to Zen Mode"
                  />
                }
              >
                <Maximize2 size={11} />
              </TooltipTrigger>
              <TooltipContent side="bottom" className="text-[10px]">{withHint("Expand", hint("expand-zen"))}</TooltipContent>
            </Tooltip>
          )}
        </div>
      </div>

      {chunks.length === 0 ? (
        <div className="flex min-h-0 flex-1 items-center justify-center px-3 py-2 text-center">
          <span className="text-[11px] text-muted-foreground">{noChunkMessage(sections)}</span>
        </div>
      ) : (
        <DiffRows
          ref={listRef}
          scrollRef={scrollRef}
          label="File diff"
          source={shown.source}
          chunks={chunks}
          split={sideBySide}
          activeChunk={activeHunk}
          collapsed={collapsedHunks}
          activeView={listenerActive}
          onSelectChunk={selectChunk}
        />
      )}
    </div>
  );
}
