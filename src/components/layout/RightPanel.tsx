import { useState, useEffect, useCallback, useRef } from "react";
import { focusIfPanelZone } from "@/lib/panelFocus";
import { useAtom, useAtomValue, useSetAtom } from "jotai";
import {
  activeTabAtom,
  activeTabsAtom,
  activePanelViewAtom,
  setTabPathAction,
  tabOpenedSignalAtom,
  filePickerOpenAtom,
  viewPanelLabel,
  type Tab,
  type TabType,
} from "@/stores/rightPanel";
import { activePlanCapabilityAtom, fetchPlanCapabilityAction } from "@/stores/plan";
import { focusZoneAtom, previousNonTerminalZoneAtom } from "@/stores/shortcuts";
import { configAtom } from "@/stores/config";
import { useFocusPulse } from "@/hooks/useFocusPulse";
import { activeSessionIdAtom } from "@/stores/workspace";
import { AnnotationsDrawer } from "@/components/plan/AnnotationsDrawer";
import { PlanPanel } from "@/components/plan/PlanPanel";
import { TranscriptViewer } from "@/components/session/TranscriptViewer";
import { DiffView } from "@/components/plan/DiffView";
import { PlanListView } from "@/components/panel/PlanListView";
// PlanSidebar will be replaced by annotations drawer in the plan panel
import { FileListView } from "@/components/panel/FileListView";
import { SpecListView } from "@/components/panel/SpecListView";
import { SpecContentWrapper } from "@/components/spec/SpecContentWrapper";
import { GitPanel } from "@/components/git/GitPanel";
import { FileBrowser } from "@/components/files/FileBrowser";
import { ObsidianNoteView } from "@/components/obsidian/ObsidianNoteView";
import { ClickUpPanel } from "@/components/clickup/ClickUpPanel";
import { ClickUpTaskTab } from "@/components/clickup/ClickUpTaskTab";
import { LinearIssueTab } from "@/components/linear/LinearIssueTab";
import { LinearVaultIssueTab } from "@/components/linear/LinearVaultIssueTab";
import type { VaultIssueTarget } from "@/stores/linearVaultTab";
import { LinearPanel } from "@/components/linear/LinearPanel";
import { CrossSessionPanel } from "@/components/crosssession/CrossSessionPanel";
import { AgentActivityPanel } from "@/components/agentactivity/AgentActivityPanel";
import { ArtifactsPanel } from "@/components/artifacts/ArtifactsPanel";
import { VaultNoteFinder } from "@/components/obsidian/VaultNoteFinder";
import * as terminalService from "@/components/terminal/terminalService";
import { FileTabEditor } from "@/components/editor/FileTabEditor";
import { DOCK_SLOT_ATTR } from "@/components/browser/BrowserHost";
import { browserModeForSessionAtom, browserSetModeAction } from "@/stores/browser";
import { openZenModeAtom } from "@/stores/zenMode";
import { activeSessionFilesAtom } from "@/stores/files";
import { TabBar } from "@/components/ui/TabBar";
import { FolderOpen } from "lucide-react";
import { Tooltip, TooltipTrigger, TooltipContent } from "@/components/ui/tooltip";
import { useShortcutHints } from "@/hooks/useShortcutHints";
import { withHint } from "@/lib/shortcutHint";

const PICKER_TYPES: TabType[] = ["plan", "file", "diff", "spec", "obsidiannote"];

interface RightPanelProps {
  collapsed: boolean;
}

