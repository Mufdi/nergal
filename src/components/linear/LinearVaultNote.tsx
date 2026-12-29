import { useCallback, useEffect, useRef, useState } from "react";
import { useSetAtom } from "jotai";
import { Compartment, EditorState } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { remeasureOnTextScale } from "@/components/editor/textScaleMeasure";
import { basicSetup } from "codemirror";
import { markdown } from "@codemirror/lang-markdown";
import { syntaxHighlighting } from "@codemirror/language";
import { PanelRight, Pencil } from "lucide-react";
import { currentHighlightStyle, useThemeName, popupTheme } from "@/lib/codemirrorHighlight";
import { invoke } from "@/lib/tauri";
import { ObsidianIcon } from "@/components/icons/ObsidianIcon";
import { MarkdownView } from "@/components/plan/MarkdownView";
import { PriorityIcon } from "@/components/clickup/PriorityIcon";
import { LinearStatusIcon } from "@/components/linear/LinearStatusIcon";
import { SectionCaps, ToolbarAction } from "@/components/linear/LinearTaskView";
import { vaultPriority } from "@/components/linear/VaultIssueRow";
import { Button } from "@/components/ui/button";
import { ProgressBar } from "@/components/ui/ProgressBar";
import { Hint, HintBar } from "@/components/ui/hint-bar";
import { appStore } from "@/stores/jotaiStore";
import { leaderPendingAtom } from "@/stores/leader";
import {
  linearVaultDetailModeAtom,
  linearVaultTabEditingAtom,
  openVaultNoteInObsidianAction,
  refreshLinearVault,
  type VaultNoteView,
} from "@/stores/linear";
import { nextNavKey, scrollTextFirst } from "@/stores/detailNavCursor";
import {
  isNestedPopupTarget,
  resolveVaultDetailKey,
  vaultNavAction,
  vaultSaveErrorMessage,
  type VaultDetailMode,
} from "@/stores/linearVaultDetailKeys";
import type { VaultIssueTarget } from "@/stores/linearVaultTab";

