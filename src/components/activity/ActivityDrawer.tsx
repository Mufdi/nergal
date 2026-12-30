import { useState, useRef, useEffect, useLayoutEffect, useCallback } from "react";
import { useAtomValue, useSetAtom } from "jotai";
import { activeActivityAtom, activityDrawerOpenAtom, clearActivityAtom } from "@/stores/activity";
import { openTabAction, expandRightPanelAtom } from "@/stores/rightPanel";
import { activeSessionIdAtom } from "@/stores/workspace";
import type { ActivityEntry } from "@/lib/types";
import * as terminalService from "@/components/terminal/terminalService";
import { formatTokens } from "@/lib/agentTelemetry";
import { PulseDots } from "@/components/ui/PulseDots";
import {
  Tooltip,
  TooltipTrigger,
  TooltipContent,
  TooltipProvider,
} from "@/components/ui/tooltip";
import { Hint, HintBar } from "@/components/ui/hint-bar";
import { useFocusPulse } from "@/hooks/useFocusPulse";
import { configAtom } from "@/stores/config";
import { focusZoneAtom } from "@/stores/shortcuts";
import { X, Zap, ChevronDown, ChevronRight, Search, Trash2 } from "lucide-react";
import { rowKeyAction } from "./rowKeyAction";
import { TasksMiniPanel, keepFocusInDrawer } from "./TasksMiniPanel";
import { activeSessionTasksAtom, clearCompletedTasksAtom, removeTaskAtom } from "@/stores/tasks";

const TYPE_COLORS: Record<ActivityEntry["type"], string> = {
  tool_use: "bg-blue-500",
  session: "bg-orange-500",
  task: "bg-green-500",
  plan: "bg-primary",
  error: "bg-destructive",
  file_modified: "bg-yellow-500",
  subagent: "bg-sky-400",
};

/// Filter chips, important types first.
const TYPE_ORDER: ActivityEntry["type"][] = [
  "tool_use",
  "file_modified",
  "task",
  "subagent",
  "error",
  "plan",
  "session",
];

function formatTime(ts: number): string {
  const d = new Date(ts);
  return d.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit", second: "2-digit" });
}

function formatDuration(ms: number): string {
  if (ms < 1000) return `${ms}ms`;
  if (ms < 60000) return `${(ms / 1000).toFixed(1)}s`;
  return `${Math.floor(ms / 60000)}m${Math.round((ms % 60000) / 1000)}s`;
}

function basename(p: string): string {
  const seg = p.split("/").filter(Boolean);
  return seg[seg.length - 1] ?? p;
}

type Row =
  | { kind: "single"; entry: ActivityEntry }
  | { kind: "group"; key: string; file: string; entries: ActivityEntry[]; totalMs: number };

/// Collapse consecutive tool calls on the same file into one chain group
/// (Read→Edit→Read of file X), leaving everything else as single rows.
function buildRows(list: ActivityEntry[]): Row[] {
  const rows: Row[] = [];
  let i = 0;
  while (i < list.length) {
    const e = list[i];
    const file = e.type === "tool_use" ? e.files?.[0] : undefined;
    if (file) {
      let j = i + 1;
      while (j < list.length && list[j].type === "tool_use" && list[j].files?.[0] === file) j++;
      if (j - i >= 2) {
        const entries = list.slice(i, j);
        const totalMs = entries.reduce((s, x) => s + (x.durationMs ?? 0), 0);
        rows.push({ kind: "group", key: entries[0].id, file, entries, totalMs });
        i = j;
        continue;
      }
    }
    rows.push({ kind: "single", entry: e });
    i++;
  }
  return rows;
}

function rowsIn(root: HTMLElement, list: "events" | "tasks"): HTMLElement[] {
  return Array.from(root.querySelectorAll<HTMLElement>(`[data-nav-list='${list}'] [data-nav-item]`));
}

