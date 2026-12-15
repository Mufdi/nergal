import { useEffect } from "react";
import { useAtomValue } from "jotai";
import { shouldYieldToAgent, yieldToAgent } from "@/lib/agentYield";
import { releaseBrowserPageFocus } from "@/lib/browser/releaseFocus";
import { elementOf } from "@/lib/dom";
import { zoneOf } from "@/lib/focusZoneSync";
import {
  resolvedShortcutsAtom,
  keymapOverridesAtom,
  keymapCaptureActiveAtom,
  commandPaletteOpenAtom,
  toggleQuake,
  openShellPane,
  focusZoneAtom,
  togglePalette,
} from "@/stores/shortcuts";
import { parseKeys, isChord } from "@/lib/keymap";
import { isOpenShellPaneKey } from "@/lib/shellPane";
import {
  leaderPendingAtom,
  startLeaderPending,
  enterRawMode,
  flagNonContinuationHint,
  cancelLeaderPending,
  abortLeaderPending,
  resolveContinuation,
  BARE_MODIFIER_CODES,
} from "@/stores/leader";
import { zenModeAtom, prZenAtom } from "@/stores/zenMode";
import { conflictsZenOpenAtom } from "@/stores/conflict";
import { isZenCovering } from "@/lib/zenCover";
import {
  scratchpadOpenAtom,
  scratchpadActiveTabIdAtom,
  closeScratchTab,
  createNewScratchTab,
  cycleScratchTab,
  restoreLastClosedScratchTab,
} from "@/stores/scratchpad";
import { appStore } from "@/stores/jotaiStore";
import { linearVaultDetailAtom, linearVaultDetailModeAtom, linearVaultTabEditingAtom } from "@/stores/linear";
import { vaultDetailOwnsSave } from "@/stores/linearVaultDetailKeys";
import { portsPopoverOpenAtom } from "@/stores/browser";
import { notificationHistoryOpenAtom } from "@/stores/notifications";
import { providerStatusOpenAtom } from "@/stores/statusFeed";
import { configAtom } from "@/stores/config";
import { ctrlEnterOwner, isCtrlEnterChord, SIDEBAR_SELECTED_SESSION_SELECTOR } from "@/lib/sessionOpenIntent";
import { activeSessionIdAtom, paneLayoutAtom } from "@/stores/workspace";
import { focusedShellId } from "@/lib/paneLayout";
import { addAdHocShell, closeActiveQuakeShell } from "@/stores/quake";
import * as terminalService from "@/components/terminal/terminalService";
import { isFindBarEvent } from "@/components/terminal/findBarEvent";

