import { useCallback, useEffect, useRef, useState } from "react";
import { useAtom, useAtomValue, useSetAtom } from "jotai";
import { Compartment, EditorState } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { basicSetup } from "codemirror";
import { markdown } from "@codemirror/lang-markdown";
import { syntaxHighlighting } from "@codemirror/language";
import { currentHighlightStyle, useThemeName } from "@/lib/codemirrorHighlight";
import { invoke } from "@/lib/tauri";
import { FloatingPanel } from "@/components/floating/FloatingPanel";
import { MarkdownView } from "@/components/plan/MarkdownView";
import { LinearStatusIcon } from "@/components/linear/LinearStatusIcon";
import { Button } from "@/components/ui/button";
import { ProgressBar } from "@/components/ui/ProgressBar";
import { Hint, HintBar } from "@/components/ui/hint-bar";
import * as terminalService from "@/components/terminal/terminalService";
import { appStore } from "@/stores/jotaiStore";
import { focusZoneAtom } from "@/stores/shortcuts";
import { leaderPendingAtom } from "@/stores/leader";
import { activeSessionIdAtom } from "@/stores/workspace";
import { clampGeometryToViewport, type FloatingGeometry } from "@/stores/scratchpad";
import {
  consumeVaultDetailCloseFocusSuppress,
  linearDetailIssueIdAtom,
  linearVaultDetailAtom,
  linearVaultDetailModeAtom,
  refreshLinearVault,
  type VaultNoteView,
} from "@/stores/linear";
import {
  isNestedPopupTarget,
  resolveVaultDetailKey,
  vaultDetailAfterLinearDetail,
  vaultDetailOnClose,
  vaultSaveErrorMessage,
  type VaultDetailMode,
} from "@/stores/linearVaultDetailKeys";

const PANEL_ID = "linear-vault-detail";
const DEFAULT_GEOMETRY: FloatingGeometry = { x: 220, y: 100, width: 720, height: 600 };
const MIN_WIDTH = 520;
const MIN_HEIGHT = 360;

const editorTheme = EditorView.theme({
  "&": { background: "transparent", color: "var(--foreground)", height: "100%" },
  ".cm-scroller": { fontFamily: "var(--font-sans)", fontSize: "13px", lineHeight: "1.55" },
  ".cm-content": { caretColor: "#f97316", padding: "10px 14px" },
  ".cm-cursor": { borderLeftColor: "#f97316" },
  "&.cm-focused > .cm-scroller > .cm-selectionLayer .cm-selectionBackground": {
    backgroundColor: "rgba(249, 115, 22, 0.55)",
  },
  ".cm-selectionLayer .cm-selectionBackground": {
    backgroundColor: "rgba(249, 115, 22, 0.45)",
  },
  ".cm-content ::selection": {
    backgroundColor: "rgba(249, 115, 22, 0.55)",
    color: "inherit",
  },
  ".cm-activeLine": { backgroundColor: "transparent" },
  ".cm-gutters": { display: "none" },
});

function isField(target: HTMLElement | null): boolean {
  return (
    target?.tagName === "INPUT" ||
    target?.tagName === "TEXTAREA" ||
    !!target?.closest(".cm-editor") ||
    target?.getAttribute("contenteditable") === "true"
  );
}

function readOnlyReason(note: VaultNoteView): string {
  if (note.promotedTo) return `promoted to ${note.promotedTo}`;
  if (note.linearStatusType !== "backlog" && note.linearStatusType !== "triage") return "closed issue";
  return "issue is live in Linear";
}

function PropertyChip({ children, title }: { children: React.ReactNode; title?: string }) {
  return (
    <span
      title={title}
      className="rounded-full bg-secondary px-2 py-0.5 text-[10px] leading-4 text-secondary-foreground"
    >
      {children}
    </span>
  );
}