export function RightPanel({ collapsed }: RightPanelProps) {
  const { hint } = useShortcutHints();
  const activeTab = useAtomValue(activeTabAtom);
  const tabs = useAtomValue(activeTabsAtom);
  const [activePanelView, setActivePanelView] = useAtom(activePanelViewAtom);
  const sessionId = useAtomValue(activeSessionIdAtom);
  const planCapability = useAtomValue(activePlanCapabilityAtom);
  const fetchPlanCapability = useSetAtom(fetchPlanCapabilityAction);
  const setFocusZone = useSetAtom(focusZoneAtom);
  const setPreviousZone = useSetAtom(previousNonTerminalZoneAtom);
  const focusZone = useAtomValue(focusZoneAtom);
  const isFocused = focusZone === "panel";
  const focusPulseEnabled = useAtomValue(configAtom).panel_focus_pulse;
  const isPulsing = useFocusPulse(isFocused);
  const showAccent = focusPulseEnabled ? isPulsing : isFocused;
  const borderClass = showAccent ? "border-primary" : "border-border";
  const [pickerOpen, setPickerOpen] = useAtom(filePickerOpenAtom);
  const [annotationsDrawerOpen, setAnnotationsDrawerOpen] = useState(false);

  // Toggle annotations drawer via custom event (from shortcuts registry or PlanPanel)
  useEffect(() => {
    function handleToggle() {
      setAnnotationsDrawerOpen((prev) => !prev);
    }
    document.addEventListener("nergal:toggle-annotations-drawer", handleToggle);
    return () => document.removeEventListener("nergal:toggle-annotations-drawer", handleToggle);
  }, []);

  useEffect(() => {
    if (sessionId) fetchPlanCapability(sessionId);
  }, [sessionId, fetchPlanCapability]);

  // Redirect off the Plans panel when switching to an agent without
  // file-based plans (Codex, Pi). Without this the panel chrome shows
  // "Plans" but the picker collapses to NotApplicable copy.
  useEffect(() => {
    if (activePanelView === "plan" && planCapability?.kind === "NotApplicable") {
      setActivePanelView("file");
    }
  }, [activePanelView, planCapability, setActivePanelView]);

  // Drawer self-focuses via its own callback ref — no parent focus management needed

  // Auto-open drawer when annotations appear
  useEffect(() => {
    if (activeTab?.type === "plan" || activeTab?.type === "spec") {
      const handleAnnotationAdded = () => setAnnotationsDrawerOpen(true);
      document.addEventListener("nergal:annotation-added", handleAnnotationAdded);
      return () => document.removeEventListener("nergal:annotation-added", handleAnnotationAdded);
    }
  }, [activeTab?.type]);
  const tabOpenedSignal = useAtomValue(tabOpenedSignalAtom);

  // Close picker and focus panel when any tab is opened/selected
  useEffect(() => {
    if (tabOpenedSignal > 0) {
      setPickerOpen(false);
      setFocusZone("panel");
      requestAnimationFrame(() => {
        const panel = document.querySelector("[data-focus-zone='panel']") as HTMLElement | null;
        if (panel && !panel.contains(document.activeElement)) panel.focus();
      });
    }
  }, [tabOpenedSignal]);

  // Listen for file picker shortcut + Esc to close
  useEffect(() => {
    function handlePickerToggle() {
      setPickerOpen((prev) => !prev);
    }
    function handleKeyDown(e: KeyboardEvent) {
      if (e.key === "Escape" && pickerOpen) {
        e.preventDefault();
        setPickerOpen(false);
      }
    }
    document.addEventListener("nergal:toggle-file-picker", handlePickerToggle);
    window.addEventListener("keydown", handleKeyDown, true);
    return () => {
      document.removeEventListener("nergal:toggle-file-picker", handlePickerToggle);
      window.removeEventListener("keydown", handleKeyDown, true);
    };
  }, [pickerOpen]);

  function handlePanelFocus() {
    setFocusZone("panel");
    setPreviousZone("panel");
  }

  // Focus must shift before the layout preset collapses the panel, else
  // activeElement orphans to <body> (same constraint as handleToggleRight).
  function closeFinderView() {
    setActivePanelView(null);
    setFocusZone("terminal");
    requestAnimationFrame(() => terminalService.focusActive());
  }

  function handlePanelKeyDown(e: React.KeyboardEvent) {
    if (e.ctrlKey || e.altKey || pickerOpen) return;
    if (!activeTab) return;
    // ClickUp and Agent activity own ↑/↓ (and Agent activity PageUp/PageDown) through a window-level listener in the panel.
    if (activeTab.type === "clickup" || activeTab.type === "agentactivity") return;

    const SCROLL_KEYS = ["ArrowDown", "ArrowUp", "PageDown", "PageUp", "Home", "End"];
    if (!SCROLL_KEYS.includes(e.key)) return;
    // In a text field these keys move the caret.
    if ((e.target as HTMLElement).closest("input, textarea, .cm-editor, [contenteditable='true']")) return;

    // Find the scrollable content area
    const panel = e.currentTarget as HTMLElement;
    const scrollable = panel.querySelector("[data-scrollable], .overflow-y-auto") as HTMLElement | null;
    if (!scrollable || scrollable.scrollHeight <= scrollable.clientHeight) return;

    e.preventDefault();
    const page = scrollable.clientHeight - 40;

    switch (e.key) {
      case "ArrowDown": scrollable.scrollBy(0, 24); break;
      case "ArrowUp": scrollable.scrollBy(0, -24); break;
      case "PageDown": scrollable.scrollBy({ top: page, behavior: "smooth" }); break;
      case "PageUp": scrollable.scrollBy({ top: -page, behavior: "smooth" }); break;
      case "Home": scrollable.scrollTo({ top: 0, behavior: "smooth" }); break;
      case "End": scrollable.scrollTo({ top: scrollable.scrollHeight, behavior: "smooth" }); break;
    }
  }

  if (collapsed) {
    // Render an empty bg-card island so the ResizablePanel slot shows the
    // theme's card surface instead of letting the workspace canvas
    // (--background) bleed through. Without this, light theme leaks a gray
    // vertical strip across the right column.
    return <div className="h-full w-full rounded-lg border-2 border-border bg-card nergal-panel-focus" />;
  }

  const hasPicker = activeTab && PICKER_TYPES.includes(activeTab.type);

  if (activeTab) {
    const showAnnotationsDrawer = activeTab.type === "plan" || activeTab.type === "spec";
    const cardBaseHeight = showAnnotationsDrawer ? "flex-1" : "h-full";
    const card = (
      <div className={`relative flex ${cardBaseHeight} flex-col overflow-hidden rounded-lg border-2 ${borderClass} bg-card nergal-panel-focus`} data-focus-zone="panel" tabIndex={-1} onMouseDown={handlePanelFocus} onKeyDown={handlePanelKeyDown}>
        <div className="flex shrink-0 items-center border-b border-border/50">
          <div className="flex-1 overflow-hidden">
            <TabBar />
          </div>
          {hasPicker && (
            <Tooltip>
              <TooltipTrigger
                render={
                  <button
                    onClick={() => setPickerOpen(!pickerOpen)}
                    className={`flex size-7 shrink-0 items-center justify-center transition-colors ${
                      pickerOpen
                        ? "text-foreground bg-secondary"
                        : "text-muted-foreground hover:bg-secondary hover:text-foreground"
                    }`}
                    aria-label={pickerOpen ? "Close file picker" : "Open file picker"}
                  />
                }
              >
                <FolderOpen size={12} />
              </TooltipTrigger>
              <TooltipContent side="bottom" className="text-[10px]">
                {withHint(pickerOpen ? "Close file picker" : "Open file picker", hint("toggle-file-picker"))}
              </TooltipContent>
            </Tooltip>
          )}
        </div>

        <div className="flex-1 overflow-hidden">
          <DocumentContent tab={activeTab} />
        </div>

        {hasPicker && pickerOpen && (
          activeTab.type === "obsidiannote" ? (
            <VaultPickerOverlay onClose={() => setPickerOpen(false)} />
          ) : (
            <FilePickerOverlay
              type={activeTab.type}
              onClose={() => setPickerOpen(false)}
            />
          )
        )}
      </div>
    );

    if (!showAnnotationsDrawer) return card;

    return (
      <div className="flex h-full flex-col">
        {card}
        <AnnotationsDrawer
          open={annotationsDrawerOpen}
          onToggle={() => setAnnotationsDrawerOpen(!annotationsDrawerOpen)}
        />
      </div>
    );
  }

  if (activePanelView) {
    const hasPanelPicker = PICKER_TYPES.includes(activePanelView);
    return (
      <div className={`relative flex h-full flex-col overflow-hidden rounded-lg border-2 ${borderClass} bg-card nergal-panel-focus`} data-focus-zone="panel" tabIndex={-1} onMouseDown={handlePanelFocus}>
        {tabs.length > 0 ? (
          <div className="flex shrink-0 items-center border-b border-border/50">
            <div className="flex-1 overflow-hidden">
              <TabBar />
            </div>
          </div>
        ) : (
          <div className="flex h-8 shrink-0 items-center px-3 border-b border-border/50">
            <span className="text-[11px] font-medium text-foreground/80">{viewPanelLabel(activePanelView)}</span>
          </div>
        )}
        <div className="flex-1 overflow-hidden">
          {hasPanelPicker ? (
            <div className="flex h-full items-center justify-center px-6">
              {activePanelView === "obsidiannote" ? (
                <VaultNoteFinder onClose={closeFinderView} />
              ) : (
                <NavigablePickerContainer type={activePanelView} />
              )}
            </div>
          ) : (
            <div className="h-full overflow-y-auto">
              <ViewPanelContent view={activePanelView} />
            </div>
          )}
        </div>
      </div>
    );
  }

  return (
    <div className={`flex h-full flex-col rounded-lg border-2 ${borderClass} bg-card nergal-panel-focus`} data-focus-zone="panel" tabIndex={-1} onMouseDown={handlePanelFocus}>
      {tabs.length > 0 && (
        <div className="flex shrink-0 items-center border-b border-border/50">
          <div className="flex-1 overflow-hidden">
            <TabBar />
          </div>
        </div>
      )}
      <div className="flex flex-1 items-center justify-center">
        <span className="text-[11px] text-muted-foreground">No panel open</span>
      </div>
    </div>
  );
}