const editorTheme = EditorView.theme({
  "&": { background: "transparent", color: "var(--foreground)", height: "100%" },
  ".cm-scroller": { fontFamily: "var(--font-sans)", fontSize: "calc(13px * var(--panel-text-scale, 1))", lineHeight: "1.55" },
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

function focusTarget(root: HTMLElement | null): HTMLElement | null {
  if (!root) return null;
  return root.matches("[tabindex]") ? root : root.querySelector<HTMLElement>("[tabindex]");
}

function visibleNavKeys(root: HTMLElement | null): string[] {
  if (!root) return [];
  return Array.from(root.querySelectorAll<HTMLElement>("[data-nav-key]"))
    .filter((el) => el.offsetParent !== null)
    .map((el) => el.dataset.navKey ?? "")
    .filter(Boolean);
}

function readOnlyReason(note: VaultNoteView): string {
  if (note.promotedTo) return `promoted to ${note.promotedTo}`;
  if (note.linearStatusType !== "backlog" && note.linearStatusType !== "triage") return "closed issue";
  return "issue is live in Linear";
}

interface UseVaultNoteOptions {
  target: VaultIssueTarget | null;
  variant: "detail" | "tab";
  inScope: (el: HTMLElement | null) => boolean;
  getRoot: () => HTMLElement | null;
  onOpenTab?: (note: VaultNoteView | null) => void;
}

export function useVaultNote({ target, variant, inScope, getRoot, onOpenTab }: UseVaultNoteOptions) {
  const theme = useThemeName();
  const openInObsidian = useSetAtom(openVaultNoteInObsidianAction);

  const [note, setNote] = useState<VaultNoteView | null>(null);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [mode, setModeState] = useState<VaultDetailMode>("view");
  const [saving, setSaving] = useState(false);
  const [saveError, setSaveError] = useState<string | null>(null);
  const [editorFocused, setEditorFocused] = useState(false);
  const [navKey, setNavKey] = useState<string | null>(null);

  const editorHostRef = useRef<HTMLDivElement | null>(null);
  const viewRef = useRef<EditorView | null>(null);
  const savingRef = useRef(false);
  const themeCompartmentRef = useRef(new Compartment());
  const noteRef = useRef<VaultNoteView | null>(null);
  noteRef.current = note;
  const targetRef = useRef(target);
  targetRef.current = target;

  const setMode = useCallback(
    (next: VaultDetailMode) => {
      setModeState(next);
      if (variant === "tab") appStore.set(linearVaultTabEditingAtom, next === "edit");
      else appStore.set(linearVaultDetailModeAtom, next);
    },
    [variant],
  );

  useEffect(() => {
    return () => {
      if (variant === "tab") appStore.set(linearVaultTabEditingAtom, false);
    };
  }, [variant]);

  const targetKey = target ? `${target.workspaceId}\u0000${target.projectDir}\u0000${target.id}` : null;

  const modeRef = useRef(mode);
  modeRef.current = mode;

  // Always a fresh read: the listing carries no body and may be stale.
  useEffect(() => {
    // A new tab must not clear another tab's editing flag, which guards the global save shortcut.
    if (variant === "detail" || modeRef.current !== "view") setMode("view");
    setSaveError(null);
    setLoadError(null);
    setNote(null);
    setNavKey(null);
    const t = targetRef.current;
    if (!t) return;
    let cancelled = false;
    invoke<VaultNoteView>("linear_vault_read_note", {
      workspaceId: t.workspaceId,
      projectDir: t.projectDir,
      id: t.id,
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
  }, [targetKey, setMode]);

  // Dropping edit mode mid-save would discard the text if the save then fails.
  const leaveEdit = useCallback(() => {
    if (savingRef.current) return;
    setMode("view");
    setSaveError(null);
  }, [setMode]);

  const save = useCallback(async () => {
    const view = viewRef.current;
    const current = noteRef.current;
    const t = targetRef.current;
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

  const openNoteInObsidian = useCallback(() => {
    const t = targetRef.current;
    if (t) void openInObsidian(t);
  }, [openInObsidian]);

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
        targetInCard: inScope(el),
        targetInField: isField(el),
        targetInNestedPopup: isNestedPopupTarget(
          el && { closest: (sel: string) => (el.closest(sel) === host ? null : el.closest(sel)) },
        ),
        mode,
        editable: note?.editable ?? false,
        saving,
        inTab: variant === "tab",
      });
      if (action === "none" && mode === "view" && inScope(el) && !isField(el) && !el?.closest("[data-floating-popup]")) {
        if (e.ctrlKey || e.altKey || e.metaKey || e.shiftKey) return;
        if (e.code === "ArrowDown" || e.code === "ArrowUp") {
          const root = getRoot();
          const direction = e.code === "ArrowDown" ? "down" : "up";
          const next = nextNavKey(visibleNavKeys(root), navKey, direction);
          if (next === null) return;
          e.preventDefault();
          e.stopPropagation();
          const nextEl =
            next === navKey ? null : root?.querySelector<HTMLElement>(`[data-nav-key="${CSS.escape(next)}"]`) ?? null;
          const scroller = root?.querySelector<HTMLElement>("[data-scrollable]") ?? null;
          if (!scrollTextFirst(scroller, nextEl, direction)) setNavKey(next);
          return;
        }
        if ((e.code === "Enter" || e.code === "Space") && navKey) {
          e.preventDefault();
          e.stopPropagation();
          const nav = vaultNavAction(navKey, { editable: note?.editable ?? false, inTab: variant === "tab" });
          if (nav === "enter-edit") {
            setSaveError(null);
            setMode("edit");
          } else if (nav === "open-in-obsidian") openNoteInObsidian();
          else if (nav === "open-tab") onOpenTab?.(noteRef.current);
          return;
        }
      }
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
      } else if (action === "open-in-obsidian") {
        e.preventDefault();
        openNoteInObsidian();
      } else if (action === "open-tab") {
        e.preventDefault();
        onOpenTab?.(noteRef.current);
      }
    }
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [target, mode, navKey, note?.editable, saving, variant, inScope, getRoot, leaveEdit, save, setMode, openNoteInObsidian, onOpenTab]);

  useEffect(() => {
    const host = editorHostRef.current;
    if (mode !== "edit" || !host || !noteRef.current) return;
    const view = new EditorView({
      parent: host,
      state: EditorState.create({
        doc: noteRef.current.body,
        extensions: [
          basicSetup,
          popupTheme,
          editorTheme,
          remeasureOnTextScale,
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

  // The editor host unmounting drops focus to <body>, where the card-scoped key handler never sees it.
  const prevModeRef = useRef(mode);
  useEffect(() => {
    const wasEditing = prevModeRef.current === "edit";
    prevModeRef.current = mode;
    if (wasEditing && mode === "view") focusTarget(getRoot())?.focus({ preventScroll: true });
  }, [mode, getRoot]);

  useEffect(() => {
    if (!navKey) return;
    getRoot()
      ?.querySelector<HTMLElement>(`[data-nav-key="${CSS.escape(navKey)}"]`)
      ?.scrollIntoView({ block: "nearest", behavior: "smooth" });
  }, [navKey, getRoot]);

  // WebKitGTK does not focus buttons on click, so refocus the container to resume arrow nav.
  const hasNote = note !== null;
  useEffect(() => {
    const root = getRoot();
    if (!root || !hasNote) return;
    function onClick(e: MouseEvent) {
      const el = e.target as HTMLElement | null;
      const navEl = el?.closest<HTMLElement>("[data-nav-key]");
      if (navEl?.dataset.navKey) setNavKey(navEl.dataset.navKey);
      if (!isField(el)) focusTarget(root)?.focus({ preventScroll: true });
    }
    root.addEventListener("click", onClick);
    return () => root.removeEventListener("click", onClick);
  }, [getRoot, hasNote, targetKey]);

  // Reconfigure instead of rebuilding: a rebuild would reset the doc to the saved body.
  useEffect(() => {
    viewRef.current?.dispatch({
      effects: themeCompartmentRef.current.reconfigure(syntaxHighlighting(currentHighlightStyle())),
    });
  }, [theme]);

  return {
    note,
    loadError,
    mode,
    saving,
    saveError,
    editorFocused,
    navKey,
    setEditorFocused,
    editorHostRef,
    leaveEdit,
    save,
    openNoteInObsidian,
    enterEdit: () => {
      setSaveError(null);
      setMode("edit");
    },
  };
}

export type VaultNoteController = ReturnType<typeof useVaultNote>;

export function VaultObsidianAction({ onClick, navKey }: { onClick: () => void; navKey: string | null }) {
  return (
    <ToolbarAction
      label="Open in Obsidian (O)"
      onClick={onClick}
      navKey="obsidian"
      navSelected={navKey === "obsidian"}
    >
      <ObsidianIcon size={12} />
    </ToolbarAction>
  );
}

export function VaultOpenTabAction({ onClick, navKey }: { onClick: () => void; navKey: string | null }) {
  return (
    <ToolbarAction
      label="Open as tab (T)"
      onClick={onClick}
      navKey="open-tab"
      navSelected={navKey === "open-tab"}
    >
      <PanelRight size={12} />
    </ToolbarAction>
  );
}

export function VaultTitleContent({ id, note }: { id: string; note: VaultNoteView | null }) {
  return (
    <>
      <LinearStatusIcon
        stateType={note?.linearStatusType}
        color={null}
        size={13}
        className="shrink-0"
        title={note?.linearStatus}
      />
      <span className="shrink-0 font-mono text-[10px] tabular-nums text-muted-foreground">{id}</span>
      <span className="truncate text-sm font-medium text-foreground">{note?.title ?? ""}</span>
    </>
  );
}

function PropertiesRail({ note, isTab }: { note: VaultNoteView; isTab: boolean }) {
  const cardClass = isTab
    ? "flex flex-col gap-1.5"
    : "flex flex-col gap-1.5 rounded-lg border border-border/40 bg-secondary/20 px-2.5 py-2";
  const priority = vaultPriority(note.linearPriority);
  return (
    <>
      <div className={cardClass}>
        <SectionCaps label="Properties" />
        <div className="flex flex-col gap-1.5 text-[11px]">
          {note.linearStatus && (
            <div className="flex items-center gap-1.5">
              <LinearStatusIcon stateType={note.linearStatusType} color={null} size={13} className="shrink-0" />
              <span className="text-foreground/80">{note.linearStatus}</span>
            </div>
          )}
          {priority && (
            <div className="flex items-center gap-1.5">
              <PriorityIcon priority={priority} size={13} className="shrink-0" />
              <span className="capitalize text-foreground/80">{note.linearPriority}</span>
            </div>
          )}
          {note.assignee && <span className="truncate text-foreground/80">{note.assignee}</span>}
          {note.estimate != null && (
            <div className="flex items-center gap-1.5 text-foreground/80">
              <span className="flex size-4 shrink-0 items-center justify-center rounded bg-secondary text-[9px] font-semibold tabular-nums">
                {note.estimate}
              </span>
              <span className="text-muted-foreground">points</span>
            </div>
          )}
          {note.milestone && (
            <div className="flex items-center gap-1.5 text-foreground/80">
              <span className="text-muted-foreground">Milestone</span>
              <span className="truncate">{note.milestone}</span>
            </div>
          )}
          {note.promotedTo && (
            <div className="text-foreground/80">{`Promoted to ${note.promotedTo}`}</div>
          )}
          <span className="self-start rounded px-1 font-mono text-[10px] text-muted-foreground/60">{note.id}</span>
        </div>
      </div>

      {note.labels.length > 0 && (
        <div className={cardClass}>
          <SectionCaps label="Labels" />
          <div className="flex flex-wrap gap-1">
            {note.labels.map((label) => (
              <span
                key={label}
                className="rounded-full bg-secondary px-1.5 text-[10px] leading-4 text-secondary-foreground"
              >
                {label}
              </span>
            ))}
          </div>
        </div>
      )}

      {note.project && (
        <div className={cardClass}>
          <SectionCaps label="Project" />
          <div className="flex items-center gap-1.5 text-[11px] text-foreground/80">
            <span className="size-2 shrink-0 rounded-sm bg-primary/40" aria-hidden />
            <span className="truncate">{note.project}</span>
          </div>
        </div>
      )}
    </>
  );
}

function DescriptionHeader({ v, note }: { v: VaultNoteController; note: VaultNoteView }) {
  return (
    <div className="flex items-center justify-between gap-2">
      <SectionCaps label="Description" />
      {note.editable && v.mode === "view" && (
        <ToolbarAction label="Edit body (M)" onClick={v.enterEdit} navKey="edit" navSelected={v.navKey === "edit"}>
          <Pencil size={11} />
        </ToolbarAction>
      )}
    </div>
  );
}

function DescriptionEl({ v, note }: { v: VaultNoteController; note: VaultNoteView }) {
  if (v.mode === "edit") {
    return (
      <div
        ref={v.editorHostRef}
        data-floating-popup={v.editorFocused || undefined}
        onFocus={() => v.setEditorFocused(true)}
        onBlur={(e) => {
          if (!e.currentTarget.contains(e.relatedTarget as Node | null)) v.setEditorFocused(false);
        }}
        className="min-h-[16rem] flex-1 overflow-auto rounded border border-border/40"
      />
    );
  }
  return note.body.trim() ? (
    <div className="-mx-3 -my-2 rounded">
      <MarkdownView content={note.body} gateRemoteImages linearAssets />
    </div>
  ) : (
    <p className="text-xs text-muted-foreground">No description</p>
  );
}

function VaultHints({ v, note }: { v: VaultNoteController; note: VaultNoteView }) {
  return (
    <HintBar className="items-center justify-between">
      {v.mode === "edit" ? (
        <>
          <span className="flex flex-wrap items-center gap-x-3 gap-y-1">
            <Hint keys="ctrl+s">Save</Hint>
            <Hint keys="esc">Cancel</Hint>
          </span>
          <span className="flex items-center gap-1.5">
            <Button variant="ghost" size="xs" onClick={v.leaveEdit} disabled={v.saving}>
              Cancel
            </Button>
            <Button size="xs" onClick={() => void v.save()} disabled={v.saving}>
              {v.saving ? "Saving…" : "Save"}
            </Button>
          </span>
        </>
      ) : (
        <>
          <span className="flex flex-wrap items-center gap-x-3 gap-y-1">
            {note.editable && <Hint keys="m">Edit body</Hint>}
            <Hint keys="o">Open in Obsidian</Hint>
          </span>
          {!note.editable && <span>{`Read-only: ${readOnlyReason(note)}`}</span>}
        </>
      )}
    </HintBar>
  );
}

export function VaultNoteBody({ v, layout }: { v: VaultNoteController; layout: "modal" | "tab" }) {
  const isTab = layout === "tab";
  const { note } = v;

  if (v.loadError) {
    return (
      <div className="flex h-full w-full items-center justify-center px-6 text-center text-xs text-red-400" role="alert">
        {v.loadError}
      </div>
    );
  }
  if (!note) {
    return (
      <div className="flex h-full w-full flex-col items-center justify-center gap-2 px-6">
        <ProgressBar className="max-w-32" />
        <span className="text-xs text-muted-foreground">Loading…</span>
      </div>
    );
  }

  const saveErrorEl = v.saveError && (
    <p
      className="shrink-0 border-t border-destructive/30 bg-destructive/10 px-3 py-1.5 text-[11px] text-destructive"
      role="alert"
    >
      {v.saveError}
    </p>
  );

  if (isTab) {
    return (
      <div className="flex h-full flex-col">
        <div className="min-h-0 flex-1 overflow-y-auto" data-scrollable>
          <div className="mx-auto flex w-full max-w-3xl flex-col gap-3 px-5 py-4">
            <PropertiesRail note={note} isTab />
            <div className="border-t border-border" />
            <DescriptionHeader v={v} note={note} />
            <DescriptionEl v={v} note={note} />
          </div>
        </div>
        {saveErrorEl}
        <VaultHints v={v} note={note} />
      </div>
    );
  }

  return (
    <div className="flex h-full flex-col">
      <div className="flex min-h-0 flex-1">
        <aside className="order-2 flex w-48 shrink-0 flex-col gap-2 overflow-y-auto border-l border-border/40 px-2 py-2">
          <PropertiesRail note={note} isTab={false} />
        </aside>
        <main className="order-1 flex min-w-0 flex-1 flex-col gap-3 overflow-y-auto px-3 py-2" data-scrollable>
          <DescriptionHeader v={v} note={note} />
          <DescriptionEl v={v} note={note} />
        </main>
      </div>
      {saveErrorEl}
      <VaultHints v={v} note={note} />
    </div>
  );
}