export function LinearVaultDetail() {
  const [target, setTarget] = useAtom(linearVaultDetailAtom);
  const linearDetailId = useAtomValue(linearDetailIssueIdAtom);
  const activeSessionId = useAtomValue(activeSessionIdAtom);
  const setFocusZone = useSetAtom(focusZoneAtom);
  const theme = useThemeName();

  const [note, setNote] = useState<VaultNoteView | null>(null);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [mode, setModeState] = useState<VaultDetailMode>("view");
  const [saving, setSaving] = useState(false);
  const [saveError, setSaveError] = useState<string | null>(null);
  const [editorFocused, setEditorFocused] = useState(false);
  const [geometry, setGeometry] = useState<FloatingGeometry>(DEFAULT_GEOMETRY);

  const setMode = useCallback((next: VaultDetailMode) => {
    setModeState(next);
    appStore.set(linearVaultDetailModeAtom, next);
  }, []);

  const editorHostRef = useRef<HTMLDivElement | null>(null);
  const viewRef = useRef<EditorView | null>(null);
  const savingRef = useRef(false);
  const themeCompartmentRef = useRef(new Compartment());
  const wasOpenRef = useRef(false);
  const noteRef = useRef<VaultNoteView | null>(null);
  noteRef.current = note;

  useEffect(() => {
    const next = vaultDetailAfterLinearDetail(target, linearDetailId);
    if (next !== target) setTarget(next);
  }, [target, linearDetailId, setTarget]);

  // Always a fresh read: the listing carries no body and may be stale.
  useEffect(() => {
    setMode("view");
    setSaveError(null);
    setLoadError(null);
    setNote(null);
    if (!target) return;
    let cancelled = false;
    invoke<VaultNoteView>("linear_vault_read_note", {
      workspaceId: target.workspaceId,
      projectDir: target.projectDir,
      id: target.id,
    })
      .then((loaded) => {
        if (!cancelled) setNote(loaded);
      })
      .catch((err) => {
        if (!cancelled) setLoadError(vaultSaveErrorMessage(err));
      });
    return () => {
      cancelled = true;
    };
  }, [target, setMode]);

  // Dropping edit mode mid-save would discard the text if the save then fails.
  const leaveEdit = useCallback(() => {
    if (savingRef.current) return;
    setMode("view");
    setSaveError(null);
  }, [setMode]);

  const save = useCallback(async () => {
    const view = viewRef.current;
    const current = noteRef.current;
    const t = appStore.get(linearVaultDetailAtom);
    if (!view || !current || !t || savingRef.current) return;
    savingRef.current = true;
    setSaving(true);
    setSaveError(null);
    try {
      await invoke("linear_vault_write_body", {
        workspaceId: t.workspaceId,
        projectDir: t.projectDir,
        id: t.id,
        body: view.state.doc.toString(),
        expectedHash: current.hash,
      });
      const fresh = await invoke<VaultNoteView>("linear_vault_read_note", {
        workspaceId: t.workspaceId,
        projectDir: t.projectDir,
        id: t.id,
      });
      setNote(fresh);
      setMode("view");
      void refreshLinearVault(appStore, t.workspaceId);
    } catch (err) {
      setSaveError(vaultSaveErrorMessage(err));
    } finally {
      savingRef.current = false;
      setSaving(false);
    }
  }, [setMode]);

  const handleClose = () => {
    if (vaultDetailOnClose(mode) === "leave-edit") leaveEdit();
    else setTarget(null);
  };

  // Capture phase so Ctrl+S is claimed before CodeMirror or any card control
  // sees it. The editor host carries data-floating-popup while focused, so it
  // must not count as a nested popup itself: only its panels (search) do.
  useEffect(() => {
    if (!target) return;
    function onKey(e: KeyboardEvent) {
      const el = e.target as HTMLElement | null;
      const host = editorHostRef.current;
      const action = resolveVaultDetailKey({
        code: e.code,
        mods: { ctrl: e.ctrlKey, alt: e.altKey, meta: e.metaKey, shift: e.shiftKey },
        targetInCard: !!el?.closest(`[data-floating-panel-id='${PANEL_ID}']`),
        targetInField: isField(el),
        targetInNestedPopup: isNestedPopupTarget(
          el && { closest: (sel: string) => (el.closest(sel) === host ? null : el.closest(sel)) },
        ),
        mode,
        editable: note?.editable ?? false,
        saving,
      });
      if (action === "enter-edit") {
        if (appStore.get(leaderPendingAtom)) return;
        e.preventDefault();
        setSaveError(null);
        setMode("edit");
      } else if (action === "save") {
        e.preventDefault();
        e.stopPropagation();
        void save();
      } else if (action === "leave-edit") {
        e.preventDefault();
        e.stopPropagation();
        leaveEdit();
      }
    }
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [target, mode, note?.editable, saving, leaveEdit, save, setMode]);

  useEffect(() => {
    const host = editorHostRef.current;
    if (mode !== "edit" || !host || !noteRef.current) return;
    const view = new EditorView({
      parent: host,
      state: EditorState.create({
        doc: noteRef.current.body,
        extensions: [
          basicSetup,
          editorTheme,
          markdown(),
          themeCompartmentRef.current.of(syntaxHighlighting(currentHighlightStyle())),
          EditorView.lineWrapping,
        ],
      }),
    });
    viewRef.current = view;
    view.focus();
    return () => {
      view.destroy();
      viewRef.current = null;
      setEditorFocused(false);
    };
    // The editor is built only when edit mode starts; depending on the note would
    // rebuild it on every refresh and reset the draft to the saved body.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [mode]);

  // Reconfigure instead of rebuilding: a rebuild would reset the doc to the saved body.
  useEffect(() => {
    viewRef.current?.dispatch({
      effects: themeCompartmentRef.current.reconfigure(syntaxHighlighting(currentHighlightStyle())),
    });
  }, [theme]);

  useEffect(() => {
    if (target !== null) {
      wasOpenRef.current = true;
      return;
    }
    if (consumeVaultDetailCloseFocusSuppress()) {
      wasOpenRef.current = false;
      return;
    }
    if (!wasOpenRef.current) return;
    wasOpenRef.current = false;
    requestAnimationFrame(() => {
      const panel = document.querySelector<HTMLElement>("[data-focus-zone='linear'][tabindex]");
      if (panel) {
        setFocusZone("panel");
        panel.focus({ preventScroll: true });
      } else if (activeSessionId) {
        setFocusZone("terminal");
        terminalService.focusActive();
      }
    });
  }, [target, activeSessionId, setFocusZone]);

  useEffect(() => {
    invoke<{ geometry_json: string; opacity: number } | null>("scratchpad_get_geometry", {
      panelId: PANEL_ID,
    })
      .then((row) => {
        if (!row) return;
        try {
          const saved = clampGeometryToViewport(JSON.parse(row.geometry_json) as FloatingGeometry);
          setGeometry({
            ...saved,
            width: Math.max(saved.width, MIN_WIDTH),
            height: Math.max(saved.height, MIN_HEIGHT),
          });
        } catch {
          setGeometry(DEFAULT_GEOMETRY);
        }
      })
      .catch(() => {});
  }, []);

  function handleGeometryChange(next: FloatingGeometry) {
    setGeometry(next);
    invoke("scratchpad_set_geometry", {
      panelId: PANEL_ID,
      geometryJson: JSON.stringify(next),
      opacity: 1,
    }).catch(() => {});
  }

  return (
    <div data-focus-zone="linear" className="contents">
      <FloatingPanel
        panelId={PANEL_ID}
        open={target !== null}
        onClose={handleClose}
        geometry={geometry}
        onGeometryChange={handleGeometryChange}
        opacity={1}
        zIndex={50}
        minWidth={MIN_WIDTH}
        minHeight={MIN_HEIGHT}
        accent
        autoFocus
        title={
          <>
            <span className="shrink-0 font-mono text-[10px] tabular-nums text-muted-foreground">
              {target?.id}
            </span>
            <span className="truncate">{note?.title ?? ""}</span>
          </>
        }
      >
        <div className="flex h-full flex-col">
          {loadError && (
            <p className="px-3 py-2 text-xs text-destructive" role="alert">
              {loadError}
            </p>
          )}
          {!note && !loadError && (
            <div className="flex h-full w-full flex-col items-center justify-center gap-2 px-6">
              <ProgressBar className="max-w-32" />
              <span className="text-xs text-muted-foreground">Loading…</span>
            </div>
          )}
          {note && (
            <>
              <div className="flex shrink-0 flex-wrap items-center gap-1.5 border-b border-border/50 px-3 py-2">
                {note.linearStatus && (
                  <span className="flex items-center gap-1 text-[11px] text-foreground/80">
                    <LinearStatusIcon
                      stateType={note.linearStatusType}
                      color={null}
                      size={13}
                      className="shrink-0"
                    />
                    {note.linearStatus}
                  </span>
                )}
                {note.linearPriority && <PropertyChip title="Priority">{note.linearPriority}</PropertyChip>}
                {note.milestone && <PropertyChip title="Milestone">{note.milestone}</PropertyChip>}
                {note.estimate != null && (
                  <PropertyChip title="Estimate">{`Estimate ${note.estimate}`}</PropertyChip>
                )}
                {note.labels.map((label) => (
                  <PropertyChip key={label} title="Label">
                    {label}
                  </PropertyChip>
                ))}
                {note.promotedTo && (
                  <PropertyChip title="Promoted">{`Promoted to ${note.promotedTo}`}</PropertyChip>
                )}
              </div>

              {mode === "edit" ? (
                <div
                  ref={editorHostRef}
                  data-floating-popup={editorFocused || undefined}
                  onFocus={() => setEditorFocused(true)}
                  onBlur={(e) => {
                    if (!e.currentTarget.contains(e.relatedTarget as Node | null)) setEditorFocused(false);
                  }}
                  className="min-h-0 flex-1 overflow-auto"
                />
              ) : (
                <div className="min-h-0 flex-1 overflow-y-auto px-3 py-2" data-scrollable>
                  {note.body.trim() ? (
                    <MarkdownView content={note.body} gateRemoteImages linearAssets />
                  ) : (
                    <p className="text-xs text-muted-foreground">No description</p>
                  )}
                </div>
              )}

              {saveError && (
                <p
                  className="shrink-0 border-t border-destructive/30 bg-destructive/10 px-3 py-1.5 text-[11px] text-destructive"
                  role="alert"
                >
                  {saveError}
                </p>
              )}

              <HintBar className="items-center justify-between">
                {mode === "edit" ? (
                  <>
                    <span className="flex flex-wrap items-center gap-x-3 gap-y-1">
                      <Hint keys="ctrl+s">Save</Hint>
                      <Hint keys="esc">Cancel</Hint>
                    </span>
                    <span className="flex items-center gap-1.5">
                      <Button variant="ghost" size="xs" onClick={leaveEdit} disabled={saving}>
                        Cancel
                      </Button>
                      <Button size="xs" onClick={() => void save()} disabled={saving}>
                        {saving ? "Saving…" : "Save"}
                      </Button>
                    </span>
                  </>
                ) : (
                  <>
                    <span className="flex flex-wrap items-center gap-x-3 gap-y-1">
                      {note.editable && <Hint keys="m">Edit body</Hint>}
                      <Hint keys="esc">Close</Hint>
                    </span>
                    {!note.editable && <span>{`Read-only: ${readOnlyReason(note)}`}</span>}
                  </>
                )}
              </HintBar>
            </>
          )}
        </div>
      </FloatingPanel>
    </div>
  );
}