// ── File picker overlay ──

export function NavigablePickerContainer({ type, className }: { type: TabType; className?: string }) {
  const containerRef = useRef<HTMLDivElement>(null);
  const selectedIdxRef = useRef(0);

  function getItems(): HTMLElement[] {
    if (!containerRef.current) return [];
    return Array.from(containerRef.current.querySelectorAll("[data-nav-item]"));
  }

  useEffect(() => {
    selectedIdxRef.current = 0;
    // Wait for children to render before highlighting + focusing
    const timer = setTimeout(() => {
      const items = getItems();
      if (items[0]) items[0].setAttribute("data-nav-selected", "true");
      focusIfPanelZone(containerRef.current);
    }, 50);
    return () => clearTimeout(timer);
  }, [type]);

  function updateSelection(idx: number) {
    const items = getItems();
    for (const item of items) item.removeAttribute("data-nav-selected");
    if (items[idx]) {
      items[idx].setAttribute("data-nav-selected", "true");
      items[idx].scrollIntoView({ block: "nearest" });
    }
    selectedIdxRef.current = idx;
  }

  // Rows come and go while the list is open: a neighbour takes over from a selected row that left.
  useEffect(() => {
    const container = containerRef.current;
    if (!container) return;
    const observer = new MutationObserver(() => {
      const items = getItems();
      const shown = items.findIndex((item) => item.dataset.navSelected === "true");
      if (shown !== -1) selectedIdxRef.current = shown;
      else if (items.length > 0) updateSelection(Math.min(selectedIdxRef.current, items.length - 1));
    });
    observer.observe(container, { childList: true, subtree: true });
    return () => observer.disconnect();
  }, []);

  function handleKeyDown(e: React.KeyboardEvent) {
    const items = getItems();
    if (items.length === 0) return;
    const shown = items.findIndex((item) => item.dataset.navSelected === "true");
    const idx = shown === -1 ? selectedIdxRef.current : shown;

    if (e.key === "ArrowDown") {
      e.preventDefault();
      updateSelection(Math.min(idx + 1, items.length - 1));
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      updateSelection(Math.max(idx - 1, 0));
    } else if (e.key === "ArrowRight") {
      e.preventDefault();
      const selected = items[idx];
      if (!selected || selected.dataset.navExpanded !== "false") return;
      // Use chevron if present (SpecListView), otherwise click item (FileBrowser dirs)
      const chevron = selected.querySelector("[data-nav-chevron]") as HTMLElement | null;
      if (chevron) {
        chevron.click();
      } else {
        selected.click();
      }
    } else if (e.key === "ArrowLeft") {
      e.preventDefault();
      const selected = items[idx];
      if (!selected || selected.dataset.navExpanded !== "true") return;
      const chevron = selected.querySelector("[data-nav-chevron]") as HTMLElement | null;
      if (chevron) {
        chevron.click();
      } else {
        selected.click();
      }
    } else if (e.key === "Enter") {
      e.preventDefault();
      items[idx]?.click();
    }
  }

  return (
    <div
      ref={containerRef}
      className={`nergal-glow w-full max-w-xs max-h-[70%] overflow-y-auto rounded-lg border-2 border-primary bg-card shadow-lg outline-none ${className ?? ""}`}
      data-nav-container
      tabIndex={-1}
      onKeyDown={handleKeyDown}
    >
      <PickerContent type={type} />
    </div>
  );
}