export function useKeyboardShortcuts() {
  const registry = useAtomValue(resolvedShortcutsAtom);
  const overrides = useAtomValue(keymapOverridesAtom);
  const paletteOpen = useAtomValue(commandPaletteOpenAtom);
  const zenState = useAtomValue(zenModeAtom);
  const conflictsZen = useAtomValue(conflictsZenOpenAtom);
  const prZen = useAtomValue(prZenAtom);
  const zenOpen = isZenCovering(zenState, conflictsZen, prZen);

  useEffect(() => {
    function handleKeyDown(e: KeyboardEvent) {
      // While the keymap editor is recording, every global shortcut steps
      // aside so the keystroke reaches only the recorder.
      if (appStore.get(keymapCaptureActiveAtom)) return;

      // Leader pending state machine (design D9 "resolution first"): while
      // pending, the machine owns every keydown — this MUST run before Tab
      // forwarding, the quake overrides, the hardcoded Ctrl+K, and the
      // scratchpad hijack, or those blocks would race the machine (a bare
      // Tab would forward through the Tab block instead of resolving here;
      // raw-mode Ctrl+K would open the palette instead of reaching the PTY;
      // a quake-focused Ctrl+W would close a shell instead of resolving).
      const pending = appStore.get(leaderPendingAtom);
      if (pending) {
        // A dialog opening mid-pending owns its own keyboard space — cancel
        // without preventDefault so the dialog's own handler still sees it.
        if (document.querySelector('[data-slot="dialog-content"]')) {
          cancelLeaderPending();
          return;
        }
        if (pending.mode === "raw") {
          if (BARE_MODIFIER_CODES.has(e.code)) {
            e.preventDefault();
            e.stopPropagation();
            return;
          }
          e.preventDefault();
          e.stopPropagation();
          const rawEl = elementOf(e.target);
          const inQuakeZone = !!rawEl?.closest("[data-focus-zone='quake']") || appStore.get(focusZoneAtom) === "quake";
          const region = inQuakeZone ? "quake" : "center";
          terminalService.sendSpecialKeyToActive(e.code, e.key, { ctrl: e.ctrlKey, shift: e.shiftKey, alt: e.altKey }, region);
          terminalService.focusActive(region, { force: true });
          cancelLeaderPending();
          return;
        }
        // mode === "awaiting": resolve against the effective (override-
        // honored) leader binding and the resolved registry's chord entries.
        const leaderEntry = registry.find((a) => a.id === "leader");
        const leaderParsed = leaderEntry ? parseKeys(leaderEntry.keys) : null;
        if (!leaderParsed) {
          cancelLeaderPending();
          return;
        }
        const chordEntries = registry.filter((a) => isChord(a.keys));
        const resolution = resolveContinuation(e, leaderParsed, chordEntries);
        switch (resolution.kind) {
          case "ignore":
            e.preventDefault();
            e.stopPropagation();
            return;
          case "cancel":
            e.preventDefault();
            e.stopPropagation();
            abortLeaderPending();
            return;
          case "raw":
            e.preventDefault();
            e.stopPropagation();
            enterRawMode();
            return;
          case "hint":
            e.preventDefault();
            e.stopPropagation();
            flagNonContinuationHint();
            return;
          case "continuation":
            e.preventDefault();
            e.stopPropagation();
            cancelLeaderPending();
            resolution.action.handler();
            releaseBrowserPageFocus();
            return;
        }
      }

      // Tab / Shift+Tab routing (single source of truth in capture phase).
      // - Target inside the terminal zone → forward to Claude via the active
      //   PTY directly. We do NOT defer to the textarea's bubble handler
      //   because the bubble route was failing intermittently (focus would
      //   leak / keymap wouldn't fire). Re-focus the textarea on the way
      //   out so the terminal cursor stays visible.
      // - Target in another text input / CodeMirror → native Tab behavior.
      // - Anywhere else → consume silently (no browser focus traversal).
      if (e.code === "Tab" && !e.ctrlKey && !e.altKey) {
        const target = elementOf(e.target);
        if (isFindBarEvent(target)) return;
        const terminalZone = target?.closest("[data-focus-zone='terminal']");
        if (terminalZone) {
          e.preventDefault();
          e.stopPropagation();
          terminalService.sendSpecialKeyToActive("Tab", "Tab", { shift: e.shiftKey });
          terminalService.focusActive();
          return;
        }
        // Quake shells need the same capture-phase route — the bubble path
        // this fix replaced was failing intermittently for center, and the
        // quake textarea has the identical wiring.
        if (target?.closest("[data-focus-zone='quake']")) {
          e.preventDefault();
          e.stopPropagation();
          terminalService.sendSpecialKeyToActive("Tab", "Tab", { shift: e.shiftKey }, "quake");
          terminalService.focusActive("quake");
          return;
        }
        const inTextInput = target?.tagName === "INPUT"
          || target?.tagName === "TEXTAREA"
          || !!target?.closest(".cm-editor")
          || target?.getAttribute("contenteditable") === "true";
        // The worktree gate is a self-contained form (prompt → branch → agent →
        // preset → buttons) — let native Tab traverse its controls instead of
        // consuming the key, so the user can move off the picker triggers.
        const inGate = !!target?.closest("[data-focus-zone='worktree-gate']");
        if (inTextInput || inGate) {
          return;
        }
        e.preventDefault();
        e.stopPropagation();
        return;
      }
      // Quake-focused overrides: Ctrl+W closes the active shell tab (the
      // global binding would soft-close the whole session) and Ctrl+Shift+T
      // opens a new one (terminal-emulator muscle memory; plain Ctrl+T
      // belongs to the shell itself).
      {
        const target = elementOf(e.target);
        if (target?.closest("[data-focus-zone='quake']") && e.ctrlKey && !e.altKey) {
          if (!e.shiftKey && e.code === "KeyW") {
            e.preventDefault();
            e.stopPropagation();
            closeActiveQuakeShell();
            return;
          }
          if (e.shiftKey && e.code === "KeyT") {
            e.preventDefault();
            e.stopPropagation();
            const sid = appStore.get(activeSessionIdAtom);
            if (sid) addAdHocShell(sid);
            return;
          }
        }
      }

      // Ctrl+K toggle
      if (e.ctrlKey && !e.shiftKey && !e.altKey && e.code === "KeyK") {
        e.preventDefault();
        e.stopPropagation();
        togglePalette(appStore);
        return;
      }

      // Scratchpad-focused override: when the panel is open AND focus is
      // inside it, hijack Ctrl+Tab/Ctrl+Shift+Tab/Ctrl+W/Ctrl+Shift+T
      // so they operate on scratchpad tabs instead of session/right-panel
      // tabs. Other shortcuts (Ctrl+B, Ctrl+1..9, Ctrl+S, leader s) keep
      // working as global controls.
      const scratchpadOpen = appStore.get(scratchpadOpenAtom);
      if (scratchpadOpen) {
        const target = elementOf(e.target);
        const inScratchpad = !!target?.closest('[data-floating-panel-id="scratchpad"]');
        if (inScratchpad) {
          if (e.ctrlKey && !e.altKey && e.code === "Tab") {
            e.preventDefault();
            e.stopPropagation();
            cycleScratchTab(e.shiftKey ? -1 : 1);
            return;
          }
          if (e.ctrlKey && !e.shiftKey && !e.altKey && e.code === "KeyW") {
            e.preventDefault();
            e.stopPropagation();
            const activeId = appStore.get(scratchpadActiveTabIdAtom);
            if (activeId) void closeScratchTab(activeId);
            return;
          }
          if (e.ctrlKey && !e.shiftKey && !e.altKey && e.code === "KeyT") {
            e.preventDefault();
            e.stopPropagation();
            void createNewScratchTab();
            return;
          }
          if (e.ctrlKey && e.shiftKey && !e.altKey && e.code === "KeyT") {
            e.preventDefault();
            e.stopPropagation();
            void restoreLastClosedScratchTab();
            return;
          }
        }
      }

      // Browser-panel reserved shortcuts (Ctrl+T/Ctrl+W/Ctrl+Tab/Ctrl+R/F5/
      // Ctrl+Shift+0) are intercepted at the Tauri runtime layer, but ONLY
      // while the embedded <iframe> itself holds focus — see
      // src-tauri/src/browser.rs::RESERVED_SHORTCUTS and the focus-gated
      // register/unregister in BrowserHost.tsx. That bypasses the cross-origin
      // iframe key-trap so they fire while the user is interacting inside the
      // embedded page. Everywhere else (toolbar, host wrapper, panel, terminal)
      // no OS-global is live, so the same chords fall through to the registry
      // loop below and drive session/panel tabs as usual.

      if (paletteOpen) return;

      // Modal-open guard: when any dialog is mounted, the modal owns its
      // keyboard space (Ctrl+1/2/3 for action buttons, Ctrl+Enter to
      // confirm, etc.). Without this, Ctrl+Digit shortcuts pass through
      // to global session-switching even while the user is in the Ship
      // modal. Modals attach their own scoped listeners that handle the
      // keys; we just step out of the way.
      const dialogOpen = !!document.querySelector('[data-slot="dialog-content"]');
      if (dialogOpen) return;

      // The session menu is a modal popup in a portal, outside every focus zone;
      // without this its keys reach zone handlers and global chords underneath.
      const menuEl = elementOf(e.target);
      const menuOwnsKeys =
        menuEl?.closest('[role="menu"]') != null ||
        document.activeElement?.closest('[role="menu"]') != null;
      if (menuOwnsKeys) return;

      // Zen-open guard for alt+arrow: ZenMode's own listener also runs at
      // window capture, but mount order means this hook is registered first
      // and stopImmediatePropagation in Zen can't help. Bail here so the
      // background panels don't flash via focusZone()'s zone-flash class
      // and so alt+↑/↓ doesn't slide hidden session/panel cursors. Esc and
      // every other shortcut still flows normally.
      if (zenOpen && e.altKey && !e.ctrlKey && !e.shiftKey && !e.metaKey && (
        e.code === "ArrowLeft" || e.code === "ArrowRight" ||
        e.code === "ArrowUp" || e.code === "ArrowDown"
      )) {
        return;
      }

      // Let CodeMirror handle Ctrl+S when editor is focused
      const target = elementOf(e.target);
      const inEditor = target?.closest(".cm-editor") != null;
      // Ctrl+Enter is a submit gesture in non-terminal text fields (stash
      // message, commit message, PR comment) — those scoped handlers win.
      const inNonTerminalField =
        ((target?.tagName === "INPUT" || target?.tagName === "TEXTAREA"
          || inEditor || target?.getAttribute("contenteditable") === "true")
          // The worktree gate owns Ctrl+Enter (commit edit) while focused, so
          // the global fullscreen must not also fire from a gate button/row.
          || !!target?.closest("[data-focus-zone='worktree-gate']"))
        && !target?.closest("[data-focus-zone='terminal']");
      const inSidebarZone = !!target?.closest("[data-focus-zone='sidebar']");
      const sidebarSessionSelected =
        document.querySelector(`[data-focus-zone='sidebar'] ${SIDEBAR_SELECTED_SESSION_SELECTOR}`) !== null;

      // Ctrl+} — dual matching because the `}` glyph is layout-dependent:
      // `e.key` covers layouts that type it via AltGr (on Linux AltGr sets
      // neither ctrlKey nor altKey, so real Ctrl is what matches), `e.code`
      // covers US-physical Shift+BracketRight per the event.code convention.
      // `!e.altKey` keeps layouts where AltGr reports as Ctrl+Alt from
      // toggling on a plain `}` keystroke.
      // Skip the dual-match when the user has rebound toggle-quake — its
      // override is a normal combo resolved by the registry loop below.
      if (
        !overrides["toggle-quake"]
        && e.ctrlKey && !e.altKey
        && (e.key === "}" || (e.shiftKey && e.code === "BracketRight"))
      ) {
        e.preventDefault();
        e.stopPropagation();
        toggleQuake();
        return;
      }

      if (!overrides["open-shell-pane"] && isOpenShellPaneKey(e)) {
        e.preventDefault();
        e.stopPropagation();
        openShellPane();
        return;
      }

      for (const action of registry) {
        const parsed = parseKeys(action.keys);
        if (!parsed) continue;
        if (
          e.ctrlKey === parsed.ctrl &&
          e.shiftKey === parsed.shift &&
          e.altKey === parsed.alt &&
          e.code === parsed.code
        ) {
          // Activation (design D9): the leader entry's handler is a no-op —
          // the dispatcher owns starting the pending state. This match sits
          // here deliberately, after the palette/dialog/zen guards above, so
          // the leader can't activate under a dialog or the zen alt+arrow
          // guard.
          if (action.id === "leader") {
            e.preventDefault();
            e.stopPropagation();
            // An open status popover (ports / notifications / provider-status)
            // holds keyboard focus inside itself, so a leader chord would fire
            // against the popover's hovered row (BUG-31). Dismiss it first and
            // consume this press; the next leader press arms the chord cleanly.
            if (
              appStore.get(portsPopoverOpenAtom) ||
              appStore.get(notificationHistoryOpenAtom) ||
              appStore.get(providerStatusOpenAtom)
            ) {
              appStore.set(portsPopoverOpenAtom, false);
              appStore.set(notificationHistoryOpenAtom, false);
              appStore.set(providerStatusOpenAtom, null);
              return;
            }
            startLeaderPending();
            return;
          }
          if (inEditor && action.id === "save-file") return;
          if (
            action.id === "save-file"
            && vaultDetailOwnsSave({
              vaultDetailOpen: appStore.get(linearVaultDetailAtom) !== null,
              mode: appStore.get(linearVaultDetailModeAtom),
            })
          ) return;
          if (action.id === "save-file" && appStore.get(linearVaultTabEditingAtom)) return;
          if (
            action.id === "fullscreen-terminal" &&
            ctrlEnterOwner({ inNonTerminalField, inSidebarZone, sidebarSessionSelected, ctrlEnterPressed: isCtrlEnterChord(e) }) !== "fullscreen"
          ) return;
          // Ship-Enter contextual shortcut: the git panel commit textarea
          // binds the same combo locally (Ship using the textarea message);
          // let its bubble handler win instead of double-firing.
          if (action.id === "ship-session" && target?.closest("[data-git-commit-textarea]")) return;
          // The zone comes from the event target, not focusZoneAtom: the atom
          // can lag DOM focus. Only the terminal's input textarea forwards keys
          // to the PTY, so a key yielded from any other element is lost. The
          // mark keeps the terminal's pass-through table from dropping it.
          const yieldTarget = elementOf(e.target);
          if (shouldYieldToAgent({
            ownership: appStore.get(configAtom).keyboard_ownership ?? "nergal",
            scope: action.scope,
            targetZone: yieldTarget?.tagName === "TEXTAREA" ? zoneOf(yieldTarget) : null,
            closesShellPane: action.id === "close-tab"
              && focusedShellId(appStore.get(paneLayoutAtom)) !== null
              && appStore.get(focusZoneAtom) === "terminal",
          })) {
            yieldToAgent(e);
            return;
          }
          e.preventDefault();
          e.stopPropagation();
          action.handler();
          return;
        }
      }
    }

    window.addEventListener("keydown", handleKeyDown, true);
    return () => window.removeEventListener("keydown", handleKeyDown, true);
  }, [registry, overrides, paletteOpen, zenOpen]);
}
