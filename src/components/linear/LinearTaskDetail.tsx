import { useCallback, useEffect, useRef, useState } from "react";
import { useAtom, useAtomValue, useSetAtom } from "jotai";
import { invoke } from "@/lib/tauri";
import { FloatingPanel } from "@/components/floating/FloatingPanel";
import { TooltipProvider } from "@/components/ui/tooltip";
import * as terminalService from "@/components/terminal/terminalService";
import { focusZoneAtom } from "@/stores/shortcuts";
import { activeSessionIdAtom, activeWorkspaceAtom } from "@/stores/workspace";
import { clampGeometryToViewport, type FloatingGeometry } from "@/stores/scratchpad";
import {
  activeSessionLinearIssueAtom,
  activeSessionLinearPinsAtom,
  consumeLinearDetailCloseFocusSuppress,
  linearClosureOfferAtom,
  linearDetailIssueIdAtom,
  linearVaultDetailAtom,
  linearVaultIssuesAtom,
  openLinearIssueTabAction,
  openVaultIssueTabAction,
  openVaultNoteInObsidianAction,
  reinjectIssueAction,
  requestBindIssueAction,
  requestSendIssueAction,
  spawnWorktreeWithIssueAction,
  suppressLinearDetailCloseFocus,
  togglePinIssueAction,
} from "@/stores/linear";
import { linearVerbZone, resolveLinearTabVerb } from "@/stores/linearTabVerb";
import { linearVerbsBlocked } from "@/stores/linearVaultKey";
import { resolveVaultRowVerb } from "@/stores/linearVaultRow";
import { LINEAR_VERBS } from "@/lib/linearVerbs";
import {
  LinearIssueBody,
  LinearIssueHistoryNav,
  LinearIssueTitleContent,
  LinearVerbToolbar,
  useLinearIssueController,
} from "@/components/linear/LinearTaskView";
import {
  LINEAR_DETAIL_DEFAULT_GEOMETRY,
  LINEAR_DETAIL_GEOMETRY_KEY,
  LINEAR_DETAIL_MIN_HEIGHT,
  LINEAR_DETAIL_MIN_WIDTH,
} from "@/components/linear/linearDetailGeometry";

const DETAIL_PANEL_ID = LINEAR_DETAIL_GEOMETRY_KEY;
const DEFAULT_GEOMETRY = LINEAR_DETAIL_DEFAULT_GEOMETRY;
const MIN_WIDTH = LINEAR_DETAIL_MIN_WIDTH;
const MIN_HEIGHT = LINEAR_DETAIL_MIN_HEIGHT;