function FilePickerOverlay({ type, onClose }: { type: TabType; onClose: () => void }) {
  return (
    <>
      <div className="absolute inset-0 z-30 bg-scrim nergal-blur-md" onClick={onClose} />
      <div className="absolute inset-0 z-40 flex items-center justify-center px-6 pointer-events-none">
        <NavigablePickerContainer type={type} className="pointer-events-auto" />
      </div>
    </>
  );
}

/// Skips NavigablePickerContainer: its delayed self-focus would steal focus
/// from the finder's search input.
function VaultPickerOverlay({ onClose }: { onClose: () => void }) {
  return (
    <>
      <div className="absolute inset-0 z-30 bg-scrim nergal-blur-md" onClick={onClose} />
      <div className="absolute inset-0 z-40 flex items-center justify-center px-6 pointer-events-none">
        <VaultNoteFinder onClose={onClose} className="pointer-events-auto" />
      </div>
    </>
  );
}

function PickerContent({ type }: { type: TabType }) {
  switch (type) {
    case "plan":
      return <PlanListView />;
    case "file":
      return <FileBrowser />;
    case "diff":
      return <FileListView />;
    case "spec":
      return <SpecListView />;
    default:
      return null;
  }
}

// ── Helpers ──

function ViewPanelContent({ view }: { view: TabType }) {
  switch (view) {
    case "plan":
      return <PlanListView />;
    case "file":
      return <FileBrowser />;
    case "diff":
      return null;
    case "git":
      return <GitPanelWrapper />;
    case "spec":
      return null;
    case "browser":
      return <BrowserDockSlot />;
    case "clickup":
      return <ClickUpPanel />;
    case "linear":
      return <LinearPanel />;
    case "crosssession":
      return <CrossSessionPanel />;
    case "agentactivity":
      return <AgentActivityPanel />;
    case "artifacts":
      return <ArtifactsPanel />;
    default:
      return null;
  }
}

