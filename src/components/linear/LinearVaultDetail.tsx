import { useCallback, useEffect, useRef, useState } from "react";
import { useAtom, useAtomValue, useSetAtom } from "jotai";
import { invoke } from "@/lib/tauri";
import { FloatingPanel } from "@/components/floating/FloatingPanel";
import { TooltipProvider } from "@/components/ui/tooltip";
import * as terminalService from "@/components/terminal/terminalService";
import {
  VaultNoteBody,
  VaultObsidianAction,
  VaultOpenTabAction,
  VaultTitleContent,
  useVaultNote,
} from "@/components/linear/LinearVaultNote";
import { focusZoneAtom } from "@/stores/shortcuts";
import { activeSessionIdAtom } from "@/stores/workspace";
import { clampGeometryToViewport, type FloatingGeometry } from "@/stores/scratchpad";
import {
  consumeVaultDetailCloseFocusSuppress,
  linearDetailIssueIdAtom,
  linearVaultDetailAtom,
  openVaultIssueTabAction,
  suppressVaultDetailCloseFocus,
  type VaultNoteView,
} from "@/stores/linear";
import { vaultDetailAfterLinearDetail, vaultDetailOnClose } from "@/stores/linearVaultDetailKeys";
import {
  LINEAR_DETAIL_DEFAULT_GEOMETRY,
  LINEAR_DETAIL_GEOMETRY_KEY,
  LINEAR_DETAIL_MIN_HEIGHT,
  LINEAR_DETAIL_MIN_WIDTH,
} from "@/components/linear/linearDetailGeometry";

const PANEL_ID = "linear-vault-detail";
const DEFAULT_GEOMETRY = LINEAR_DETAIL_DEFAULT_GEOMETRY;
const MIN_WIDTH = LINEAR_DETAIL_MIN_WIDTH;
const MIN_HEIGHT = LINEAR_DETAIL_MIN_HEIGHT;

const inCard = (el: HTMLElement | null) => !!el?.closest(`[data-floating-panel-id='${PANEL_ID}']`);

const getRoot = () => document.querySelector<HTMLElement>(`[data-floating-panel-id='${PANEL_ID}']`);

export function LinearVaultDetail() {
  const [target, setTarget] = useAtom(linearVaultDetailAtom);
  const linearDetailId = useAtomValue(linearDetailIssueIdAtom);
  const activeSessionId = useAtomValue(activeSessionIdAtom);
  const setFocusZone = useSetAtom(focusZoneAtom);
  const openVaultTab = useSetAtom(openVaultIssueTabAction);
  const [geometry, setGeometry] = useState<FloatingGeometry>(DEFAULT_GEOMETRY);
  const wasOpenRef = useRef(false);
  const targetRef = useRef(target);
  targetRef.current = target;

  useEffect(() => {
    const next = vaultDetailAfterLinearDetail(target, linearDetailId);
    if (next !== target) setTarget(next);
  }, [target, linearDetailId, setTarget]);

  const convertToTab = useCallback(
    (note: VaultNoteView | null) => {
      const t = targetRef.current;
      if (!t) return;
      if (!openVaultTab(t, note?.title ?? "")) return;
      suppressVaultDetailCloseFocus();
      setFocusZone("panel");
      setTarget(null);
    },
    [openVaultTab, setFocusZone, setTarget],
  );

  const v = useVaultNote({ target, variant: "detail", inScope: inCard, getRoot, onOpenTab: convertToTab });

  const handleClose = () => {
    if (vaultDetailOnClose(v.mode) === "leave-edit") v.leaveEdit();
    else setTarget(null);
  };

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

  const open = target !== null;
  // Same geometry row as the Linear detail so both cards open at one size; the DOM panel id stays distinct.
  useEffect(() => {
    if (!open) return;
    invoke<{ geometry_json: string; opacity: number } | null>("scratchpad_get_geometry", {
      panelId: LINEAR_DETAIL_GEOMETRY_KEY,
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
  }, [open]);

  function handleGeometryChange(next: FloatingGeometry) {
    setGeometry(next);
    invoke("scratchpad_set_geometry", {
      panelId: LINEAR_DETAIL_GEOMETRY_KEY,
      geometryJson: JSON.stringify(next),
      opacity: 1,
    }).catch(() => {});
  }

  return (
    <div data-focus-zone="linear" data-text-scope="panel" className="contents">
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
          <TooltipProvider delay={0}>
            {target && <VaultTitleContent id={target.id} note={v.note} />}
          </TooltipProvider>
        }
        toolbar={
          <TooltipProvider delay={0}>
            {target && (
              <>
                <VaultOpenTabAction onClick={() => convertToTab(v.note)} navKey={v.navKey} />
                <VaultObsidianAction onClick={v.openNoteInObsidian} navKey={v.navKey} />
              </>
            )}
          </TooltipProvider>
        }
      >
        <TooltipProvider delay={0}>
          <VaultNoteBody v={v} layout="modal" />
        </TooltipProvider>
      </FloatingPanel>
    </div>
  );
}