export function LinearTaskDetail() {
  const [issueId, setIssueId] = useAtom(linearDetailIssueIdAtom);
  const activeSessionId = useAtomValue(activeSessionIdAtom);
  const setFocusZone = useSetAtom(focusZoneAtom);
  const boundIssueId = useAtomValue(activeSessionLinearIssueAtom);
  const pinnedIssueIds = useAtomValue(activeSessionLinearPinsAtom);
  const requestSend = useSetAtom(requestSendIssueAction);
  const spawnWorktree = useSetAtom(spawnWorktreeWithIssueAction);
  const togglePin = useSetAtom(togglePinIssueAction);
  const requestBind = useSetAtom(requestBindIssueAction);
  const reinject = useSetAtom(reinjectIssueAction);
  const openIssueTab = useSetAtom(openLinearIssueTabAction);
  const [, setClosureOffer] = useAtom(linearClosureOfferAtom);
  const vaultDetailOpen = useAtomValue(linearVaultDetailAtom) !== null;
  const vaultIssues = useAtomValue(linearVaultIssuesAtom);
  const workspaceId = useAtomValue(activeWorkspaceAtom)?.id ?? null;
  const openVaultTab = useSetAtom(openVaultIssueTabAction);
  const openVaultInObsidian = useSetAtom(openVaultNoteInObsidianAction);
  const [geometry, setGeometry] = useState<FloatingGeometry>(DEFAULT_GEOMETRY);
  const wasOpenRef = useRef(false);

  const c = useLinearIssueController({ issueId, setIssueId });

  const controllerRef = useRef(c);
  controllerRef.current = c;
  // The focus can stay on the window frame or its header, outside the content that handles the arrows.
  useEffect(() => {
    if (issueId === null) return;
    function onKey(e: KeyboardEvent) {
      if (!e.code.startsWith("Arrow") || e.ctrlKey || e.altKey || e.metaKey || e.shiftKey) return;
      const target = e.target as HTMLElement | null;
      const card = target?.closest(`[data-floating-panel-id='${DETAIL_PANEL_ID}']`);
      const content = controllerRef.current.contentRef.current;
      if (!card || !content || content.contains(target)) return;
      if (card.querySelector("[data-floating-popup]")) return;
      content.focus({ preventScroll: true });
      controllerRef.current.handleNavKeyDown(e);
    }
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [issueId]);

  const detailIssue = c.issue;
  const convertToTab = useCallback(
    (id: string, fromModal: boolean) => {
      openIssueTab(id, detailIssue?.id === id ? detailIssue : undefined);
      if (!fromModal) return;
      // Without a session the action only toasts and the modal stays open; arming
      // the suppress flag then would swallow the focus restore of the next close.
      if (!activeSessionId) return;
      suppressLinearDetailCloseFocus();
      // The tab only pulls focus into itself while the panel zone is active.
      setFocusZone("panel");
      setIssueId(null);
    },
    [openIssueTab, detailIssue, activeSessionId, setFocusZone, setIssueId],
  );

  // Contextual issue verbs: bare letters scoped to the Linear zone. The open
  // detail issue wins; otherwise the panel's data-nav-selected row (rows expose
  // data-issue-id).
  useEffect(() => {
    const VERB_KEYS = LINEAR_VERBS.map((v) => v.code);
    function onKey(e: KeyboardEvent) {
      if (linearVerbsBlocked({ vaultDetailOpen })) return;
      if (e.ctrlKey || e.altKey || e.metaKey || e.shiftKey) return;
      if (!VERB_KEYS.includes(e.code)) return;
      const target = e.target as HTMLElement | null;
      const inField =
        target?.tagName === "INPUT" ||
        target?.tagName === "TEXTAREA" ||
        !!target?.closest(".cm-editor") ||
        target?.getAttribute("contenteditable") === "true";
      if (inField) return;
      const selectedRow = document.querySelector<HTMLElement>(
        "[data-focus-zone='linear'] [data-nav-selected='true'][data-issue-id]",
      );
      const selectedVaultRow =
        issueId === null
          ? document.querySelector<HTMLElement>(
              "[data-focus-zone='linear'] [data-nav-selected='true'][data-vault-issue-id]",
            )
          : null;
      const zone = linearVerbZone({
        targetInLinear: !!target?.closest("[data-focus-zone='linear']"),
        targetInPanel: !!target?.closest("[data-focus-zone='panel']"),
        hasSelectedRow: !!selectedRow || !!selectedVaultRow,
      });
      if (!zone) return;
      const { inLinearZone, inPanelZone } = zone;
      const vaultVerb = resolveVaultRowVerb({
        code: e.code,
        mods: { ctrl: e.ctrlKey, alt: e.altKey, meta: e.metaKey, shift: e.shiftKey },
        inField,
        zoneActive: inLinearZone,
        selectedVaultId: selectedVaultRow?.dataset.vaultIssueId ?? null,
      });
      if (vaultVerb) {
        const issue = vaultIssues.find((i) => i.id === vaultVerb.id);
        if (!workspaceId || !issue) return;
        e.preventDefault();
        const vaultTarget = { workspaceId, projectDir: issue.projectDir, id: issue.id };
        if (vaultVerb.action === "open-tab") openVaultTab(vaultTarget, issue.title);
        else void openVaultInObsidian(vaultTarget);
        return;
      }
      if (e.code === "KeyO") return;
      if (e.code === "KeyT") {
        const resolved = resolveLinearTabVerb({
          code: e.code,
          mods: { ctrl: e.ctrlKey, alt: e.altKey, meta: e.metaKey, shift: e.shiftKey },
          inField,
          inLinearZone,
          inPanelZone,
          detailIssueId: issueId,
          selectedRowId: selectedRow?.dataset.issueId ?? null,
        });
        if (!resolved) return;
        e.preventDefault();
        convertToTab(resolved.id, resolved.fromModal);
        return;
      }
      const id = issueId ?? selectedRow?.dataset.issueId ?? null;
      if (!id) return;
      if (e.code === "KeyS") {
        e.preventDefault();
        requestSend(id);
      } else if (e.code === "KeyW") {
        e.preventDefault();
        void spawnWorktree(id);
      } else if (e.code === "KeyP") {
        e.preventDefault();
        void togglePin(id);
      } else if (e.code === "KeyB") {
        e.preventDefault();
        void requestBind(id);
      } else if (e.code === "KeyR") {
        // Re-inject only acts on an issue already bound or pinned to this session.
        if (id === boundIssueId || pinnedIssueIds.includes(id)) {
          e.preventDefault();
          void reinject(id);
        }
      } else if (e.code === "KeyC") {
        // Close-out verb (Decision 6 — manual primary path). Requires an active session.
        if (activeSessionId) {
          e.preventDefault();
          setClosureOffer({ issueId: id, sessionId: activeSessionId });
        }
      }
    }
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [vaultDetailOpen, vaultIssues, workspaceId, openVaultTab, openVaultInObsidian, issueId, requestSend, spawnWorktree, togglePin, requestBind, reinject, boundIssueId, pinnedIssueIds, activeSessionId, setClosureOffer, convertToTab]);

  // Restore focus when the modal closes (mirrors ClickUpTaskDetail). Skipped
  // when a worktree spawn closed it — that flow owns focus (the new session's
  // terminal), so stealing it back to the panel would be wrong.
  useEffect(() => {
    if (issueId !== null) {
      wasOpenRef.current = true;
      return;
    }
    if (consumeLinearDetailCloseFocusSuppress()) {
      wasOpenRef.current = false;
      return;
    }
    if (wasOpenRef.current) {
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
    }
    wasOpenRef.current = false;
  }, [issueId, activeSessionId, setFocusZone]);

  const detailOpen = issueId !== null;
  // The vault detail shares this geometry row, so a resize there must show here on the next open.
  useEffect(() => {
    if (!detailOpen) return;
    invoke<{ geometry_json: string; opacity: number } | null>("scratchpad_get_geometry", {
      panelId: DETAIL_PANEL_ID,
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
  }, [detailOpen]);

  // Ctrl+←/→ steps drill-in history (mirrors ClickUpTaskDetail; no collision in shortcuts.ts).
  // Editable fields keep their own word-nav.
  useEffect(() => {
    if (issueId === null) return;
    function onKey(e: KeyboardEvent) {
      if (!e.ctrlKey || e.altKey || e.metaKey || e.shiftKey) return;
      if (e.code !== "ArrowLeft" && e.code !== "ArrowRight") return;
      const t = e.target as HTMLElement | null;
      if (t?.tagName === "TEXTAREA" || t?.tagName === "INPUT") return;
      // A linear-issue tab owns its own history; the window-wide listener would step both.
      if (t?.closest("[data-focus-zone='panel']")) return;
      e.preventDefault();
      c.stepHistory(e.code === "ArrowLeft" ? -1 : 1);
    }
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
    // c.stepHistory is stable across renders (ref-backed); issueId is the real dep.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [issueId]);

  function handleGeometryChange(next: FloatingGeometry) {
    setGeometry(next);
    invoke("scratchpad_set_geometry", {
      panelId: DETAIL_PANEL_ID,
      geometryJson: JSON.stringify(next),
      opacity: 1,
    }).catch(() => {});
  }

  return (
    <div data-focus-zone="linear" data-text-scope="panel" className="contents">
      <FloatingPanel
        panelId={DETAIL_PANEL_ID}
        open={issueId !== null}
        onClose={() => setIssueId(null)}
        geometry={geometry}
        onGeometryChange={handleGeometryChange}
        opacity={1}
        zIndex={50}
        minWidth={MIN_WIDTH}
        minHeight={MIN_HEIGHT}
        accent
        autoFocus
        title={
          <TooltipProvider delay={0}>
            <LinearIssueHistoryNav c={c} />
            <LinearIssueTitleContent c={c} />
          </TooltipProvider>
        }
        toolbar={
          <TooltipProvider delay={0}>
            {issueId && (
              <LinearVerbToolbar
                issueId={issueId}
                onConvertToTab={() => convertToTab(issueId, true)}
              />
            )}
          </TooltipProvider>
        }
      >
        <LinearIssueBody c={c} layout="modal" />
      </FloatingPanel>
    </div>
  );
}