function DocumentContent({ tab }: { tab: Tab }) {
  switch (tab.type) {
    case "plan":
      return <PlanContentWrapper tabId={tab.id} path={tab.data?.path as string} />;
    case "transcript": {
      const sessionId = tab.data?.sessionId as string | undefined;
      return sessionId ? <TranscriptViewer sessionId={sessionId} /> : null;
    }
    case "diff": {
      const diffPath = tab.data?.path as string | undefined;
      const diffSession = tab.data?.sessionId as string | undefined;
      return diffPath && diffSession
        ? <DiffWithExpand tabId={tab.id} filePath={diffPath} sessionId={diffSession} />
        : <PlaceholderView label="Diff view" />;
    }
    case "spec": {
      const specChange = tab.data?.changeName as string | undefined;
      const specPath = tab.data?.specPath as string | undefined;
      return specChange
        ? <SpecContentWrapper key={tab.id} tabId={tab.id} changeName={specChange} initialSpecPath={specPath} />
        : <PlaceholderView label="Select a change" />;
    }
    case "git":
      return <GitPanelWrapper />;
    case "file": {
      const filePath = tab.data?.path as string | undefined;
      const fileSession = tab.data?.sessionId as string | undefined;
      const gotoLine = tab.data?.line as number | undefined;
      return filePath && fileSession
        ? <FileTabEditor key={tab.id} tabId={tab.id} filePath={filePath} sessionId={fileSession} gotoLine={gotoLine ?? null} />
        : <PlaceholderView label={`File: ${filePath ?? "unknown"}`} />;
    }
    case "browser":
      return <BrowserDockSlot />;
    case "clickup":
      return <ClickUpPanel />;
    case "clickup-task": {
      const taskId = tab.data?.taskId as string | undefined;
      return taskId
        ? <ClickUpTaskTab key={tab.id} taskId={taskId} />
        : <PlaceholderView label="Select a task" />;
    }
    case "linear":
      return <LinearPanel />;
    case "linear-issue": {
      const issueId = tab.data?.issueId as string | undefined;
      return issueId
        ? <LinearIssueTab key={tab.id} issueId={issueId} />
        : <PlaceholderView label="Select an issue" />;
    }
    case "linear-vault-issue": {
      const data = tab.data as Partial<VaultIssueTarget> | undefined;
      return data?.workspaceId && data.projectDir && data.id
        ? <LinearVaultIssueTab key={tab.id} target={{ workspaceId: data.workspaceId, projectDir: data.projectDir, id: data.id }} />
        : <PlaceholderView label="Select an issue" />;
    }
    case "obsidiannote": {
      const notePath = tab.data?.path as string | undefined;
      return notePath
        ? <ObsidianNoteView key={tab.id} tabId={tab.id} path={notePath} />
        : <PlaceholderView label="Select a note" />;
    }
    default:
      return null;
  }
}