export function ActivityDrawer() {
  const entries = useAtomValue(activeActivityAtom);
  const isOpen = useAtomValue(activityDrawerOpenAtom);
  const setOpen = useSetAtom(activityDrawerOpenAtom);
  const clearActivity = useSetAtom(clearActivityAtom);
  const openTab = useSetAtom(openTabAction);
  const setExpand = useSetAtom(expandRightPanelAtom);
  const sessionId = useAtomValue(activeSessionIdAtom);
  const [expandedIds, setExpandedIds] = useState<Set<string>>(new Set());
  const [expandedGroups, setExpandedGroups] = useState<Set<string>>(new Set());
  const [query, setQuery] = useState("");
  const [activeTypes, setActiveTypes] = useState<Set<ActivityEntry["type"]>>(new Set());
  const rootRef = useRef<HTMLDivElement>(null);
  const wasOpenRef = useRef(false);
  const tasks = useAtomValue(activeSessionTasksAtom);
  const clearCompleted = useSetAtom(clearCompletedTasksAtom);
  const removeTask = useSetAtom(removeTaskAtom);
  const cursorTaskRef = useRef<string | null>(null);
  const tasksBeforeRef = useRef(tasks);
  const [cursorInTasks, setCursorInTasks] = useState(false);
  const focusZone = useAtomValue(focusZoneAtom);
  const setFocusZone = useSetAtom(focusZoneAtom);
  const focusPulseEnabled = useAtomValue(configAtom).panel_focus_pulse;
  const isFocused = focusZone === "activity";
  const pulsing = useFocusPulse(isFocused);
  const showAccent = focusPulseEnabled ? pulsing : isFocused;

  const moveCursor = useCallback((next: HTMLElement | undefined, scroll = true) => {
    for (const it of rootRef.current?.querySelectorAll("[data-nav-selected]") ?? []) {
      it.removeAttribute("data-nav-selected");
    }
    next?.setAttribute("data-nav-selected", "true");
    if (scroll) next?.scrollIntoView({ block: "nearest" });
    cursorTaskRef.current = next?.dataset.taskId ?? null;
    setCursorInTasks(cursorTaskRef.current !== null);
  }, []);

  // A task can also go by a click, the leader chord or the agent, so the cursor follows the list
  // and not the key that emptied its row.
  useLayoutEffect(() => {
    const before = tasksBeforeRef.current;
    tasksBeforeRef.current = tasks;
    const root = rootRef.current;
    const id = cursorTaskRef.current;
    if (!root || !id || tasks.some((t) => t.id === id)) return;
    const alive = new Set(tasks.map((t) => t.id));
    const at = before.findIndex((t) => t.id === id);
    const next =
      before.slice(at + 1).find((t) => alive.has(t.id)) ??
      before.slice(0, Math.max(at, 0)).reverse().find((t) => alive.has(t.id));
    const row = rowsIn(root, "tasks").find((r) => r.dataset.taskId === next?.id);
    moveCursor(row ?? rowsIn(root, "events")[0]);
  }, [tasks, moveCursor]);

  // Return focus to the terminal when the drawer closes so the keyboard flow
  // isn't orphaned on <body> (canonical close-focus pattern).
  useEffect(() => {
    if (isOpen) {
      wasOpenRef.current = true;
      return;
    }
    if (wasOpenRef.current) {
      wasOpenRef.current = false;
      setFocusZone((zone) => (zone === "activity" ? "terminal" : zone));
      requestAnimationFrame(() => terminalService.focusActive());
    }
  }, [isOpen, setFocusZone]);

  // Focus the drawer + seed the cursor on open so arrows work immediately
  // (ClickUp panel pattern). Deferred so the DOM exists.
  useEffect(() => {
    if (!isOpen) return;
    const t = setTimeout(() => {
      const root = rootRef.current;
      if (!root) return;
      root.focus({ preventScroll: true });
      if (root.querySelector("[data-nav-selected='true']")) return;
      moveCursor(rowsIn(root, "events")[0] ?? rowsIn(root, "tasks")[0]);
    }, 50);
    return () => clearTimeout(t);
  }, [isOpen, moveCursor]);

  // Keyboard nav, scoped to the drawer zone (patterns.md §1/§8/§10, mirroring
  // ClickUpPanel). The listener is on the drawer and not on `window`: the panels
  // that act on a bare letter listen there, and they must not act on one the
  // drawer took. ↑/↓ move a data-nav-selected cursor over rows (scroll follows);
  // Enter opens the cursor row's file, toggles a group, or expands a detail row
  // (rowKeyAction); ↑ from the first event jumps to the filter chips; ←/→ move
  // across chips when one is focused, expand/collapse a group header, or cross
  // between events and tasks; c clears the list that holds the cursor; d deletes
  // the selected task.
  useEffect(() => {
    const root = rootRef.current;
    if (!isOpen || !root) return;
    function toggleGroupKey(k: string) {
      setExpandedGroups((prev) => {
        const n = new Set(prev);
        if (n.has(k)) n.delete(k);
        else n.add(k);
        return n;
      });
    }
    function toggleDetailId(id: string) {
      setExpandedIds((prev) => {
        const n = new Set(prev);
        if (n.has(id)) n.delete(id);
        else n.add(id);
        return n;
      });
    }
    const onKey = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement;
      const inField = target.tagName === "INPUT" || target.tagName === "TEXTAREA";

      const bare = !inField && !e.ctrlKey && !e.altKey && !e.metaKey && !e.shiftKey;
      if (bare && (e.code === "KeyC" || e.code === "KeyD")) {
        e.stopPropagation();
        const task = root.querySelector<HTMLElement>("[data-nav-list='tasks'] [data-nav-selected='true']");
        if (e.code === "KeyC") {
          e.preventDefault();
          // The cursor moves to the events when the tasks are gone, so a held key would clear both.
          if (e.repeat) return;
          if (!task) {
            clearActivity();
            return;
          }
          keepFocusInDrawer(task.closest<HTMLElement>("[data-nav-list]"));
          clearCompleted();
        } else if (task?.dataset.taskId) {
          e.preventDefault();
          // No confirm protects a task, so a held key deletes one and not the list.
          if (e.repeat) return;
          keepFocusInDrawer(task);
          removeTask(task.dataset.taskId);
        }
        return;
      }

      if ((e.code === "Enter" || e.code === "Space") && target.closest("[data-nav-list='tasks'] button")) return;

      // Filter chips: ←/→ move between them, ↓ drops to the list.
      if (target.closest("[data-header-action]")) {
        const chips = Array.from(root.querySelectorAll<HTMLElement>("[data-header-action]"));
        const i = chips.indexOf(target.closest("[data-header-action]") as HTMLElement);
        if (e.code === "ArrowDown") {
          e.preventDefault();
          const first = rowsIn(root, "events")[0];
          if (first) {
            root.focus({ preventScroll: true });
            moveCursor(first);
          }
          return;
        }
        if (e.code === "ArrowRight") {
          e.preventDefault();
          chips[Math.min(i + 1, chips.length - 1)]?.focus();
          return;
        }
        if (e.code === "ArrowLeft") {
          e.preventDefault();
          if (i === 0) root.querySelector<HTMLInputElement>("input")?.focus();
          else chips[i - 1]?.focus();
          return;
        }
        return; // Enter/Space toggle the chip natively
      }

      // Search box: ↓ drops to the list, ↑ goes up to the filter chips;
      // ←/→ stay native (caret).
      if (inField) {
        if (e.code === "ArrowDown") {
          e.preventDefault();
          const first = rowsIn(root, "events")[0];
          if (first) {
            (target as HTMLElement).blur();
            root.focus({ preventScroll: true });
            moveCursor(first);
          }
        } else if (e.code === "ArrowUp") {
          e.preventDefault();
          root.querySelector<HTMLElement>("[data-header-action]")?.focus();
        }
        return;
      }

      const events = rowsIn(root, "events");
      const tasks = rowsIn(root, "tasks");
      if (events.length === 0 && tasks.length === 0) return;
      const selected = root.querySelector<HTMLElement>("[data-nav-selected='true']");
      const inTasks = selected ? tasks.includes(selected) : events.length === 0;
      const items = inTasks ? tasks : events;
      const idx = selected ? items.indexOf(selected) : -1;

      if (e.code === "ArrowDown" || e.code === "ArrowUp") {
        e.preventDefault();
        if (e.code === "ArrowUp" && idx === 0 && !inTasks) {
          // Top of the list → the filter row, landing on the search input.
          moveCursor(undefined);
          root.querySelector<HTMLInputElement>("input")?.focus();
          return;
        }
        const next = e.code === "ArrowDown"
          ? (idx === -1 ? 0 : (idx + 1) % items.length)
          : (idx === -1 ? items.length - 1 : (idx - 1 + items.length) % items.length);
        moveCursor(items[next]);
        return;
      }

      if ((e.code === "Enter" || e.code === "Space") && selected) {
        const action = rowKeyAction(e.code, {
          groupKey: selected.dataset.groupKey,
          file: selected.dataset.file,
          detailId: selected.dataset.detailId,
        });
        if (action.kind === "none") {
          if (e.code === "Enter") e.preventDefault();
          return;
        }
        e.preventDefault();
        if (action.kind === "toggle-group") toggleGroupKey(action.key);
        else if (action.kind === "toggle-detail") toggleDetailId(action.id);
        else {
          openTab({
            tab: { id: `file:${action.path}`, type: "file", label: basename(action.path), data: { path: action.path, sessionId } },
          });
          setExpand((p) => p + 1);
        }
        return;
      }

      if (e.code === "ArrowLeft" || e.code === "ArrowRight") {
        const left = e.code === "ArrowLeft";
        if (inTasks) {
          if (left ? !selected : events.length > 0) {
            e.preventDefault();
            moveCursor(left ? tasks[0] : events[0]);
          }
          return;
        }
        const groupKey = selected?.dataset.groupKey;
        if (groupKey && left === (selected.dataset.navExpanded === "true")) {
          e.preventDefault();
          toggleGroupKey(groupKey);
        } else if (left && tasks.length > 0) {
          e.preventDefault();
          moveCursor(tasks[0]);
        }
      }
    }
    root.addEventListener("keydown", onKey);
    return () => root.removeEventListener("keydown", onKey);
  }, [isOpen, sessionId, openTab, setExpand, clearActivity, clearCompleted, removeTask, moveCursor]);

  if (!isOpen) return null;

  const reversed = [...entries].reverse();
  const q = query.trim().toLowerCase();
  const filtered = reversed.filter((e) => {
    if (activeTypes.size > 0 && !activeTypes.has(e.type)) return false;
    if (q) {
      const hay = `${e.message} ${e.detail ?? ""} ${(e.files ?? []).join(" ")}`.toLowerCase();
      if (!hay.includes(q)) return false;
    }
    return true;
  });
  const isFiltering = q.length > 0 || activeTypes.size > 0;
  const rows = buildRows(filtered);

  const toolEntries = entries.filter((e) => e.type === "tool_use");
  const totalToolMs = toolEntries.reduce((s, e) => s + (e.durationMs ?? 0), 0);

  function toggleThinking(id: string) {
    setExpandedIds((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  }

  function toggleGroup(key: string) {
    setExpandedGroups((prev) => {
      const next = new Set(prev);
      if (next.has(key)) next.delete(key);
      else next.add(key);
      return next;
    });
  }

  function toggleType(t: ActivityEntry["type"]) {
    setActiveTypes((prev) => {
      const next = new Set(prev);
      if (next.has(t)) next.delete(t);
      else next.add(t);
      return next;
    });
  }

  function openFile(path: string) {
    openTab({
      tab: { id: `file:${path}`, type: "file", label: basename(path), data: { path, sessionId } },
    });
    setExpand((p) => p + 1);
  }

  // The keys act on the list that holds the cursor, so a click has to move it.
  function followPointer(target: HTMLElement) {
    const root = rootRef.current;
    const list = target.closest<HTMLElement>("[data-nav-list]");
    if (!root || !list) return;
    const row = target.closest<HTMLElement>("[data-nav-item]");
    if (row) moveCursor(row, false);
    else if (!list.querySelector("[data-nav-selected='true']")) {
      const first = list.querySelector<HTMLElement>("[data-nav-item]");
      if (first) moveCursor(first, false);
    }
  }

  function entryRow(entry: ActivityEntry, indented = false) {
    const isSubagent = entry.type === "subagent";
    const hasThinking = !!entry.detail && (isSubagent || entry.detail.length > 50);
    const isExpanded = expandedIds.has(entry.id);
    const hasFiles = !!entry.files && entry.files.length > 0;
    return (
      <div
        key={entry.id}
        data-nav-item
        data-file={entry.files?.[0]}
        data-detail-id={hasThinking ? entry.id : undefined}
        className={`rounded hover:bg-secondary/50 ${indented ? "pl-2" : ""}`}
      >
        <div className="flex items-start gap-2 px-2 py-1.5">
          <span
            className={`mt-1.5 size-1.5 flex-shrink-0 rounded-full ${TYPE_COLORS[entry.type]}`}
            aria-hidden="true"
          />
          <div className="min-w-0 flex-1">
            <div className="flex items-center gap-1.5">
              <p className="text-xs text-foreground">{entry.message}</p>
              {entry.ownerLabel && (
                <span className="shrink-0 text-[9px] text-muted-foreground/60">{entry.ownerLabel}</span>
              )}
              {entry.status === "running" && <PulseDots count={3} className="text-primary" />}
              {entry.durationMs != null && (
                <span className="shrink-0 text-[9px] tabular-nums text-muted-foreground/60">
                  {formatDuration(entry.durationMs)}
                </span>
              )}
              {entry.tokens != null && (
                <span className="shrink-0 text-[9px] tabular-nums text-muted-foreground/60">
                  {formatTokens(entry.tokens)} tokens
                </span>
              )}
            </div>
            {entry.command && (
              <Tooltip>
                <TooltipTrigger
                  render={<p className="truncate font-mono text-[10px] text-muted-foreground/80" />}
                >
                  {entry.command}
                </TooltipTrigger>
                <TooltipContent className="max-w-md break-all font-mono">{entry.command}</TooltipContent>
              </Tooltip>
            )}
            {hasFiles && (
              <div className="flex flex-wrap gap-x-2">
                {entry.files!.map((f) => (
                  <Tooltip key={f}>
                    <TooltipTrigger
                      render={
                        <button
                          type="button"
                          onClick={() => openFile(f)}
                          className="truncate font-mono text-[10px] text-muted-foreground/80 transition-colors hover:text-primary hover:underline"
                        />
                      }
                    >
                      {basename(f)}
                    </TooltipTrigger>
                    <TooltipContent className="max-w-md break-all font-mono">{f}</TooltipContent>
                  </Tooltip>
                ))}
              </div>
            )}
            {entry.detail && !hasThinking && !hasFiles && (
              <p className="truncate text-[10px] text-muted-foreground">{entry.detail}</p>
            )}
            {hasThinking && (
              <button
                type="button"
                onClick={() => toggleThinking(entry.id)}
                className="mt-0.5 flex items-center gap-0.5 text-[10px] text-muted-foreground hover:text-foreground"
              >
                {isExpanded ? <ChevronDown className="size-2.5" /> : <ChevronRight className="size-2.5" />}
                {isSubagent ? "report" : "thinking"}
              </button>
            )}
          </div>
          <time className="mt-px flex-shrink-0 text-[10px] text-muted-foreground">
            {formatTime(entry.timestamp)}
          </time>
        </div>
        {hasThinking && isExpanded && (
          <div className="mx-2 mb-1.5 ml-6 rounded bg-background/60 px-2 py-1.5">
            <p className="whitespace-pre-wrap text-[10px] leading-relaxed text-muted-foreground">
              {entry.detail}
            </p>
          </div>
        )}
      </div>
    );
  }

  return (
    <TooltipProvider delay={0}>
    <div
      ref={rootRef}
      data-focus-zone="activity"
      tabIndex={-1}
      onFocus={() => setFocusZone("activity")}
      onMouseDown={(e) => followPointer(e.target as HTMLElement)}
      className={`nergal-panel-focus flex flex-col rounded-lg border-2 ${showAccent ? "border-primary" : "border-border"} bg-card outline-none`}
      style={{ maxHeight: "30vh" }}
    >
      {/* Header */}
      <div className="flex h-8 items-center justify-between border-b border-border px-3">
        <div className="flex items-center gap-2">
          <Zap className="size-3 text-primary" />
          <span className="text-xs font-medium text-foreground">Activity Timeline</span>
          <span className="text-[10px] text-muted-foreground">
            {isFiltering ? `${filtered.length}/${entries.length}` : entries.length} events
            {toolEntries.length > 0 && (
              <> · {toolEntries.length} tools · {formatDuration(totalToolMs)}</>
            )}
          </span>
        </div>
        {entries.length > 0 && (
          <button
            type="button"
            onClick={() => clearActivity()}
            className="flex items-center gap-1 rounded px-1.5 py-0.5 text-[10px] text-muted-foreground hover:bg-secondary hover:text-foreground"
          >
            <Trash2 className="size-3" />
            Clear
          </button>
        )}
        <button
          type="button"
          onClick={() => setOpen(false)}
          className="rounded p-0.5 text-muted-foreground hover:bg-secondary hover:text-foreground"
        >
          <X className="size-3.5" />
        </button>
      </div>

      <div className="flex min-h-0 flex-1">
        <TasksMiniPanel />
        <div className="flex min-w-0 flex-1 flex-col">
          {/* Filters: search + per-type toggles */}
          <div className="flex items-center gap-2 border-b border-border/30 px-3 py-1">
            <div className="flex items-center gap-1 rounded bg-background/60 px-1.5">
              <Search className="size-2.5 shrink-0 text-muted-foreground/50" />
              <input
                value={query}
                onChange={(e) => setQuery(e.target.value)}
                placeholder="Filter…"
                className="h-5 w-24 bg-transparent text-[10px] text-foreground outline-none placeholder:text-muted-foreground/50"
              />
            </div>
            <div className="flex flex-wrap items-center gap-0.5">
              {TYPE_ORDER.map((t) => {
                const active = activeTypes.has(t);
                return (
                  <button
                    key={t}
                    type="button"
                    data-header-action
                    onClick={() => toggleType(t)}
                    className={`flex shrink-0 items-center gap-1 rounded px-1.5 py-0.5 text-[9px] outline-none transition-colors focus:ring-1 focus:ring-inset focus:ring-primary/70 ${
                      active ? "bg-secondary text-foreground" : "text-muted-foreground/50 hover:text-foreground"
                    }`}
                  >
                    <span className={`size-1.5 rounded-full ${TYPE_COLORS[t]}`} aria-hidden="true" />
                    {t.replace("_", " ")}
                  </button>
                );
              })}
            </div>
          </div>

          {/* Timeline strip (all entries, overview) */}
          {entries.length > 1 && (
            <div className="flex h-5 items-center gap-0.5 overflow-x-auto border-b border-border/30 px-3 scrollbar-none">
              {entries.map((entry) => (
                <Tooltip key={entry.id}>
                  <TooltipTrigger
                    render={
                      <div
                        className={`size-1.5 flex-shrink-0 rounded-full ${TYPE_COLORS[entry.type]} opacity-70`}
                      />
                    }
                  />
                  <TooltipContent className="max-w-md break-all">{entry.message}</TooltipContent>
                </Tooltip>
              ))}
            </div>
          )}

          {/* Event list */}
          <div data-nav-list="events" className="min-h-0 flex-1 overflow-y-auto">
            {rows.length === 0 ? (
              <div className="flex h-full items-center justify-center">
                <p className="text-xs text-muted-foreground">
                  {entries.length === 0 ? "No activity yet" : "No matching activity"}
                </p>
              </div>
            ) : (
              <div className="space-y-px px-2 py-1">
                {rows.map((row) => {
                  if (row.kind === "single") return entryRow(row.entry);
                  const expanded = expandedGroups.has(row.key);
                  return (
                    <div key={row.key} className="rounded">
                      <button
                        type="button"
                        data-nav-item
                        data-group-key={row.key}
                        data-nav-expanded={expanded}
                        onClick={() => toggleGroup(row.key)}
                        className="flex w-full items-center gap-2 rounded px-2 py-1.5 hover:bg-secondary/50"
                      >
                        {expanded ? (
                          <ChevronDown className="size-3 shrink-0 text-muted-foreground" />
                        ) : (
                          <ChevronRight className="size-3 shrink-0 text-muted-foreground" />
                        )}
                        <span className="size-1.5 shrink-0 rounded-full bg-blue-500" aria-hidden="true" />
                        <span className="min-w-0 flex-1 truncate text-left font-mono text-[10px] text-foreground">
                          {basename(row.file)}
                        </span>
                        <span className="shrink-0 text-[9px] text-muted-foreground">{row.entries.length} calls</span>
                        {row.totalMs > 0 && (
                          <span className="shrink-0 text-[9px] tabular-nums text-muted-foreground/60">
                            {formatDuration(row.totalMs)}
                          </span>
                        )}
                      </button>
                      {expanded && (
                        <div className="ml-3 border-l border-border/30">
                          {row.entries.map((e) => entryRow(e, true))}
                        </div>
                      )}
                    </div>
                  );
                })}
              </div>
            )}
          </div>
        </div>
      </div>
      {(rows.length > 0 || tasks.length > 0) && (
        <HintBar className="rounded-b-lg">
          <Hint keys={["arrowup", "arrowdown"]}>move</Hint>
          {cursorInTasks ? (
            <>
              {rows.length > 0 && <Hint keys="arrowright">timeline</Hint>}
              <Hint keys="d">delete task</Hint>
              {tasks.some((t) => t.status === "completed") && <Hint keys="c">clear completed tasks</Hint>}
            </>
          ) : (
            <>
              {tasks.length > 0 && <Hint keys="arrowleft">tasks</Hint>}
              {rows.length > 0 && <Hint keys="enter">open</Hint>}
              {entries.length > 0 && <Hint keys="c">clear timeline</Hint>}
            </>
          )}
        </HintBar>
      )}
    </div>
    </TooltipProvider>
  );
}
