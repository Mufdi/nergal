import { useState, useEffect, useCallback, useMemo, useRef } from "react";
import { heldPaths, withHeld } from "@/components/spec/heldChange";
import { EditToggle } from "@/components/editor/EditToggle";
import { LivePreviewToggle } from "@/components/editor/LivePreviewToggle";
import { SavedDocView } from "@/components/editor/SavedDocView";
import { diskContent, isPending, loadText } from "@/lib/fileAutosaveRules";
import { TOGGLE_DOC_EDIT_EVENT } from "@/lib/markdownPreview";
import { livePreviewAtom, toggleLivePreview } from "@/stores/livePreview";
import { attachDoc, heldArtifactsAtom, specDocKey, specDocSource, type DocViewState } from "@/stores/savedDocs";
import { focusIfPanelZone } from "@/lib/panelFocus";
import { appStore } from "@/stores/jotaiStore";
import { focusZoneAtom } from "@/stores/shortcuts";
import { ProgressBar } from "@/components/ui/ProgressBar";
import { useAtom, useAtomValue, useSetAtom } from "jotai";
import { invoke } from "@tauri-apps/api/core";
import {
  activeTabsAtom,
  currentSpecArtifactAtom,
  setTabEditingAction,
  setTabSubTabAction,
  specSubTabMapAtom,
} from "@/stores/rightPanel";
import {
  activeAnnotationsAtom,
  addAnnotationAtom,
  annotationModeAtom,
  annotationScopeAtom,
  clearAnnotationsAtom,
  serializeSpecAnnotations,
  specAnnotationMapAtom,
  specCommentDraftMapAtom,
  type AnnotationType,
} from "@/stores/annotations";
import { toastsAtom } from "@/stores/toast";
import { confirm } from "@/lib/confirm";
import { MarkdownView } from "@/components/plan/MarkdownView";
import { AnnotatableMarkdownView } from "@/components/plan/AnnotatableMarkdownView";
import { TranslateButton, TranslationNotice } from "@/components/plan/TranslationControls";
import { useTranslation } from "@/hooks/useTranslation";
import { useObsidianMentionPicker } from "@/hooks/useObsidianMentionPicker";
import { Tooltip, TooltipTrigger, TooltipContent, TooltipProvider } from "@/components/ui/tooltip";
import { FileText, Pencil, CheckSquare, ClipboardList, Wrench, Route, Cog, ArrowLeft, Highlighter, MessageSquare, Trash2 } from "lucide-react";
import { useShortcutHints } from "@/hooks/useShortcutHints";
import { withHint } from "@/lib/shortcutHint";

interface SpecEntry {
  name: string;
  path: string;
}

interface OpenSpecChange {
  name: string;
  status: string;
  created: string;
  tabs: string[];
  specs: SpecEntry[];
}

const ARTIFACT_ICONS: Record<string, typeof FileText> = {
  proposal: FileText,
  design: Pencil,
  tasks: CheckSquare,
  implementation: Wrench,
  plan: Route,
  specs: ClipboardList,
};

function artifactIcon(name: string) {
  return ARTIFACT_ICONS[name] ?? Cog;
}

function artifactLabel(name: string): string {
  return name.charAt(0).toUpperCase() + name.slice(1);
}

function formatDate(dateStr: string): string {
  if (!dateStr) return "";
  const match = dateStr.match(/^(\d{4})-(\d{2})-(\d{2})/);
  if (match) return `${match[3]}-${match[2]}-${match[1]}`;
  return dateStr;
}

const UNSENT_REASON = "Send or clear the annotations to edit.";
const TRANSLATED_REASON = "Show the original to annotate.";
const TOOLBAR_BUTTON =
  "flex size-5 items-center justify-center rounded text-muted-foreground hover:bg-secondary hover:text-foreground transition-colors focus:outline-none focus:ring-1 focus:ring-inset focus:ring-ring";
const UNREAD: DocViewState = { record: null, loadError: null, gone: false };

/// Why the file of the artifact cannot be edited, annotations aside.
function fileReadOnlyReason(changeName: string, status: string, { record, loadError, gone }: DocViewState): string | null {
  // Unsaved text always keeps its editor.
  if (record && isPending(record)) return null;
  if (changeName === "_master") return "Consolidated specs are read-only.";
  if (status !== "active") return "Archived changes are read-only.";
  if (gone) return "This file no longer exists.";
  if (!record) return loadError === null ? null : "This file could not be read.";
  // A save writes one line ending everywhere, which would rewrite lines the user did not edit.
  if (diskContent(loadText(record.disk)) !== record.disk) return "This file mixes line endings. Edit it in another editor.";
  return null;
}