/// When the user has the browser tab active in the dock, render the slot
/// that BrowserHost portals BrowserPanel into. When mode === "floating",
/// the iframe lives inside the FloatingPanel chrome; the dock slot shows a
/// placeholder card with a "Return to dock" affordance so the tab is never
/// visually empty.
export function BrowserDockSlot() {
  const mode = useAtomValue(browserModeForSessionAtom);
  const sessionId = useAtomValue(activeSessionIdAtom);
  const setMode = useSetAtom(browserSetModeAction);
  if (mode === "floating") {
    return (
      <div className="flex h-full flex-col items-center justify-center gap-3 bg-background p-6 text-center text-xs text-muted-foreground">
        <p>Browser is in floating mode.</p>
        <button
          type="button"
          onClick={() => sessionId && setMode({ sessionId, mode: "dock" })}
          disabled={!sessionId}
          className="rounded-md border border-border/60 px-3 py-1.5 text-foreground transition hover:bg-secondary/60 disabled:opacity-40"
        >
          Return to dock
        </button>
      </div>
    );
  }
  return <div className="relative h-full w-full" {...{ [DOCK_SLOT_ATTR]: "" }} />;
}

function PlanContentWrapper({ path }: { tabId: string; path: string }) {
  return <PlanPanel path={path} />;
}


function GitPanelWrapper() {
  const sessionId = useAtomValue(activeSessionIdAtom);
  const setZenMode = useSetAtom(openZenModeAtom);
  const files = useAtomValue(activeSessionFilesAtom);
  useEffect(() => {
    function onExpandGit(ev: Event) {
      const detail = (ev as CustomEvent<{ sessionId: string }>).detail;
      if (!sessionId || detail?.sessionId !== sessionId) return;
      const paths = files.map((f) => f.path);
      if (paths.length === 0) return;
      setZenMode({ filePath: paths[0], sessionId, files: paths });
    }
    document.addEventListener("nergal:expand-zen-git", onExpandGit);
    return () => document.removeEventListener("nergal:expand-zen-git", onExpandGit);
  }, [sessionId, files, setZenMode]);
  return sessionId ? <GitPanel sessionId={sessionId} /> : null;
}

function DiffWithExpand({ tabId, filePath, sessionId }: { tabId: string; filePath: string; sessionId: string }) {
  const setZenMode = useSetAtom(openZenModeAtom);
  const setTabPath = useSetAtom(setTabPathAction);
  const files = useAtomValue(activeSessionFilesAtom);
  const filePaths = files.map((f) => f.path);
  useEffect(() => {
    function onExpand(ev: Event) {
      const detail = (ev as CustomEvent<{ filePath: string; sessionId: string }>).detail;
      if (detail?.filePath === filePath && detail?.sessionId === sessionId) {
        setZenMode({ filePath, sessionId, files: filePaths });
      }
    }
    function onExpandGit(ev: Event) {
      const detail = (ev as CustomEvent<{ sessionId: string }>).detail;
      if (detail?.sessionId === sessionId && filePaths.length > 0) {
        setZenMode({ filePath: filePaths[0], sessionId, files: filePaths });
      }
    }
    document.addEventListener("nergal:expand-zen", onExpand);
    document.addEventListener("nergal:expand-zen-git", onExpandGit);
    return () => {
      document.removeEventListener("nergal:expand-zen", onExpand);
      document.removeEventListener("nergal:expand-zen-git", onExpandGit);
    };
  }, [filePath, sessionId, filePaths, setZenMode]);

  const handleNavFile = useCallback((direction: "prev" | "next") => {
    if (filePaths.length === 0) return;
    const idx = filePaths.indexOf(filePath);
    // A file that went back to its committed text leaves the list while its diff is open.
    const from = idx === -1 && direction === "prev" ? 0 : idx;
    const nextIdx = direction === "next"
      ? (from + 1) % filePaths.length
      : (from - 1 + filePaths.length) % filePaths.length;
    const next = filePaths[nextIdx];
    if (next && next !== filePath) setTabPath({ tabId, path: next });
  }, [tabId, filePath, filePaths, setTabPath]);

  return (
    <div className="h-full">
      <DiffView
        filePath={filePath}
        sessionId={sessionId}
        onOpenZen={() => setZenMode({ filePath, sessionId, files: filePaths })}
        onNavFile={filePaths.length > 1 ? handleNavFile : undefined}
      />
    </div>
  );
}

function PlaceholderView({ label }: { label: string }) {
  return (
    <div className="flex h-full items-center justify-center">
      <span className="text-sm text-muted-foreground">{label}</span>
    </div>
  );
}
