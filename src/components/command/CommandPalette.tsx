import { paletteEnterAction, paletteInputTakesFocus, paletteKeyAction } from "./paletteKeys";
import { useState, useEffect, useRef } from "react";
import { useAtomValue, useSetAtom } from "jotai";
import { commandPaletteOpenAtom, paletteArmedAtom, resolvedShortcutsAtom, focusZoneAtom, type ShortcutAction } from "@/stores/shortcuts";
import { formatKeyParts, chordContinuation } from "@/lib/keymap";
import * as terminalService from "@/components/terminal/terminalService";
import { activeSessionIdAtom } from "@/stores/workspace";
import { obsidianTemplatesAtom, type ObsidianTemplate } from "@/stores/obsidianTemplates";
import { toastsAtom } from "@/stores/toast";
import { markFeatureUsed } from "@/stores/onboarding";
import { invoke } from "@/lib/tauri";
import { Search } from "lucide-react";

export function CommandPalette() {
  const isOpen = useAtomValue(commandPaletteOpenAtom);
  const setOpen = useSetAtom(commandPaletteOpenAtom);
  const armed = useAtomValue(paletteArmedAtom);
  const setArmed = useSetAtom(paletteArmedAtom);
  const registry = useAtomValue(resolvedShortcutsAtom);
  const templates = useAtomValue(obsidianTemplatesAtom);
  const activeSessionId = useAtomValue(activeSessionIdAtom);
  const setToasts = useSetAtom(toastsAtom);
  const setFocusZone = useSetAtom(focusZoneAtom);
  const [query, setQuery] = useState("");
  const [selectedIndex, setSelectedIndex] = useState(0);
  const inputRef = useRef<HTMLInputElement>(null);
  const listRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (isOpen) {
      setQuery("");
      setSelectedIndex(0);
    } else {
      setArmed(true);
    }
  }, [isOpen]);

  useEffect(() => {
    if (paletteInputTakesFocus(isOpen, armed)) requestAnimationFrame(() => inputRef.current?.focus());
  }, [isOpen, armed]);

  useEffect(() => {
    if (!isOpen) return;

    function handleKeyDown(e: KeyboardEvent) {
      const action = paletteKeyAction(e.key, armed);
      if (action === "ignore") return;
      if (e.key === "Escape") {
        e.preventDefault();
        e.stopPropagation();
        // Dismissing the palette returns focus to the terminal prompt.
        setOpen(false);
        setFocusZone("terminal");
        requestAnimationFrame(() => terminalService.focusActive());
        return;
      }
      if (e.key === "ArrowDown") {
        e.preventDefault();
        setSelectedIndex((prev) => Math.min(prev + 1, orderedActions.length + filteredTemplates.length - 1));
        return;
      }
      if (e.key === "ArrowUp") {
        e.preventDefault();
        setSelectedIndex((prev) => Math.max(prev - 1, 0));
        return;
      }
      if (e.key === "Enter") {
        e.preventDefault();
        paletteEnterAction(armed, () => {
          // selectedIndex tracks the grouped render order, not registry order —
          // index the same flat list the render walks (orderedActions), else the
          // highlighted row and the fired action desync across categories.
          const action = orderedActions[selectedIndex];
          if (action) {
            runAction(action);
            return;
          }
          const template = filteredTemplates[selectedIndex - orderedActions.length];
          if (template) void sendTemplate(template);
        });
        return;
      }
    }

    // The terminal textarea forwards Escape to the PTY from its own listener, so an
    // agent-opened palette has to take it in the capture phase before it gets there.
    if (!armed) {
      window.addEventListener("keydown", handleKeyDown, { capture: true });
      return () => window.removeEventListener("keydown", handleKeyDown, { capture: true });
    }
    document.addEventListener("keydown", handleKeyDown);
    return () => document.removeEventListener("keydown", handleKeyDown);
  }, [isOpen, selectedIndex, query, templates, armed]);

  useEffect(() => {
    if (!isOpen || !listRef.current) return;
    const selected = listRef.current.querySelector("[data-palette-selected]") as HTMLElement | null;
    if (selected) selected.scrollIntoView({ block: "nearest" });
  }, [isOpen, selectedIndex]);

  if (!isOpen) return null;

  const lowerQuery = query.toLowerCase();
  const filtered = registry.filter((action) => {
    if (action.id === "command-palette") return false;
    if (!lowerQuery) return true;
    return (
      action.label.toLowerCase().includes(lowerQuery) ||
      action.keywords.some((k) => k.includes(lowerQuery))
    );
  });

  const CONTEXTUAL_SHORTCUTS = [
    { label: "Scroll Down", keys: "↓" },
    { label: "Scroll Up", keys: "↑" },
    { label: "Scroll Page Down", keys: "PageDown" },
    { label: "Scroll Page Up", keys: "PageUp" },
    { label: "Scroll to Top", keys: "Home" },
    { label: "Scroll to Bottom", keys: "End" },
    { label: "Next Spec Sub-Tab", keys: "Shift+→" },
    { label: "Previous Spec Sub-Tab", keys: "Shift+←" },
    { label: "Back from Spec Delta", keys: "Backspace" },
  ];

  const filteredContextual = lowerQuery
    ? CONTEXTUAL_SHORTCUTS.filter((s) => s.label.toLowerCase().includes(lowerQuery) || s.keys.toLowerCase().includes(lowerQuery))
    : CONTEXTUAL_SHORTCUTS;

  const filteredTemplates = lowerQuery
    ? templates.filter((t) => {
        const haystack = `send template ${t.name} ${t.description ?? ""} ${t.filename}`.toLowerCase();
        return haystack.includes(lowerQuery);
      })
    : templates;

  async function sendTemplate(template: ObsidianTemplate) {
    if (!activeSessionId) {
      setToasts({
        message: "No active session",
        description: "Open a session to send a template.",
        type: "info",
      });
      return;
    }
    setOpen(false);
    try {
      await invoke("write_to_session_pty", {
        sessionId: activeSessionId,
        data: `${template.body}\r`,
      });
      setFocusZone("terminal");
      requestAnimationFrame(() => terminalService.focusActive());
    } catch (err) {
      setToasts({ message: "Template send failed", description: String(err), type: "error" });
    }
  }

  const leaderKeys = registry.find((a) => a.id === "leader")?.keys ?? "ctrl+space";

  const categories = ["navigation", "session", "panel", "action"] as const;
  const grouped = new Map<string, ShortcutAction[]>();
  for (const action of filtered) {
    const list = grouped.get(action.category) ?? [];
    list.push(action);
    grouped.set(action.category, list);
  }

  // Flat list in the exact order the render walks (category groups, in
  // `categories` order). selectedIndex is assigned against this order, so
  // Enter must resolve the action from here — not from registry-order `filtered`.
  const orderedActions = categories.flatMap((cat) => grouped.get(cat) ?? []);

  let flatIndex = 0;

  function runAction(action: ShortcutAction) {
    setOpen(false);
    if (action.handler() !== false) markFeatureUsed(action.id);
  }

  return (
    <div
      data-nergal-overlay=""
      data-command-palette=""
      className="fixed inset-0 z-50 flex justify-center pt-[20vh]"
      onClick={() => {
        setOpen(false);
        setFocusZone("terminal");
        requestAnimationFrame(() => terminalService.focusActive());
      }}
    >
      <div data-nergal-overlay="" className="fixed inset-0 bg-scrim nergal-blur-md" />
      <div
        className="nergal-glow relative z-10 w-full max-w-lg rounded-lg border-2 border-primary bg-card shadow-lg max-h-[70vh] flex flex-col"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="flex items-center gap-2 border-b border-border/50 px-3 py-2">
          <Search className="size-4 text-muted-foreground shrink-0" />
          <input
            ref={inputRef}
            onFocus={() => setArmed(true)}
            type="text"
            value={query}
            onChange={(e) => { setQuery(e.target.value); setSelectedIndex(0); }}
            placeholder="Type a command..."
            className="flex-1 bg-transparent text-sm text-foreground outline-none placeholder:text-muted-foreground/50"
          />
        </div>
        <div ref={listRef} className="flex-1 overflow-y-auto py-1">
          {filtered.length === 0 && (
            <div className="flex items-center justify-center py-6">
              <span className="text-xs text-muted-foreground">No matching commands</span>
            </div>
          )}
          {categories.map((cat) => {
            const actions = grouped.get(cat);
            if (!actions || actions.length === 0) return null;
            return (
              <div key={cat}>
                <div className="px-3 py-1">
                  <span className="text-[10px] font-medium uppercase tracking-wider text-muted-foreground/60">
                    {cat}
                  </span>
                </div>
                {actions.map((action) => {
                  const idx = flatIndex++;
                  const isSelected = idx === selectedIndex;
                  return (
                    <button
                      key={action.id}
                      data-palette-selected={isSelected ? "true" : undefined}
                      onClick={() => runAction(action)}
                      onMouseEnter={() => setSelectedIndex(idx)}
                      className={`flex w-full items-center justify-between px-3 py-1.5 text-left transition-colors ${
                        isSelected ? "bg-secondary text-foreground" : "text-foreground/80 hover:bg-secondary/50"
                      }`}
                    >
                      <span className="text-xs">{action.label}</span>
                      <KeyBadges keys={action.keys} leaderKeys={leaderKeys} />
                    </button>
                  );
                })}
              </div>
            );
          })}
          {filteredTemplates.length > 0 && (
            <div>
              <div className="px-3 py-1">
                <span className="text-[10px] font-medium uppercase tracking-wider text-muted-foreground/60">
                  templates
                </span>
              </div>
              {filteredTemplates.map((t) => {
                const idx = flatIndex++;
                const isSelected = idx === selectedIndex;
                return (
                  <button
                    key={t.filename}
                    type="button"
                    data-palette-selected={isSelected ? "true" : undefined}
                    onClick={() => sendTemplate(t)}
                    onMouseEnter={() => setSelectedIndex(idx)}
                    className={`flex w-full items-start justify-between gap-3 px-3 py-1.5 text-left transition-colors ${
                      isSelected ? "bg-secondary text-foreground" : "text-foreground/80 hover:bg-secondary/50"
                    }`}
                  >
                    <span className="flex flex-col gap-0.5">
                      <span className="text-xs">Send template: {t.name}</span>
                      {t.description && (
                        <span className="text-[10px] text-muted-foreground">{t.description}</span>
                      )}
                    </span>
                    <span className="shrink-0 self-center">
                      <KeyBadges keys="Enter" />
                    </span>
                  </button>
                );
              })}
            </div>
          )}
          {filteredContextual.length > 0 && (
            <div>
              <div className="px-3 py-1">
                <span className="text-[10px] font-medium uppercase tracking-wider text-muted-foreground/60">
                  contextual
                </span>
              </div>
              {filteredContextual.map((s) => (
                <div
                  key={s.label}
                  className="flex w-full items-center justify-between px-3 py-1.5 text-muted-foreground"
                >
                  <span className="text-xs">{s.label}</span>
                  <span className="flex items-center gap-0.5">
                    {s.keys.split("+").map((k) => (
                      <kbd key={k} className="rounded bg-secondary px-1.5 py-0.5 text-[10px] font-mono text-muted-foreground">
                        {k}
                      </kbd>
                    ))}
                  </span>
                </div>
              ))}
            </div>
          )}
        </div>
      </div>
    </div>
  );
}

function KeyBadges({ keys, leaderKeys }: { keys: string; leaderKeys?: string }) {
  // Palette-only entries (keys: "") render no badge at all — the row stays
  // selectable/executable (spec: Palette-only registry entries).
  if (keys === "") return null;

  const continuation = chordContinuation(keys);
  // Chord bindings render as the leader combo chips followed by the
  // continuation chip, resolving the leader part from the resolved registry
  // so an override shows correctly (design D9).
  const parts = continuation !== null
    ? [...formatKeyParts(leaderKeys ?? "ctrl+space"), ...formatKeyParts(continuation)]
    : formatKeyParts(keys);

  return (
    <div className="flex items-center gap-0.5">
      {parts.map((part, i) => (
        <kbd
          key={i}
          className="inline-flex h-5 min-w-5 items-center justify-center rounded bg-background/80 px-1 text-[10px] font-medium text-muted-foreground border border-border/50"
        >
          {part}
        </kbd>
      ))}
    </div>
  );
}