interface SpecPanelProps {
  tabId: string;
  changeName: string;
  sessionId: string;
  initialSpecPath?: string;
  onDirtyChange?: (dirty: boolean) => void;
}

export function SpecPanel({ tabId, changeName, sessionId, initialSpecPath, onDirtyChange }: SpecPanelProps) {
  const { hint } = useShortcutHints();
  const isMaster = changeName === "_master";
  const specSubTabMap = useAtomValue(specSubTabMapAtom);
  const setSpecSubTabMap = useSetAtom(specSubTabMapAtom);
  const singleSpec = initialSpecPath !== undefined;
  const contentRef = useRef<HTMLDivElement>(null);
  const panelTabs = useAtomValue(activeTabsAtom);
  const setTabSubTab = useSetAtom(setTabSubTabAction);
  const [listed, setListed] = useState<OpenSpecChange | null>(null);
  const [listSettled, setListSettled] = useState(false);
  const held = heldPaths(useAtomValue(heldArtifactsAtom), sessionId, changeName);
  // Offered for as long as the panel lives: a save that lands must not take the tab away.
  const [offered, setOffered] = useState<string[]>([]);
  if (held.some((path) => !offered.includes(path))) setOffered([...new Set([...offered, ...held])]);
  const change = useMemo(
    () => (listSettled ? withHeld(listed, changeName, offered) : null),
    [listSettled, listed, changeName, offered],
  );
  const tabKeys = change?.tabs ?? [];
  const chosenTab = singleSpec
    ? (panelTabs.find((t) => t.id === tabId)?.data?.subTab as string | undefined)
    : specSubTabMap[changeName];
  const defaultTab = isMaster || singleSpec ? "specs" : (tabKeys[0] ?? "proposal");
  const activeTab = chosenTab !== undefined && (tabKeys.length === 0 || tabKeys.includes(chosenTab))
    ? chosenTab
    : defaultTab;
  const setActiveTab = useCallback((tab: string) => {
    if (singleSpec) setTabSubTab({ tabId, subTab: tab });
    else setSpecSubTabMap((prev) => ({ ...prev, [changeName]: tab }));
  }, [singleSpec, tabId, changeName, setTabSubTab, setSpecSubTabMap]);
  const [activeSpec, setActiveSpec] = useState<string | null>(initialSpecPath ?? null);

  const setCurrentSpecArtifact = useSetAtom(currentSpecArtifactAtom);

  // Annotation state
  const [annotationMode, setAnnotationMode] = useAtom(annotationModeAtom);
  const [scope, setScope] = useAtom(annotationScopeAtom);
  const annotations = useAtomValue(activeAnnotationsAtom);
  const clearAnnotations = useSetAtom(clearAnnotationsAtom);
  const addAnnotation = useSetAtom(addAnnotationAtom);
  const [specAnnotations, setSpecAnnotationMap] = useAtom(specAnnotationMapAtom);
  const addToast = useSetAtom(toastsAtom);
  const [showGlobalInput, setShowGlobalInput] = useState(false);
  const [commentDrafts, setCommentDrafts] = useAtom(specCommentDraftMapAtom);
  const globalComment = commentDrafts[sessionId]?.[changeName] ?? "";
  const setGlobalComment = (text: string) =>
    setCommentDrafts((prev) => ({ ...prev, [sessionId]: { ...prev[sessionId], [changeName]: text } }));
  const globalInputRef = useRef<HTMLTextAreaElement>(null);

  // Annotation counts per spec_key across the whole change (or master)
  const [fileCounts, setFileCounts] = useState<Record<string, number>>({});

  useEffect(() => {
    onDirtyChange?.(false);
  }, [onDirtyChange]);

  useEffect(() => {
    invoke<OpenSpecChange[]>("list_openspec_changes", { sessionId })
      .then((changes) => setListed(changes.find((c) => c.name === changeName) ?? null))
      .catch(() => setListed(null))
      .finally(() => setListSettled(true));
  }, [changeName, sessionId]);

  // Null until the list confirms the change, so no tab is read from a guess.
  const currentArtifactPath = !change
    ? null
    : activeTab === "specs" ? activeSpec : `${activeTab}.md`;

  const specScopeKey = currentArtifactPath ? `${changeName}/${currentArtifactPath}` : null;
  const isAnnotatingThis =
    annotationMode && scope?.kind === "spec" && scope.specPath === specScopeKey;
  const isEditable = change?.status === "active";

  // Never `activeAnnotationsAtom`: with no scope it answers the annotations of the session's plan.
  const ownAnnotations = specScopeKey ? specAnnotations[specScopeKey]?.length : undefined;

  const docKey = currentArtifactPath ? specDocKey(sessionId, changeName, currentArtifactPath) : null;
  const [doc, setDoc] = useState<{ key: string | null; state: DocViewState }>({ key: null, state: UNREAD });
  const docState = doc.key === docKey ? doc.state : UNREAD;
  const editing = docKey !== null && panelTabs.find((t) => t.id === tabId)?.data?.editing === docKey;
  const setTabEditing = useSetAtom(setTabEditingAction);
  const [switched, setSwitched] = useState(0);
  const live = useAtomValue(livePreviewAtom);
  const fileReason = fileReadOnlyReason(changeName, change?.status ?? "", docState);
  const editReason = editing ? null : (fileReason ?? (ownAnnotations ? UNSENT_REASON : null));
  const closeEditor = useCallback(() => setTabEditing({ tabId, editing: null }), [setTabEditing, tabId]);

  const showingContent = activeTab !== "specs" || activeSpec !== null;
  const docId = specScopeKey ? `spec:${sessionId}:${specScopeKey}` : null;
  const translationView = useTranslation({
    docId,
    // None while the editor shows: an edited text is never translated.
    loaded:
      docId && showingContent && !editing && docState.record && !docState.gone
        ? { docId, text: docState.record.text }
        : null,
    sessionId,
    annotating: isAnnotatingThis,
    fallbackRef: contentRef,
  });
  const { translation } = translationView;
  const translated = !!translation;

  // The scope stays, so the drawer keeps listing this spec's annotations.
  useEffect(() => {
    if (!translated) return;
    setAnnotationMode(false);
    setShowGlobalInput(false);
  }, [translated, setAnnotationMode]);

  function toggleEditing() {
    if (!editing) {
      if (editReason !== null) return void addToast({ message: editReason, type: "info" });
      if (!docState.record) return;
      if (isAnnotatingThis) endAnnotationMode();
    }
    setTabEditing({ tabId, editing: editing ? null : docKey });
    setSwitched((n) => n + 1);
  }

  useEffect(() => {
    if (!docKey) return;
    function onToggle(event: Event) {
      event.preventDefault();
      toggleEditing();
    }
    document.addEventListener(TOGGLE_DOC_EDIT_EVENT, onToggle);
    return () => document.removeEventListener(TOGGLE_DOC_EDIT_EVENT, onToggle);
  });

  // The global-comment textarea only mounts while annotating this spec; pass
  // that condition so the picker's listener re-attaches when it appears.
  const mentionOverlay = useObsidianMentionPicker(
    globalInputRef,
    isAnnotatingThis && showGlobalInput,
  );

  const countPrefix = isMaster ? "" : `${changeName}/`;
  const refreshCounts = useCallback(() => {
    if (isMaster) {
      setFileCounts({});
      return;
    }
    invoke<Array<[string, number]>>("count_spec_annotations_by_prefix", { prefix: countPrefix })
      .then((pairs) => {
        const map: Record<string, number> = {};
        for (const [key, count] of pairs) map[key] = count;
        setFileCounts(map);
      })
      .catch(() => {});
  }, [countPrefix, isMaster]);

  useEffect(() => { refreshCounts(); }, [refreshCounts]);

  // Keep the current file's count in sync with the local annotation list
  useEffect(() => {
    if (!specScopeKey || ownAnnotations === undefined) return;
    setFileCounts((prev) =>
      prev[specScopeKey] === ownAnnotations
        ? prev
        : { ...prev, [specScopeKey]: ownAnnotations },
    );
  }, [ownAnnotations, specScopeKey]);

  const totalAnnotations = Object.values(fileCounts).reduce((a, b) => a + b, 0);

  // Count for a given artifact tab key (proposal/design/tasks/…)
  const countForArtifactTab = (key: string) => fileCounts[`${changeName}/${key}.md`] ?? 0;
  // Aggregate counts for anything under specs/
  const countForSpecsTab = Object.entries(fileCounts)
    .filter(([k]) => k.startsWith(`${changeName}/specs/`))
    .reduce((acc, [, n]) => acc + n, 0);

  useEffect(() => {
    if (currentArtifactPath) {
      setCurrentSpecArtifact({ changeName, artifactPath: currentArtifactPath });
    }
    return () => setCurrentSpecArtifact(null);
  }, [changeName, currentArtifactPath, setCurrentSpecArtifact]);

  // Bind annotation scope to the current spec artifact so the drawer and
  // activeAnnotationsAtom always reflect this spec's annotations.
  useEffect(() => {
    if (!specScopeKey) return;
    setScope({ kind: "spec", specPath: specScopeKey });
    // Load persisted annotations for this spec
    invoke<Array<{
      id: string;
      ann_type: string;
      target: string;
      content: string;
      start_meta: string;
      end_meta: string;
    }>>("get_spec_annotations", { specKey: specScopeKey })
      .then((rows) => {
        const loaded = rows.map((r) => ({
          id: r.id,
          type: r.ann_type as AnnotationType,
          target: r.target,
          content: r.content,
          startMeta: JSON.parse(r.start_meta || "{}"),
          endMeta: JSON.parse(r.end_meta || "{}"),
        }));
        setSpecAnnotationMap((prev) => ({ ...prev, [specScopeKey]: loaded }));
      })
      .catch(console.error);
  }, [specScopeKey, setScope, setSpecAnnotationMap]);

  // Release spec scope + annotation mode on unmount so plan panels don't
  // inherit a stale spec scope or mode flag.
  useEffect(() => {
    return () => {
      setScope(null);
      setAnnotationMode(false);
    };
  }, [setScope, setAnnotationMode]);

  // Reset annotation mode when the artifact changes (user must re-enter per artifact)
  useEffect(() => {
    setAnnotationMode(false);
    setShowGlobalInput(false);
  }, [specScopeKey, setAnnotationMode]);

  useEffect(() => {
    if (showGlobalInput) globalInputRef.current?.focus();
  }, [showGlobalInput]);

  // Listen for global shortcut events — dispatched by stores/shortcuts.ts
  useEffect(() => {
    function handleToggleGlobal() {
      if (isAnnotatingThis) setShowGlobalInput((prev) => !prev);
    }
    function handleClear() {
      if (isAnnotatingThis) handleClearAnnotations();
    }
    function handleRevise() {
      if (isAnnotatingThis && annotations.length > 0) handleSendToAgent();
    }

    document.addEventListener("nergal:toggle-annotation-mode", toggleAnnotationMode);
    document.addEventListener("nergal:toggle-global-comment", handleToggleGlobal);
    document.addEventListener("nergal:clear-annotations", handleClear);
    document.addEventListener("nergal:revise-plan", handleRevise);
    return () => {
      document.removeEventListener("nergal:toggle-annotation-mode", toggleAnnotationMode);
      document.removeEventListener("nergal:toggle-global-comment", handleToggleGlobal);
      document.removeEventListener("nergal:clear-annotations", handleClear);
      document.removeEventListener("nergal:revise-plan", handleRevise);
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [isEditable, editing, specScopeKey, isAnnotatingThis, annotations.length, translated]);

  // Bare-letter verbs scoped to the spec surface (patterns.md §1/§8): while
  // annotating with the panel zone focused, C/R/X act without a modifier and
  // bridge to the same custom events as the header buttons. Entering annotation
  // mode keeps its modifier (Ctrl+Shift+H). X is confirm-gated — a bare letter
  // is easy to hit by accident.
  useEffect(() => {
    if (!isAnnotatingThis) return;
    function onKey(e: KeyboardEvent) {
      if (e.ctrlKey || e.altKey || e.metaKey || e.shiftKey) return;
      if (!["KeyR", "KeyC", "KeyX"].includes(e.code)) return;
      const t = e.target as HTMLElement | null;
      if (
        t?.tagName === "INPUT" || t?.tagName === "TEXTAREA"
        || !!t?.closest(".cm-editor") || t?.getAttribute("contenteditable") === "true"
      ) return;
      // See PlanPanel: gate on the active zone, not DOM ancestry — annotation
      // mode orphans activeElement to <body> and a closest() check wrongly bails.
      if (
        !t?.closest("[data-focus-zone='panel']")
        && appStore.get(focusZoneAtom) !== "panel"
      ) return;
      if (e.code === "KeyC") {
        e.preventDefault();
        document.dispatchEvent(new CustomEvent("nergal:toggle-global-comment"));
      } else if (e.code === "KeyR") {
        if (annotations.length === 0) return;
        e.preventDefault();
        document.dispatchEvent(new CustomEvent("nergal:revise-plan"));
      } else if (e.code === "KeyX") {
        if (annotations.length === 0) return;
        e.preventDefault();
        void confirm({
          kind: "warning",
          destructive: true,
          title: "Clear annotations?",
          body: `Remove all ${annotations.length} annotation${annotations.length === 1 ? "" : "s"} on this spec?`,
          confirmLabel: "Clear",
        }).then((ok) => {
          if (ok) document.dispatchEvent(new CustomEvent("nergal:clear-annotations"));
        });
      }
    }
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [isAnnotatingThis, annotations.length]);

  function endAnnotationMode() {
    setAnnotationMode(false);
    setScope(null);
    setShowGlobalInput(false);
  }

  function toggleAnnotationMode() {
    if (!isEditable || !specScopeKey) return;
    if (translated) return void addToast({ message: TRANSLATED_REASON, type: "info" });
    if (editing) return void addToast({ message: "Return to the reading view to annotate.", type: "info" });
    if (isAnnotatingThis) return endAnnotationMode();
    setScope({ kind: "spec", specPath: specScopeKey });
    setAnnotationMode(true);
  }

  // The box unmounts with the focus in it.
  function closeGlobalInput() {
    setShowGlobalInput(false);
    focusIfPanelZone(contentRef.current);
  }

  function handleGlobalComment() {
    if (showGlobalInput) {
      if (globalComment.trim()) {
        addAnnotation({
          type: "comment",
          target: "[global]",
          content: globalComment.trim(),
          startMeta: { parentTagName: "", parentIndex: 0, textOffset: 0 },
          endMeta: { parentTagName: "", parentIndex: 0, textOffset: 0 },
        });
        setGlobalComment("");
      }
      closeGlobalInput();
    } else {
      setShowGlobalInput(true);
    }
  }

  function handleSendToAgent() {
    if (!specScopeKey || !currentArtifactPath || annotations.length === 0) return;
    const feedback = serializeSpecAnnotations(annotations, {
      changeName,
      artifactPath: currentArtifactPath,
      isMaster,
    });
    invoke<void>("set_pending_annotations", { feedback })
      .then(() => {
        clearAnnotations();
        setAnnotationMode(false);
        setScope(null);
        addToast({
          message: "Feedback queued",
          description: "Will be sent in your next prompt",
          type: "success",
        });
      })
      .catch((err: unknown) =>
        addToast({ message: "Send failed", description: String(err), type: "error" }),
      );
  }

  function handleClearAnnotations() {
    clearAnnotations();
    addToast({ message: "Cleared", description: "All annotations removed", type: "info" });
  }

  // What the focus is on goes away with the shown artifact, which would drop it out of the panel.
  function keepFocus() {
    if (contentRef.current?.contains(document.activeElement)) contentRef.current.focus({ preventScroll: true });
  }

  function handleSpecClick(specPath: string) {
    keepFocus();
    setActiveSpec(specPath);
    setActiveTab("specs");
  }

  function handleBackToSpecs() {
    keepFocus();
    setActiveSpec(null);
  }

  function handleTabSwitch(key: string) {
    keepFocus();
    setActiveTab(key);
    if (key !== "specs" && !singleSpec) setActiveSpec(null);
  }

  const tabs = tabKeys.map((key) => ({ key, label: artifactLabel(key), icon: artifactIcon(key) }));

  const displayName = isMaster ? "Consolidated Specs" : changeName;

  // Keyboard navigation: Backspace to go back, Shift+Left/Right to cycle sub-tabs
  useEffect(() => {
    function handleKeyDown(e: KeyboardEvent) {
      // The annotations drawer deletes with Backspace.
      if (e.defaultPrevented) return;
      const active = document.activeElement;
      if (active?.closest("[data-annotations-drawer]")) return;
      if (active?.tagName === "INPUT" || active?.tagName === "TEXTAREA") return;
      // The body of the artifact is focused after its editor closed by itself, while the user was typing.
      if (active?.closest(".cm-editor") || active?.hasAttribute("data-saved-doc")) return;

      if (e.key === "Backspace" && !e.ctrlKey && !e.altKey && activeTab === "specs" && activeSpec) {
        e.preventDefault();
        handleBackToSpecs();
        return;
      }

      if (e.shiftKey && !e.ctrlKey && !e.altKey && (e.key === "ArrowLeft" || e.key === "ArrowRight")) {
        if (tabs.length <= 1) return;
        e.preventDefault();
        const currentIdx = tabs.findIndex((t) => t.key === activeTab);
        if (currentIdx === -1) return;
        const nextIdx = e.key === "ArrowRight"
          ? (currentIdx + 1) % tabs.length
          : (currentIdx - 1 + tabs.length) % tabs.length;
        handleTabSwitch(tabs[nextIdx].key);
      }
    }
    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, [activeSpec, activeTab, tabs.length]);

  return (
    <TooltipProvider delay={0}>
    <div className="flex h-full flex-col overflow-hidden">
      {/* Change header: metadata (left) + annotation toolbar (right) */}
      <div className="flex shrink-0 flex-wrap items-center gap-2 border-b border-border/50 px-3 py-1">
        <Tooltip>
          <TooltipTrigger
            render={<span className="min-w-0 truncate font-mono text-[11px] font-medium text-foreground/80" />}
          >
            {displayName}
          </TooltipTrigger>
          <TooltipContent side="bottom" className="text-[10px]">{displayName}</TooltipContent>
        </Tooltip>
        {change && !isMaster && (
          <span className={`text-[10px] px-1.5 py-0.5 rounded shrink-0 ${
            change.status === "active"
              ? "bg-green-500/15 text-foreground"
              : "bg-muted text-muted-foreground"
          }`}>
            {change.status}
          </span>
        )}
        {change?.created && (
          <span className="text-[10px] text-muted-foreground shrink-0">{formatDate(change.created)}</span>
        )}

        <div className="ml-auto flex min-w-0 flex-wrap items-center justify-end gap-1.5">
          <TranslateButton view={translationView} />
          {docKey && showingContent && (
            <div className="flex min-w-0 flex-wrap items-center justify-end gap-1.5">
              {editing && <LivePreviewToggle live={live} onToggle={toggleLivePreview} shortcut={false} />}
              <EditToggle editing={editing} readOnlyReason={editReason} onToggle={toggleEditing} />
              {isEditable && totalAnnotations > 0 && (
                <Tooltip>
                  <TooltipTrigger
                    render={
                      <span className="flex h-5 items-center gap-1 rounded bg-secondary/60 px-1.5 text-[10px] text-muted-foreground" />
                    }
                  >
                    <MessageSquare size={10} />
                    <span className="tabular-nums">{totalAnnotations}</span>
                  </TooltipTrigger>
                  <TooltipContent side="bottom" className="text-[10px]">
                    {totalAnnotations} annotation{totalAnnotations !== 1 ? "s" : ""} across this change
                  </TooltipContent>
                </Tooltip>
              )}
              {isEditable && (
                <Tooltip>
                  {/* The wrapper takes the hover: a disabled button gets none. */}
                  <TooltipTrigger render={<span className="flex" />}>
                    <button
                      type="button"
                      onClick={toggleAnnotationMode}
                      disabled={translated}
                      aria-label="Annotate"
                      aria-pressed={isAnnotatingThis}
                      aria-description={translated ? TRANSLATED_REASON : undefined}
                      className={`flex h-5 min-w-5 items-center justify-center gap-1 rounded px-1 text-[10px] transition-colors focus:outline-none focus:ring-1 focus:ring-inset focus:ring-ring disabled:pointer-events-none disabled:opacity-50 ${
                        isAnnotatingThis
                          ? "bg-secondary text-foreground"
                          : "text-muted-foreground hover:bg-secondary hover:text-foreground"
                      }`}
                    >
                      <Highlighter size={12} className={isAnnotatingThis ? "animate-pulse" : ""} />
                      {isAnnotatingThis && (
                        <span className="text-[9px] font-medium uppercase tracking-wider">Annotate</span>
                      )}
                    </button>
                  </TooltipTrigger>
                  <TooltipContent side="bottom" className="text-[10px]">
                    {translated ? TRANSLATED_REASON : withHint("Toggle annotation mode", hint("toggle-annotation-mode"))}
                  </TooltipContent>
                </Tooltip>
              )}

              {isAnnotatingThis && (
                <>
                  <span className="text-[10px] text-muted-foreground tabular-nums">
                    {annotations.length}
                  </span>
                  <Tooltip>
                    <TooltipTrigger
                      render={
                        <button type="button" onClick={handleGlobalComment} aria-label="Global comment" className={TOOLBAR_BUTTON} />
                      }
                    >
                      <MessageSquare size={12} />
                    </TooltipTrigger>
                    <TooltipContent side="bottom" className="text-[10px]">
                      Global comment (C)
                    </TooltipContent>
                  </Tooltip>
                  <Tooltip>
                    <TooltipTrigger
                      render={
                        <button
                          type="button"
                          aria-label="Clear all annotations"
                          onClick={() => {
                            void confirm({
                              kind: "warning",
                              destructive: true,
                              title: "Clear annotations?",
                              body: `Remove all ${annotations.length} annotation${annotations.length === 1 ? "" : "s"} on this spec?`,
                              confirmLabel: "Clear",
                            }).then((ok) => { if (ok) handleClearAnnotations(); });
                          }}
                          className={TOOLBAR_BUTTON}
                        />
                      }
                    >
                      <Trash2 size={12} />
                    </TooltipTrigger>
                    <TooltipContent side="bottom" className="text-[10px]">
                      Clear all (X)
                    </TooltipContent>
                  </Tooltip>
                  <Tooltip>
                    <TooltipTrigger
                      render={
                        <button
                          type="button"
                          onClick={handleSendToAgent}
                          disabled={annotations.length === 0}
                          className={`h-5 rounded px-2 text-[10px] font-medium transition-colors focus:outline-none focus:ring-1 focus:ring-inset focus:ring-ring ${
                            annotations.length > 0
                              ? "bg-primary text-primary-foreground hover:bg-primary/90"
                              : "bg-secondary text-muted-foreground cursor-not-allowed"
                          }`}
                        />
                      }
                    >
                      Send to Agent
                    </TooltipTrigger>
                    <TooltipContent side="bottom" className="text-[10px]">
                      Queue feedback for next prompt (R)
                    </TooltipContent>
                  </Tooltip>
                </>
              )}
            </div>
          )}
        </div>
      </div>

      {/* Artifact tab bar */}
      {tabs.length > 1 && (
        <div className="flex shrink-0 items-center border-b border-border/50">
          <div className="flex flex-1 items-center gap-1 overflow-x-auto scrollbar-none px-2 py-1.5">
            {tabs.map((tab) => {
              const Icon = tab.icon;
              const isActive = activeTab === tab.key;
              const annCount = tab.key === "specs" ? countForSpecsTab : countForArtifactTab(tab.key);
              return (
                <button
                  key={tab.key}
                  onClick={() => handleTabSwitch(tab.key)}
                  className={`flex shrink-0 items-center gap-1.5 rounded-full px-2.5 py-0.5 text-[11px] whitespace-nowrap transition-colors ${
                    isActive
                      ? "bg-secondary text-foreground"
                      : "text-muted-foreground hover:bg-secondary/50 hover:text-foreground/80"
                  }`}
                >
                  <Icon size={11} />
                  {tab.label}
                  {tab.key === "specs" && change && (
                    <span className="text-[10px] text-muted-foreground/60">{change.specs.length}</span>
                  )}
                  {annCount > 0 && (
                    <Tooltip>
                      <TooltipTrigger
                        render={
                          <span className="flex h-3.5 items-center justify-center rounded-full bg-primary/15 px-1 text-[9px] font-medium text-primary tabular-nums" />
                        }
                      >
                        {annCount}
                      </TooltipTrigger>
                      <TooltipContent side="bottom" className="text-[10px]">{`${annCount} annotation${annCount !== 1 ? "s" : ""}`}</TooltipContent>
                    </Tooltip>
                  )}
                </button>
              );
            })}
          </div>
        </div>
      )}

      <TranslationNotice view={translationView} />

      {/* Global comment input */}
      {isAnnotatingThis && showGlobalInput && (
        <div className="border-b border-border/50 p-2">
          <textarea
            ref={globalInputRef}
            value={globalComment}
            onChange={(e) => setGlobalComment(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter" && e.ctrlKey) {
                e.preventDefault();
                handleGlobalComment();
              }
              if (e.key === "Escape") {
                closeGlobalInput();
                setGlobalComment("");
              }
            }}
            placeholder="General comment about this spec... (@@ to cite a vault note)"
            className="mb-1.5 h-14 w-full resize-none rounded border border-border bg-background p-2 text-xs focus:ring-1 focus:ring-ring outline-none"
          />
          {mentionOverlay}
          <div className="flex items-center justify-end gap-1">
            <button
              onClick={() => {
                closeGlobalInput();
                setGlobalComment("");
              }}
              className="rounded px-2 py-0.5 text-[10px] text-muted-foreground hover:text-foreground"
            >
              Cancel
            </button>
            <button
              onClick={handleGlobalComment}
              disabled={!globalComment.trim()}
              className="rounded bg-primary px-2 py-0.5 text-[10px] font-medium text-primary-foreground hover:bg-primary/90 disabled:opacity-50"
            >
              Add (Ctrl+Enter)
            </button>
          </div>
        </div>
      )}

      {/* Content */}
      <div ref={contentRef} tabIndex={-1} className="flex-1 overflow-hidden outline-none">
        {!change && listSettled ? (
          <NotFound />
        ) : change && activeTab === "specs" && !activeSpec ? (
          <div className="h-full overflow-y-auto">
            <SpecsList specs={change.specs} onSelect={handleSpecClick} />
          </div>
        ) : !change || !docKey || !currentArtifactPath ? (
          <Loading />
        ) : (
          <div className="flex h-full flex-col">
            {activeTab === "specs" && activeSpec && (
              <button
                onClick={handleBackToSpecs}
                className="flex shrink-0 items-center gap-1 self-start px-4 pt-2 text-[11px] text-muted-foreground hover:text-foreground transition-colors"
              >
                <ArrowLeft size={12} />
                All specs
              </button>
            )}
            <SavedDocView
              key={docKey}
              docKey={docKey}
              attach={(listener) => attachDoc(specDocSource(sessionId, changeName, currentArtifactPath), listener)}
              editing={editing}
              readOnlyReason={(state) => fileReadOnlyReason(changeName, change.status, state)}
              onEditorRefused={closeEditor}
              switched={switched}
              onState={(state) => setDoc({ key: docKey, state })}
              subject="file"
              goneView={<NotFound />}
              failedView={() => <NotFound />}
              loadingView={<Loading />}
              paused={isAnnotatingThis}
            >
              {(text) =>
                isAnnotatingThis ? (
                  <AnnotatableMarkdownView content={text} annotationsEnabled annotationMode />
                ) : (
                  <MarkdownView content={text} translation={translation} />
                )
              }
            </SavedDocView>
          </div>
        )}
      </div>
    </div>
    </TooltipProvider>
  );
}

function Loading() {
  return (
    <div className="flex h-32 flex-col items-center justify-center gap-2 px-6">
      <ProgressBar className="max-w-32" />
      <span className="text-[11px] text-muted-foreground">Loading...</span>
    </div>
  );
}

function NotFound() {
  return (
    <div className="flex h-32 flex-col items-center justify-center gap-2">
      <span className="text-[11px] text-destructive">File not found</span>
      <span className="text-[10px] text-muted-foreground">This change may have been moved or archived.</span>
    </div>
  );
}

function SpecsList({ specs, onSelect }: { specs: SpecEntry[]; onSelect: (path: string) => void }) {
  const containerRef = useRef<HTMLDivElement>(null);
  const selectedIdxRef = useRef(0);

  useEffect(() => {
    focusIfPanelZone(containerRef.current);
    selectedIdxRef.current = 0;
    requestAnimationFrame(() => {
      const items = containerRef.current?.querySelectorAll("[data-nav-item]");
      if (items?.[0]) items[0].setAttribute("data-nav-selected", "true");
    });
  }, [specs]);

  function getItems(): HTMLElement[] {
    if (!containerRef.current) return [];
    return Array.from(containerRef.current.querySelectorAll("[data-nav-item]"));
  }

  function updateSelection(idx: number) {
    const items = getItems();
    for (const item of items) item.removeAttribute("data-nav-selected");
    if (items[idx]) {
      items[idx].setAttribute("data-nav-selected", "true");
      items[idx].scrollIntoView({ block: "nearest" });
    }
    selectedIdxRef.current = idx;
  }

  function handleKeyDown(e: React.KeyboardEvent) {
    const items = getItems();
    if (items.length === 0) return;
    const idx = selectedIdxRef.current;

    if (e.key === "ArrowDown") {
      e.preventDefault();
      updateSelection(Math.min(idx + 1, items.length - 1));
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      updateSelection(Math.max(idx - 1, 0));
    } else if (e.key === "Enter") {
      e.preventDefault();
      items[idx]?.click();
    }
  }

  if (specs.length === 0) {
    return (
      <div className="flex h-32 items-center justify-center">
        <span className="text-[11px] text-muted-foreground">No capability specs</span>
      </div>
    );
  }

  return (
    <div
      ref={containerRef}
      className="flex flex-col gap-0.5 p-2 outline-none"
      tabIndex={-1}
      onKeyDown={handleKeyDown}
    >
      {specs.map((spec) => (
        <button
          key={spec.path}
          data-nav-item
          onClick={() => onSelect(spec.path)}
          className="flex items-center gap-2 rounded-md px-3 py-2 text-left transition-colors hover:bg-secondary/50"
        >
          <ClipboardList size={13} className="shrink-0 text-muted-foreground" />
          <div className="flex flex-col min-w-0">
            <span className="text-[11px] text-foreground">{spec.name}</span>
            <span className="text-[10px] text-muted-foreground">{spec.path}</span>
          </div>
        </button>
      ))}
    </div>
  );
}
