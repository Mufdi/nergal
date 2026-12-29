import { useEffect, useMemo, useRef, useState, type KeyboardEvent as ReactKeyboardEvent } from "react";
import { useAtom, useAtomValue, useSetAtom } from "jotai";
import {
  AlignLeft,
  Archive,
  ArrowDown,
  ArrowUp,
  CalendarClock,
  CalendarPlus,
  ChevronsDownUp,
  ChevronsUpDown,
  ChevronDown,
  ChevronRight,
  Clock,
  Flag,
  GitBranchPlus,
  Link2,
  ListFilter,
  PanelRight,
  Paperclip,
  Pin,
  PinOff,
  RefreshCw,
  RotateCcw,
  Send,
  Tag,
  Unlink,
  UserCheck,
  X,
} from "lucide-react";
import { focusIfPanelZone } from "@/lib/panelFocus";
import { ROW_ACTIONS_CLASS } from "@/lib/panelRowClasses";
import { linearHints } from "@/lib/linearHints";
import { PanelHintFooter } from "@/components/ui/PanelHintFooter";
import { TrackerSearchField } from "@/components/tracker/TrackerSearchField";
import { matchesSearch } from "@/lib/trackerSearch";
import {
  Tooltip,
  TooltipContent,
  TooltipProvider,
  TooltipTrigger,
} from "@/components/ui/tooltip";
import { ProgressBar } from "@/components/ui/ProgressBar";
import { Select } from "@/components/ui/select";
import { LinearStatusIcon } from "@/components/linear/LinearStatusIcon";
import { StatePicker } from "@/components/linear/StatePicker";
import { VaultIssueRow } from "@/components/linear/VaultIssueRow";
import { PriorityIcon } from "@/components/clickup/PriorityIcon";
import { zenModeAtom } from "@/stores/zenMode";
import { configAtom } from "@/stores/config";
import { appStore } from "@/stores/jotaiStore";
import { focusZoneAtom } from "@/stores/shortcuts";
import {
  GROUP_BY_ORDER,
  LINEAR_ACTION_LABELS,
  activeSessionLinearIssueAtom,
  activeSessionLinearPinsAtom,
  clearLinearOverlayEntry,
  copyLinearIssueAction,
  linearAssignedToMeAtom,
  linearClosedOutAtom,
  linearDetailIssueIdAtom,
  linearDuplicateRequestAtom,
  linearGroupByAtom,
  linearHiddenStatesAtom,
  linearCollapsedGroupsAtom,
  linearIssuesAtom,
  linearLabelFilterAtom,
  linearOverlayAtom,
  linearProjectFilterAtom,
  linearShowCompletedAtom,
  linearShowVaultAtom,
  linearVaultConfiguredAtom,
  linearVaultDetailAtom,
  linearVaultErrorAtom,
  linearVaultIssuesAtom,
  isVaultRow,
  mergeVaultRows,
  openLinearVaultDetailAtom,
  openVaultNoteInObsidianAction,
  openVaultIssueTabAction,
  refreshLinearVault,
  linearSortAtom,
  linearSyncStatusAtom,
  linearTeamFilterAtom,
  linearTeamsAtom,
  openLinearIssueTabAction,
  reinjectIssueAction,
  requestBindIssueAction,
  requestSendIssueAction,
  setLinearOverlayEntry,
  spawnWorktreeWithIssueAction,
  togglePinIssueAction,
  type IssueView,
  type LinearGroupBy,
  type LinearSortField,
  type VaultRow,
  type WorkflowStateView,
} from "@/stores/linear";
import { invoke } from "@/lib/tauri";
import {
  compareStates,
  groupByState,
  isClosedState,
  normalizeStateName,
  stateFilterOptions,
  type StateLike,
  type StateSubGroup,
} from "@/lib/linearStateOrder";
import { foldedByStateFilter, isGroupFolded, withoutPeeks, type FoldContext } from "@/lib/linearFold";
import { toastsAtom } from "@/stores/toast";
import { activeWorkspaceAtom } from "@/stores/workspace";
import { panelListKeysActive, resolveVaultToggle } from "@/stores/linearVaultKey";

// ── Priority mapping: Linear int → PriorityIcon string ──
// 0=none, 1=urgent, 2=high, 3=medium, 4=low
export function linearPriorityStr(p: number): string | null {
  switch (p) {
    case 1: return "urgent";
    case 2: return "high";
    case 3: return "normal";
    case 4: return "low";
    default: return null;
  }
}

// ── State-type mapping: Linear stateType → StatusIcon type ──
export function linearStateToIconType(stateType: string | undefined): string | null {
  switch (stateType) {
    case "triage":
    case "backlog":
    case "unstarted":
      return "open";
    case "started":
      return "custom";
    case "completed":
      return "done";
    case "cancelled":
    case "canceled":
    case "duplicate":
      return "closed";
    default:
      return null;
  }
}

// ── Sort ──

/// Numeric sort key per field. Nulls (0/undefined) sort last.
/// Linear priority: 1=urgent(highest)…4=low, 0=none → treat 0 as 5 (last).
function sortKey(i: IssueView, field: LinearSortField): number {
  switch (field) {
    case "updated":
      return i.updatedAt ?? 0;
    case "created":
      return i.createdAt ?? 0;
    case "priority":
      // 0=none must sort last when ascending (urgent first); map 0 → 5.
      return i.priority === 0 ? 5 : i.priority;
    case "due":
      // No due date sorts last when ascending (soonest first).
      return i.dueDate ?? Number.MAX_SAFE_INTEGER;
  }
}

/// Sort picker buttons. Priority ascending = urgent first (asc on 1…4, none
/// last); due ascending = soonest first (no-due last).
const SORT_FIELDS: { field: LinearSortField; label: string; Icon: typeof Clock }[] = [
  { field: "updated", label: "Updated", Icon: Clock },
  { field: "created", label: "Created", Icon: CalendarPlus },
  { field: "priority", label: "Priority", Icon: Flag },
  { field: "due", label: "Due date", Icon: CalendarClock },
];

function defaultDirFor(field: LinearSortField): "asc" | "desc" {
  // Priority ascending = urgent first; due ascending = soonest first; other
  // dates descending = newest first.
  return field === "priority" || field === "due" ? "asc" : "desc";
}

function compareIssues(a: IssueView, b: IssueView, field: LinearSortField, dir: "asc" | "desc"): number {
  const ka = sortKey(a, field);
  const kb = sortKey(b, field);
  const base = ka < kb ? -1 : ka > kb ? 1 : 0;
  return dir === "asc" ? base : -base;
}

// ── View chip strip ──
type LinearView = "mine" | LinearGroupBy;
const VIEW_ORDER: LinearView[] = ["mine", ...GROUP_BY_ORDER];

/// The configured default view is applied once per app session (survives panel
/// remounts; a user view change afterwards is never overridden).
let linearDefaultViewApplied = false;
const VIEW_LABEL: Record<LinearView, string> = {
  mine: "My issues",
  state: "State",
  project: "Project",
  assignee: "Assignee",
  cycle: "Cycle",
};

interface IssueGroup {
  key: string;
  label: string;
  stateType: string | null;
  color: string | null;
  issues: PanelRow[];
  state?: StateLike;
  stateSubGroups?: StateSubGroup<PanelRow>[];
}

type PanelRow = IssueView | VaultRow;

function cycleNumberOf(row: PanelRow | undefined): number {
  return row && !isVaultRow(row) ? (row.cycleNumber ?? -1) : -1;
}

function groupIssues(issues: PanelRow[], groupBy: LinearGroupBy): IssueGroup[] {
  const groups = new Map<string, IssueGroup>();

  const push = (
    key: string,
    label: string,
    stateType: string | null,
    color: string | null,
    issue: PanelRow,
    state?: StateLike,
  ) => {
    let g = groups.get(key);
    if (!g) {
      g = { key, label, stateType, color, issues: [], state };
      groups.set(key, g);
    }
    g.issues.push(issue);
  };

  for (const issue of issues) {
    if (isVaultRow(issue)) {
      push(
        issue.groupKey,
        issue.groupLabel,
        groupBy === "state" ? (issue.stateType ?? null) : null,
        null,
        issue,
        groupBy === "state" ? issue : undefined,
      );
    } else if (groupBy === "state") {
      const label = issue.stateName ?? "No state";
      push(`state:${issue.stateId ?? label}`, label, issue.stateType ?? null, issue.stateColor ?? null, issue, issue);
    } else if (groupBy === "project") {
      const label = issue.projectName ?? "No project";
      push(`project:${issue.projectId ?? "none"}`, label, null, null, issue);
    } else if (groupBy === "cycle") {
      // Cycles are usually unnamed; fall back to the number so each cycle gets a
      // distinct label instead of many groups all reading "No cycle".
      const label =
        issue.cycleName ?? (issue.cycleNumber != null ? `Cycle ${issue.cycleNumber}` : "No cycle");
      push(`cycle:${issue.cycleId ?? "none"}`, label, null, null, issue);
    } else {
      const label = issue.assigneeName ?? "Unassigned";
      push(`assignee:${issue.assigneeId ?? "none"}`, label, null, null, issue);
    }
  }

  const result = [...groups.values()];

  if (groupBy === "state") {
    result.sort((a, b) => compareStates(a.state ?? {}, b.state ?? {}));
  } else if (groupBy === "project") {
    // Alphabetical, "No project" last.
    result.sort((a, b) => {
      const aIsNone = a.key === "project:none";
      const bIsNone = b.key === "project:none";
      if (aIsNone !== bIsNone) return aIsNone ? 1 : -1;
      return a.label.localeCompare(b.label);
    });
  } else if (groupBy === "assignee") {
    // Alphabetical, "Unassigned" last.
    result.sort((a, b) => {
      const aIsNone = a.key === "assignee:none";
      const bIsNone = b.key === "assignee:none";
      if (aIsNone !== bIsNone) return aIsNone ? 1 : -1;
      return a.label.localeCompare(b.label);
    });
  } else if (groupBy === "cycle") {
    // Current cycle first (highest number), older cycles descending; "No cycle"
    // last. Cycle number is the reliable recency key (starts_at can be null).
    result.sort((a, b) => {
      const aIsNone = a.key === "cycle:none";
      const bIsNone = b.key === "cycle:none";
      if (aIsNone !== bIsNone) return aIsNone ? 1 : -1;
      const na = cycleNumberOf(a.issues[0]);
      const nb = cycleNumberOf(b.issues[0]);
      if (na !== nb) return nb - na;
      return a.label.localeCompare(b.label);
    });
  }

  if (groupBy !== "state") {
    for (const g of result) g.stateSubGroups = groupByState(g.issues);
  }

  return result;
}

export function LinearPanel() {
  const syncStatus = useAtomValue(linearSyncStatusAtom);
  const issues = useAtomValue(linearIssuesAtom);
  const teams = useAtomValue(linearTeamsAtom);
  const [teamFilter, setTeamFilter] = useAtom(linearTeamFilterAtom);
  const [groupBy, setGroupBy] = useAtom(linearGroupByAtom);
  const [assignedToMe, setAssignedToMe] = useAtom(linearAssignedToMeAtom);
  const [showCompleted, setShowCompleted] = useAtom(linearShowCompletedAtom);
  const [sort, setSort] = useAtom(linearSortAtom);
  const [labelFilter, setLabelFilter] = useAtom(linearLabelFilterAtom);
  const [projectFilter, setProjectFilter] = useAtom(linearProjectFilterAtom);
  const [hiddenStates, setHiddenStates] = useAtom(linearHiddenStatesAtom);
  const [showVault, setShowVault] = useAtom(linearShowVaultAtom);
  const vaultIssues = useAtomValue(linearVaultIssuesAtom);
  const vaultConfigured = useAtomValue(linearVaultConfiguredAtom);
  const vaultError = useAtomValue(linearVaultErrorAtom);
  const vaultDetailOpen = useAtomValue(linearVaultDetailAtom) !== null;
  const openVaultDetail = useSetAtom(openLinearVaultDetailAtom);
  const openVaultInObsidian = useSetAtom(openVaultNoteInObsidianAction);
  const openVaultTab = useSetAtom(openVaultIssueTabAction);
  const workspaceId = useAtomValue(activeWorkspaceAtom)?.id ?? null;
  const [projects, setProjects] = useState<{ id: string; name: string }[]>([]);
  const setDetailIssueId = useSetAtom(linearDetailIssueIdAtom);
  const copyIssue = useSetAtom(copyLinearIssueAction);
  const zenOpen = useAtomValue(zenModeAtom).open;
  const rootRef = useRef<HTMLDivElement>(null);
  const [query, setQuery] = useState("");
  const searching = query.trim() !== "";
  // The window keydown listeners outlive renders.
  const searchingRef = useRef(searching);
  searchingRef.current = searching;
  const searchRef = useRef<HTMLInputElement>(null);
  const [collapsed, setCollapsed] = useAtom(linearCollapsedGroupsAtom);
  const [peeked, setPeeked] = useState<ReadonlyMap<string, StateLike>>(new Map());
  // Per-issue sub-issue expansion. Default collapsed (absent = closed).
  const [expandedIssueIds, setExpandedIssueIds] = useState<ReadonlySet<string>>(new Set());
  const [labelPopoverOpen, setLabelPopoverOpen] = useState(false);
  const labelPopoverRef = useRef<HTMLDivElement>(null);
  const labelTriggerRef = useRef<HTMLButtonElement>(null);
  const labelListRef = useRef<HTMLDivElement>(null);
  const [statePopoverOpen, setStatePopoverOpen] = useState(false);
  const statePopoverRef = useRef<HTMLDivElement>(null);
  const stateTriggerRef = useRef<HTMLButtonElement>(null);
  const stateListRef = useRef<HTMLDivElement>(null);

  const activeView: LinearView = assignedToMe && groupBy === "state" ? "mine" : groupBy;

  function selectView(view: LinearView) {
    if (view === "mine") {
      setAssignedToMe(true);
      setGroupBy("state");
    } else {
      setAssignedToMe(false);
      setGroupBy(view);
    }
  }

  // Apply the configured default view once per session (before any user change).
  const defaultView = useAtomValue(configAtom).linear_default_view;
  useEffect(() => {
    if (linearDefaultViewApplied) return;
    linearDefaultViewApplied = true;
    if (defaultView && defaultView !== "mine" && VIEW_ORDER.includes(defaultView as LinearView)) {
      selectView(defaultView as LinearView);
    }
    // Run once on first mount; selectView is stable (atom setters).
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  // Fetch projects list when the project view is active.
  useEffect(() => {
    if (activeView !== "project") return;
    invoke<{ id: string; name: string }[]>("linear_read_projects")
      .then(setProjects)
      .catch(() => {});
  }, [activeView]);

  // Shift+←/→ cycles view chips (patterns.md §2)
  useEffect(() => {
    function onKey(e: KeyboardEvent) {
      const target = e.target as HTMLElement | null;
      const inField =
        target?.tagName === "INPUT" ||
        target?.tagName === "TEXTAREA" ||
        !!target?.closest(".cm-editor") ||
        target?.getAttribute("contenteditable") === "true";
      if (inField) return;
      if (!e.shiftKey || e.ctrlKey || e.altKey || e.metaKey) return;
      if (e.code !== "ArrowLeft" && e.code !== "ArrowRight") return;
      e.preventDefault();
      const idx = VIEW_ORDER.indexOf(activeView);
      const next =
        e.code === "ArrowRight"
          ? VIEW_ORDER[(idx + 1) % VIEW_ORDER.length]
          : VIEW_ORDER[(idx - 1 + VIEW_ORDER.length) % VIEW_ORDER.length];
      selectView(next);
    }
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  // selectView is stable (captures atoms, not state), but activeView changes — dep on activeView only.
  // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [activeView]);

  // Mount-time deferred focus + initial cursor (mirrors ClickUpPanel)
  useEffect(() => {
    const timer = setTimeout(() => {
      const root = rootRef.current;
      if (!root) return;
      focusIfPanelZone(root);
      if (root.querySelector("[data-nav-selected='true']")) return;
      root.querySelector<HTMLElement>("[data-nav-item]")?.setAttribute("data-nav-selected", "true");
    }, 50);
    return () => clearTimeout(timer);
  }, []);

  // detailOpen gates the key listeners so the panel's bare letters don't fire
  // while the floating detail is handling its own navigation.
  const detailOpen = useAtomValue(linearDetailIssueIdAtom) !== null;
  const keyListenerActive = panelListKeysActive({ zenOpen, detailOpen, vaultDetailOpen });

  useEffect(() => {
    if (!showVault || !workspaceId) return;
    void refreshLinearVault(appStore, workspaceId);
  }, [showVault, workspaceId]);

  // Latest parent-id set for the expand/collapse-all shortcut.
  const allParentIdsRef = useRef<ReadonlySet<string>>(new Set());

  const { groups, visibleCount, childMap, allLabels, stateOptions } = useMemo(() => {
    const teamScoped = teamFilter
      ? issues.filter((i) => i.teamId === teamFilter)
      : issues;

    const viewerFiltered =
      assignedToMe && syncStatus?.viewerId
        ? teamScoped.filter((i) => i.assigneeId === syncStatus.viewerId)
        : teamScoped;

    const vaultRows: VaultRow[] = showVault
      ? mergeVaultRows({
          mirrorIssues: issues,
          mirrorProjects: projects,
          vault: vaultIssues,
          groupBy,
          labelFilter,
          projectFilter,
        })
      : [];
    const matchedVaultRows = searching
      ? vaultRows.filter((r) => matchesSearch(query, r.id, r.title))
      : vaultRows;
    const stateOptions = stateFilterOptions([...viewerFiltered, ...vaultRows]);

    // Apply label filter: keep issues that have at least one selected label.
    const labelFiltered =
      labelFilter.size > 0
        ? viewerFiltered.filter((i) => i.labels.some((l) => labelFilter.has(l.id)))
        : viewerFiltered;

    // Apply project filter: when a specific project is selected in the project view,
    // narrow to that project and re-group by state (like the "mine" view).
    const projectFiltered =
      projectFilter !== null && groupBy === "project"
        ? labelFiltered.filter((i) => i.projectId === projectFilter)
        : labelFiltered;

    const effectiveGroupBy: LinearGroupBy =
      projectFilter !== null && groupBy === "project" ? "state" : groupBy;

    const searched = searching
      ? projectFiltered.filter((i) => matchesSearch(query, i.identifier ?? i.id, i.title))
      : projectFiltered;

    // A visible parent shows all its sub-issues regardless of the assignee,
    // label, project and state-fold filters (§9 canon): expanding the parent
    // is the fold for its tree.
    const childMap = new Map<string, IssueView[]>();
    for (const i of teamScoped) {
      if (i.parentId) {
        const arr = childMap.get(i.parentId);
        if (arr) arr.push(i);
        else childMap.set(i.parentId, [i]);
      }
    }
    const compare = (a: IssueView, b: IssueView) => compareIssues(a, b, sort.field, sort.dir);
    // Non-state groupings have no state header, so state rank leads the sort.
    const groupCompare =
      effectiveGroupBy === "state"
        ? compare
        : (a: IssueView, b: IssueView) => compareStates(a, b) || compare(a, b);
    for (const arr of childMap.values()) arr.sort(groupCompare);

    // Top-level rows: visible issues whose parent is not also visible.
    const visibleIds = new Set(searched.map((i) => i.id));
    const topLevel = searched
      .filter((i) => !i.parentId || !visibleIds.has(i.parentId))
      .sort(groupCompare);

    // Collect all unique labels present in the team-scoped+completed-scoped pool
    // (not the label-filtered one) so the filter popover always shows all options.
    const labelsMap = new Map<string, { id: string; name: string; color?: string }>();
    for (const i of viewerFiltered) {
      for (const l of i.labels) {
        if (!labelsMap.has(l.id)) labelsMap.set(l.id, l);
      }
    }
    const allLabels = [...labelsMap.values()].sort((a, b) => a.name.localeCompare(b.name));

    return {
      groups: groupIssues([...topLevel, ...matchedVaultRows], effectiveGroupBy),
      visibleCount: topLevel.length + matchedVaultRows.length,
      childMap,
      allLabels,
      stateOptions,
    };
  }, [issues, teamFilter, assignedToMe, groupBy, syncStatus?.viewerId, sort, labelFilter, projectFilter, showVault, vaultIssues, projects, query, searching]);

  const foldCtx: FoldContext = { collapsed, peeked, hidden: hiddenStates, showCompleted };
  // The window keydown listener outlives renders, so toggles read the latest
  // fold inputs and group states through refs.
  const foldCtxRef = useRef(foldCtx);
  foldCtxRef.current = foldCtx;
  const groupStatesRef = useRef<ReadonlyMap<string, StateLike>>(new Map());
  groupStatesRef.current = useMemo(() => {
    const map = new Map<string, StateLike>();
    for (const g of groups) {
      if (g.state) map.set(g.key, g.state);
      for (const sub of g.stateSubGroups ?? []) map.set(subGroupKey(g.key, sub.key), sub.state);
    }
    return map;
  }, [groups]);

  allParentIdsRef.current = new Set(childMap.keys());
  const hiddenStateCount = stateOptions.filter((o) => hiddenStates.has(o.key)).length;

  const allExpanded = expandedIssueIds.size > 0;
  const isDefaultSort = sort.field === "updated" && sort.dir === "desc";

  function toggleExpandAll() {
    setExpandedIssueIds(allExpanded ? new Set() : new Set(childMap.keys()));
    rootRef.current?.focus({ preventScroll: true });
  }

  function toggleGroup(key: string) {
    // Search shows every group open, so a toggle would only change the stored folds unseen.
    if (searchingRef.current) return;
    const state = groupStatesRef.current.get(key);
    const { hidden, showCompleted: completedShown } = foldCtxRef.current;
    if (state && foldedByStateFilter(state, hidden, completedShown)) {
      setPeeked((prev) => {
        const next = new Map(prev);
        if (next.has(key)) next.delete(key);
        else next.set(key, state);
        return next;
      });
      return;
    }
    setCollapsed((prev) => {
      const next = new Set(prev);
      if (next.has(key)) next.delete(key);
      else next.add(key);
      return next;
    });
  }

  function toggleIssueExpand(id: string) {
    setExpandedIssueIds((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  }

  function toggleLabelFilter(labelId: string) {
    setLabelFilter((prev) => {
      const next = new Set(prev);
      if (next.has(labelId)) next.delete(labelId);
      else next.add(labelId);
      return next;
    });
  }

  function toggleShowCompleted() {
    setShowCompleted((prev) => !prev);
    setPeeked((prev) => withoutPeeks(prev, isClosedState));
  }

  function clearStatePeeks(names: ReadonlySet<string>) {
    setPeeked((prev) => withoutPeeks(prev, (st) => names.has(normalizeStateName(st.stateName))));
  }

  function toggleStateHidden(key: string) {
    clearStatePeeks(new Set([key]));
    setHiddenStates((prev) => {
      const next = new Set(prev);
      if (next.has(key)) next.delete(key);
      else next.add(key);
      return next;
    });
  }

  useEffect(() => {
    if (!statePopoverOpen) return;
    function onPointerDown(e: PointerEvent) {
      if (statePopoverRef.current && !statePopoverRef.current.contains(e.target as Node)) {
        setStatePopoverOpen(false);
      }
    }
    window.addEventListener("pointerdown", onPointerDown);
    return () => window.removeEventListener("pointerdown", onPointerDown);
  }, [statePopoverOpen]);

  useEffect(() => {
    if (!statePopoverOpen) return;
    stateListRef.current?.querySelector<HTMLElement>("[role='option']")?.focus();
  }, [statePopoverOpen]);

  // e.key, not e.code: WebKitGTK native key events can arrive without `code`.
  function onStateListKeyDown(e: ReactKeyboardEvent<HTMLDivElement>) {
    if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      setStatePopoverOpen(false);
      stateTriggerRef.current?.focus();
      return;
    }
    if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return;
    e.preventDefault();
    e.stopPropagation();
    const opts = Array.from(
      stateListRef.current?.querySelectorAll<HTMLElement>("[role='option']") ?? [],
    );
    if (opts.length === 0) return;
    const cur = opts.findIndex((o) => o === document.activeElement);
    const next =
      e.key === "ArrowDown"
        ? Math.min(cur + 1, opts.length - 1)
        : Math.max(cur - 1, 0);
    opts[next < 0 ? 0 : next]?.focus();
  }

  // Close label popover on outside click.
  useEffect(() => {
    if (!labelPopoverOpen) return;
    function onPointerDown(e: PointerEvent) {
      if (labelPopoverRef.current && !labelPopoverRef.current.contains(e.target as Node)) {
        setLabelPopoverOpen(false);
      }
    }
    window.addEventListener("pointerdown", onPointerDown);
    return () => window.removeEventListener("pointerdown", onPointerDown);
  }, [labelPopoverOpen]);

  // When the label popover opens, move focus to the first option so ↑/↓ work
  // immediately (mirrors the ClickUp status Select keyboard mechanics).
  useEffect(() => {
    if (!labelPopoverOpen) return;
    const first = labelListRef.current?.querySelector<HTMLElement>("[role='option']");
    first?.focus();
  }, [labelPopoverOpen]);

  // Keyboard nav inside the open label listbox: ↑/↓ move the focused option,
  // Space/Enter toggle (handled natively by the option button's onClick — no
  // close, multi-select), Escape closes and returns focus to the trigger.
  function onLabelListKeyDown(e: ReactKeyboardEvent<HTMLDivElement>) {
    if (e.code === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      setLabelPopoverOpen(false);
      labelTriggerRef.current?.focus();
      return;
    }
    if (e.code !== "ArrowDown" && e.code !== "ArrowUp") return;
    e.preventDefault();
    e.stopPropagation();
    const opts = Array.from(
      labelListRef.current?.querySelectorAll<HTMLElement>("[role='option']") ?? [],
    );
    if (opts.length === 0) return;
    const cur = opts.findIndex((o) => o === document.activeElement);
    const next =
      e.code === "ArrowDown"
        ? Math.min(cur + 1, opts.length - 1)
        : Math.max(cur - 1, 0);
    opts[next < 0 ? 0 : next]?.focus();
  }

  // Plain ↑/↓ moves the data-nav-selected cursor. Enter opens. Space toggles
  // sub-issues. E expands/collapses all. A toggles assigned-to-me. H toggles
  // show-completed. V toggles the vault issues. Ctrl+C copies the identifier of the cursor row.
  // header-action buttons own their own ←/→ (capture handler below).
  useEffect(() => {
    if (!keyListenerActive) return;
    function onKey(e: KeyboardEvent) {
      const target = e.target as HTMLElement | null;
      const inField =
        target?.tagName === "INPUT" ||
        target?.tagName === "TEXTAREA" ||
        !!target?.closest(".cm-editor") ||
        target?.getAttribute("contenteditable") === "true";

      // Ctrl+C over the keyboard-cursor issue copies its identifier.
      if (e.code === "KeyC" && e.ctrlKey && !e.altKey && !e.metaKey && !e.shiftKey) {
        if (inField) return;
        if (!target?.closest("[data-focus-zone='linear']")) return;
        const sel = rootRef.current?.querySelector<HTMLElement>(
          "[data-nav-selected='true'][data-issue-copy-id]",
        );
        if (sel?.dataset.issueCopyId) {
          e.preventDefault();
          copyIssue(sel.dataset.issueCopyId);
        }
        return;
      }

      if (e.altKey || e.ctrlKey || e.shiftKey || e.metaKey) return;
      if (inField) return;
      // Bind keyboard authority to the active focus zone, not just DOM ancestry:
      // after a session switch the terminal owns focus (focusZone="terminal") but
      // this window listener would otherwise still drive nav from arrow keys
      // (BUG-21). Proceed only when the panel is the focus zone or the event
      // originated inside it.
      if (
        !target?.closest("[data-focus-zone='panel']") &&
        !target?.closest("[data-focus-zone='linear']") &&
        appStore.get(focusZoneAtom) !== "panel"
      ) return;
      if (
        target?.closest("[data-focus-zone='sidebar']") ||
        target?.closest("[role='dialog']") ||
        target?.closest("[role='listbox']")
      ) return;
      const root = rootRef.current;
      if (!root) return;
      if (target?.closest("[data-header-action]")) return;

      if (
        resolveVaultToggle({
          code: e.code,
          mods: { ctrl: e.ctrlKey, alt: e.altKey, meta: e.metaKey, shift: e.shiftKey },
          inField,
          inLinearZone: !!target?.closest("[data-focus-zone='linear']"),
        })
      ) {
        e.preventDefault();
        setShowVault((prev) => !prev);
        return;
      }

      if (e.code === "KeyA" || e.code === "KeyH" || e.code === "KeyE") {
        if (!target?.closest("[data-focus-zone='linear']")) return;
        if (e.code === "KeyA") {
          if (assignedToMe && groupBy === "state") return;
          e.preventDefault();
          setAssignedToMe((prev) => !prev);
        } else if (e.code === "KeyH") {
          e.preventDefault();
          toggleShowCompleted();
        } else {
          e.preventDefault();
          setExpandedIssueIds((prev) =>
            prev.size > 0 ? new Set() : new Set(allParentIdsRef.current),
          );
          root.focus({ preventScroll: true });
        }
        return;
      }

      const items = Array.from(root.querySelectorAll<HTMLElement>("[data-nav-item]"));
      if (items.length === 0) return;
      const selected = root.querySelector<HTMLElement>("[data-nav-selected='true']");
      const idx = selected ? items.indexOf(selected) : -1;

      if (e.code === "Space") {
        const id = selected?.dataset.issueId;
        if (id && selected?.dataset.hasSubtree !== undefined) {
          e.preventDefault();
          setExpandedIssueIds((prev) => {
            const nextSet = new Set(prev);
            if (nextSet.has(id)) nextSet.delete(id);
            else nextSet.add(id);
            return nextSet;
          });
        }
        return;
      }

      if (e.code === "ArrowUp" || e.code === "ArrowDown") {
        e.preventDefault();
        if (e.code === "ArrowUp" && idx === 0) {
          selected?.removeAttribute("data-nav-selected");
          searchRef.current?.focus();
          return;
        }
        const next = e.code === "ArrowDown"
          ? (idx === -1 ? 0 : (idx + 1) % items.length)
          : (idx === -1 ? items.length - 1 : (idx - 1 + items.length) % items.length);
        for (const item of items) item.removeAttribute("data-nav-selected");
        items[next].setAttribute("data-nav-selected", "true");
        items[next].scrollIntoView({ block: "nearest" });
        return;
      }

      if (e.code === "Enter") {
        if (idx === -1) return;
        e.preventDefault();
        items[idx].click();
        return;
      }

      if (e.code !== "ArrowLeft" && e.code !== "ArrowRight") return;
      if (!selected || selected.dataset.navExpanded === undefined) return;
      const key = selected.dataset.groupKey;
      if (!key) return;
      e.preventDefault();
      const expanded = selected.dataset.navExpanded === "true";
      if (e.code === "ArrowLeft" && expanded) toggleGroup(key);
      if (e.code === "ArrowRight" && !expanded) toggleGroup(key);
    }
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [keyListenerActive, assignedToMe, groupBy, setAssignedToMe, setShowCompleted, setShowVault, copyIssue]);

  useEffect(() => {
    if (!keyListenerActive) return;
    function onKey(e: KeyboardEvent) {
      if (!(e.ctrlKey || e.metaKey) || e.shiftKey || e.altKey || e.code !== "KeyF") return;
      const target = e.target as HTMLElement | null;
      if (!target?.closest("[data-focus-zone='panel'], [data-focus-zone='linear']")) return;
      if (target.closest("[role='dialog']") || !searchRef.current) return;
      e.preventDefault();
      e.stopPropagation();
      searchRef.current.focus();
      searchRef.current.select();
    }
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [keyListenerActive]);

  function cursorToFirstRow() {
    const root = rootRef.current;
    if (!root) return;
    searchRef.current?.blur();
    focusIfPanelZone(root);
    const first = root.querySelector<HTMLElement>("[data-nav-item]");
    if (!first) return;
    for (const item of root.querySelectorAll("[data-nav-selected]")) {
      item.removeAttribute("data-nav-selected");
    }
    first.setAttribute("data-nav-selected", "true");
    first.scrollIntoView({ block: "nearest" });
  }

  function openFirstMatch() {
    const root = rootRef.current;
    const first = root?.querySelector<HTMLElement>("[data-nav-item]:not([data-group-key])");
    if (!root || !first) return;
    // The detail takes its keys from outside text fields.
    root.focus({ preventScroll: true });
    first.click();
  }

  // ↑/↓ ladders between the filter selects and the list cursor. Rungs, top→bottom:
  // team select → project select (project view only) → search field → list. ↓ off
  // the bottom select enters the search field; ↑ off the top rung is left to the Select natively.
  // (mirrors ClickUpPanel's Select handler.)
  useEffect(() => {
    if (!keyListenerActive) return;
    function onSelectKey(e: KeyboardEvent) {
      if (e.code !== "ArrowDown" && e.code !== "ArrowUp") return;
      if (e.altKey || e.ctrlKey || e.shiftKey || e.metaKey) return;
      const root = rootRef.current;
      const target = e.target as HTMLElement | null;
      if (!root || !target) return;
      const rungs = [
        root.querySelector<HTMLElement>("#linear-team-filter"),
        root.querySelector<HTMLElement>("#linear-project-filter"),
      ].filter(Boolean) as HTMLElement[];
      const ri = rungs.indexOf(target);
      if (ri === -1) return;
      if (e.code === "ArrowDown") {
        e.preventDefault();
        e.stopPropagation();
        const below = rungs[ri + 1];
        (below ?? searchRef.current)?.focus();
      } else {
        const above = rungs[ri - 1];
        if (!above) return;
        e.preventDefault();
        e.stopPropagation();
        above.focus();
      }
    }
    window.addEventListener("keydown", onSelectKey, true);
    return () => window.removeEventListener("keydown", onSelectKey, true);
  }, [keyListenerActive]);

  // Header-action row keyboard nav: → from the team select enters the header
  // buttons; ←/→ move along them; ← from the first returns to the select.
  // Mirrors ClickUpPanel's header-nav capture handler (§10).
  useEffect(() => {
    if (!keyListenerActive) return;
    function onHeaderNav(e: KeyboardEvent) {
      if (e.code !== "ArrowLeft" && e.code !== "ArrowRight") return;
      if (e.altKey || e.ctrlKey || e.shiftKey || e.metaKey) return;
      const root = rootRef.current;
      const target = e.target as HTMLElement | null;
      if (!root || !target) return;
      const sel = root.querySelector<HTMLElement>("[role='combobox'], select");
      const onSelect = target === sel;
      const headerBtn = target.closest<HTMLElement>("[data-header-action]");
      if (!onSelect && !headerBtn) return;
      const btns = Array.from(
        root.querySelectorAll<HTMLElement>("[data-header-action]:not([disabled])"),
      );
      if (btns.length === 0) return;
      if (onSelect) {
        if (e.code !== "ArrowRight") return;
        e.preventDefault();
        e.stopPropagation();
        btns[0].focus();
        return;
      }
      e.preventDefault();
      e.stopPropagation();
      const i = btns.indexOf(headerBtn!);
      if (e.code === "ArrowRight") btns[Math.min(i + 1, btns.length - 1)]?.focus();
      else if (i <= 0) sel?.focus();
      else btns[i - 1]?.focus();
    }
    window.addEventListener("keydown", onHeaderNav, true);
    return () => window.removeEventListener("keydown", onHeaderNav, true);
  }, [keyListenerActive]);

  const isLoading = syncStatus?.state === "syncing" && !syncStatus.baselineDone;

  if (syncStatus?.state === "needs_team") {
    return (
      <div className="flex h-full flex-col items-center justify-center gap-3 px-6" data-focus-zone="linear">
        <p className="text-xs text-muted-foreground text-center">
          Select which Linear teams to sync in Settings → Linear.
        </p>
      </div>
    );
  }

  return (
    <TooltipProvider delay={0}>
      <div ref={rootRef} tabIndex={-1} className="flex h-full flex-col outline-none" data-focus-zone="linear">

        {/* Header: team selector + sort pickers + filter toggles */}
        <div className="flex shrink-0 items-center gap-1.5 border-b border-border/50 px-2 py-1.5">
          <Select
            id="linear-team-filter"
            value={teamFilter ?? ""}
            onValueChange={(v) => setTeamFilter(v === "" ? null : v)}
            options={[{ value: "", label: "Todos" }, ...teams.map((t) => ({ value: t.id, label: t.name }))]}
            className="h-6 w-auto min-w-28 flex-1 px-2 py-0 text-[11px]"
          />

          <Tooltip>
            <TooltipTrigger
              render={
                <button
                  type="button"
                  data-header-action
                  onClick={() => void invoke("linear_sync_now").catch(() => {})}
                  disabled={syncStatus?.state === "syncing" || syncStatus?.state === "no_key"}
                  aria-label="Sync from Linear"
                  className="flex size-6 shrink-0 items-center justify-center rounded text-muted-foreground transition-colors hover:bg-secondary/60 hover:text-foreground disabled:opacity-40 disabled:hover:bg-transparent disabled:hover:text-muted-foreground"
                />
              }
            >
              <RefreshCw size={12} className={syncStatus?.state === "syncing" ? "animate-spin" : undefined} />
            </TooltipTrigger>
            <TooltipContent side="bottom">
              {syncStatus?.state === "syncing" ? "Syncing…" : "Sync from Linear"}
            </TooltipContent>
          </Tooltip>

          <span className="mx-0.5 h-4 w-px shrink-0 bg-border" aria-hidden />

          {/* Sort: one icon per field (click active field to flip dir) + reset-to-default */}
          {SORT_FIELDS.map(({ field, label, Icon }) => {
            const active = sort.field === field;
            return (
              <Tooltip key={field}>
                <TooltipTrigger
                  render={
                    <button
                      type="button"
                      data-header-action
                      aria-label={`Sort by ${label}`}
                      aria-pressed={active}
                      onClick={() =>
                        setSort(
                          active
                            ? { field, dir: sort.dir === "asc" ? "desc" : "asc" }
                            : { field, dir: defaultDirFor(field) },
                        )
                      }
                      className={`flex size-6 shrink-0 items-center justify-center rounded transition-colors ${
                        active
                          ? "bg-primary/10 text-primary"
                          : "text-muted-foreground hover:bg-secondary/60 hover:text-foreground"
                      }`}
                    />
                  }
                >
                  {active ? (
                    <span className="flex items-center gap-px">
                      <Icon size={12} />
                      {sort.dir === "asc" ? <ArrowUp size={9} /> : <ArrowDown size={9} />}
                    </span>
                  ) : (
                    <Icon size={13} />
                  )}
                </TooltipTrigger>
                <TooltipContent side="bottom">
                  {`Sort by ${label.toLowerCase()}${active ? (sort.dir === "asc" ? " · asc" : " · desc") : ""}`}
                </TooltipContent>
              </Tooltip>
            );
          })}

          <Tooltip>
            <TooltipTrigger
              render={
                <button
                  type="button"
                  data-header-action
                  onClick={() => {
                    setSort({ field: "updated", dir: "desc" });
                    rootRef.current?.focus({ preventScroll: true });
                  }}
                  disabled={isDefaultSort}
                  aria-label="Reset sort to default"
                  className="flex size-6 shrink-0 items-center justify-center rounded text-muted-foreground transition-colors hover:bg-secondary/60 hover:text-foreground disabled:opacity-30 disabled:hover:bg-transparent disabled:hover:text-muted-foreground"
                />
              }
            >
              <RotateCcw size={12} />
            </TooltipTrigger>
            <TooltipContent side="bottom">Reset sort (Updated · desc)</TooltipContent>
          </Tooltip>

          <span className="mx-0.5 h-4 w-px shrink-0 bg-border" aria-hidden />

          <Tooltip>
            <TooltipTrigger
              render={
                <button
                  type="button"
                  data-header-action
                  onClick={toggleExpandAll}
                  aria-label={allExpanded ? "Collapse all sub-issues" : "Expand all sub-issues"}
                  className="flex size-6 shrink-0 items-center justify-center rounded text-muted-foreground transition-colors hover:bg-secondary/60 hover:text-foreground"
                />
              }
            >
              {allExpanded ? <ChevronsDownUp size={13} /> : <ChevronsUpDown size={13} />}
            </TooltipTrigger>
            <TooltipContent side="bottom">
              {allExpanded ? "Collapse all sub-issues (E)" : "Expand all sub-issues (E)"}
            </TooltipContent>
          </Tooltip>

          <Tooltip>
            <TooltipTrigger
              render={
                <button
                  type="button"
                  data-header-action
                  onClick={() => {
                    if (activeView === "mine") return;
                    setAssignedToMe((prev) => !prev);
                  }}
                  disabled={activeView === "mine"}
                  aria-label="Assigned to me"
                  aria-pressed={assignedToMe}
                  className={`flex size-6 shrink-0 items-center justify-center rounded transition-colors disabled:cursor-default disabled:opacity-40 disabled:hover:bg-transparent ${
                    assignedToMe
                      ? "bg-primary/10 text-primary"
                      : "text-muted-foreground hover:bg-secondary/60 hover:text-foreground"
                  }`}
                />
              }
            >
              <UserCheck size={13} />
            </TooltipTrigger>
            <TooltipContent side="bottom">
              {activeView === "mine" ? "Assigned to me — locked in My issues" : "Assigned to me (A)"}
            </TooltipContent>
          </Tooltip>

          <Tooltip>
            <TooltipTrigger
              render={
                <button
                  type="button"
                  data-header-action
                  onClick={toggleShowCompleted}
                  aria-label="Expand completed / canceled"
                  aria-pressed={showCompleted}
                  className={`flex size-6 shrink-0 items-center justify-center rounded text-[10px] font-medium transition-colors ${
                    showCompleted
                      ? "bg-primary/10 text-primary"
                      : "text-muted-foreground hover:bg-secondary/60 hover:text-foreground"
                  }`}
                />
              }
            >
              <AlignLeft size={13} />
            </TooltipTrigger>
            <TooltipContent side="bottom">Expand completed / canceled (H)</TooltipContent>
          </Tooltip>

          <Tooltip>
            <TooltipTrigger
              render={
                <button
                  type="button"
                  data-header-action
                  onClick={() => setShowVault((prev) => !prev)}
                  aria-label="Show vault issues"
                  aria-pressed={showVault}
                  className={`flex size-6 shrink-0 items-center justify-center rounded transition-colors ${
                    showVault
                      ? "bg-primary/10 text-primary"
                      : "text-muted-foreground hover:bg-secondary/60 hover:text-foreground"
                  }`}
                />
              }
            >
              <Archive size={13} />
            </TooltipTrigger>
            <TooltipContent side="bottom">Show vault issues (V)</TooltipContent>
          </Tooltip>

          <div className="relative" ref={statePopoverRef}>
            <Tooltip>
              <TooltipTrigger
                render={
                  <button
                    ref={stateTriggerRef}
                    type="button"
                    data-header-action
                    onClick={() => setStatePopoverOpen((prev) => !prev)}
                    onKeyDown={(e) => {
                      if (e.key !== "ArrowDown") return;
                      e.preventDefault();
                      e.stopPropagation();
                      if (!statePopoverOpen) setStatePopoverOpen(true);
                      else stateListRef.current?.querySelector<HTMLElement>("[role='option']")?.focus();
                    }}
                    aria-label="Filter by state"
                    aria-haspopup="listbox"
                    aria-expanded={statePopoverOpen}
                    aria-pressed={hiddenStateCount > 0}
                    className={`flex size-6 shrink-0 items-center justify-center rounded transition-colors ${
                      hiddenStateCount > 0
                        ? "bg-primary/10 text-primary"
                        : "text-muted-foreground hover:bg-secondary/60 hover:text-foreground"
                    }`}
                  />
                }
              >
                <ListFilter size={13} />
              </TooltipTrigger>
              <TooltipContent side="bottom">
                {hiddenStateCount > 0
                  ? `States: ${hiddenStateCount} folded`
                  : "Filter by state"}
              </TooltipContent>
            </Tooltip>

            {statePopoverOpen && stateOptions.length > 0 && (
              <div
                ref={stateListRef}
                role="listbox"
                aria-label="Filter by state"
                aria-multiselectable
                tabIndex={-1}
                onKeyDown={onStateListKeyDown}
                className="absolute right-0 top-full z-50 mt-1 min-w-48 max-w-64 overflow-hidden rounded-md border border-border bg-popover shadow-md outline-none"
              >
                <div className="flex items-center justify-between border-b border-border/50 px-2 py-1">
                  <span className="text-[10px] font-medium text-muted-foreground">States</span>
                  {hiddenStates.size > 0 && (
                    <button
                      type="button"
                      tabIndex={-1}
                      onClick={() => {
                        clearStatePeeks(hiddenStates);
                        setHiddenStates(new Set());
                      }}
                      className="text-[10px] text-muted-foreground hover:text-foreground"
                    >
                      Unfold all
                    </button>
                  )}
                </div>
                <div className="max-h-64 overflow-y-auto">
                  {stateOptions.map((opt) => {
                    const shown = !hiddenStates.has(opt.key);
                    return (
                      <button
                        key={opt.key}
                        type="button"
                        role="option"
                        aria-selected={shown}
                        tabIndex={-1}
                        onClick={() => toggleStateHidden(opt.key)}
                        className={`flex w-full items-center gap-1.5 bg-secondary/40 px-3 py-1.5 text-left text-[11px] font-medium text-foreground/70 outline-none transition-colors hover:bg-secondary/60 focus:bg-accent focus:text-accent-foreground ${shown ? "" : "opacity-40"}`}
                      >
                        <LinearStatusIcon stateType={opt.stateType} color={opt.color} size={13} className="shrink-0" />
                        <span className="truncate">{opt.name}</span>
                      </button>
                    );
                  })}
                </div>
              </div>
            )}
          </div>

          {/* Label filter: popover button + inline clear */}
          <div className="relative" ref={labelPopoverRef}>
            <Tooltip>
              <TooltipTrigger
                render={
                  <button
                    ref={labelTriggerRef}
                    type="button"
                    data-header-action
                    onClick={() => setLabelPopoverOpen((prev) => !prev)}
                    onKeyDown={(e) => {
                      // ArrowDown opens the popover (or dives into an open one);
                      // the auto-focus effect lands on the first option.
                      if (e.code !== "ArrowDown") return;
                      e.preventDefault();
                      e.stopPropagation();
                      if (!labelPopoverOpen) setLabelPopoverOpen(true);
                      else labelListRef.current?.querySelector<HTMLElement>("[role='option']")?.focus();
                    }}
                    aria-label="Filter by label"
                    aria-haspopup="listbox"
                    aria-expanded={labelPopoverOpen}
                    aria-pressed={labelFilter.size > 0}
                    className={`flex size-6 shrink-0 items-center justify-center rounded transition-colors ${
                      labelFilter.size > 0
                        ? "bg-primary/10 text-primary"
                        : "text-muted-foreground hover:bg-secondary/60 hover:text-foreground"
                    }`}
                  />
                }
              >
                <Tag size={13} />
              </TooltipTrigger>
              <TooltipContent side="bottom">
                {labelFilter.size > 0 ? `Filter: ${labelFilter.size} label${labelFilter.size === 1 ? "" : "s"}` : "Filter by label"}
              </TooltipContent>
            </Tooltip>

            {labelFilter.size > 0 && (
              <Tooltip>
                <TooltipTrigger
                  render={
                    <button
                      type="button"
                      data-header-action
                      onClick={() => setLabelFilter(new Set())}
                      aria-label="Clear label filter"
                      className="absolute -right-1 -top-1 flex size-3 items-center justify-center rounded-full bg-primary text-[7px] text-primary-foreground"
                    />
                  }
                >
                  <X size={6} />
                </TooltipTrigger>
                <TooltipContent side="bottom">Clear label filter</TooltipContent>
              </Tooltip>
            )}

            {labelPopoverOpen && allLabels.length > 0 && (
              <div
                ref={labelListRef}
                role="listbox"
                aria-label="Filter by label"
                aria-multiselectable
                tabIndex={-1}
                onKeyDown={onLabelListKeyDown}
                className="absolute right-0 top-full z-50 mt-1 min-w-40 max-w-56 rounded-md border border-border bg-popover shadow-md outline-none"
              >
                <div className="flex items-center justify-between border-b border-border/50 px-2 py-1">
                  <span className="text-[10px] font-medium text-muted-foreground">Labels</span>
                  {labelFilter.size > 0 && (
                    <button
                      type="button"
                      tabIndex={-1}
                      onClick={() => setLabelFilter(new Set())}
                      className="text-[10px] text-muted-foreground hover:text-foreground"
                    >
                      Clear
                    </button>
                  )}
                </div>
                <div className="max-h-48 overflow-y-auto py-0.5">
                  {allLabels.map((label) => {
                    const active = labelFilter.has(label.id);
                    return (
                      <button
                        key={label.id}
                        type="button"
                        role="option"
                        aria-selected={active}
                        tabIndex={-1}
                        onClick={() => toggleLabelFilter(label.id)}
                        className={`flex w-full items-center gap-2 px-2 py-1 text-left text-[11px] outline-none transition-colors hover:bg-secondary/50 focus:bg-accent focus:text-accent-foreground ${active ? "text-foreground" : "text-muted-foreground"}`}
                      >
                        <span
                          className="size-2 shrink-0 rounded-full"
                          style={{ background: label.color ?? "var(--color-muted-foreground)" }}
                        />
                        <span className="flex-1 truncate">{label.name}</span>
                        {active && <span className="shrink-0 text-[9px] text-primary">✓</span>}
                      </button>
                    );
                  })}
                </div>
              </div>
            )}
          </div>
        </div>

        {/* View chip strip */}
        <div className="flex shrink-0 items-center gap-1 border-b border-border/50 px-2 py-1.5">
          {VIEW_ORDER.map((view) => (
            <Tooltip key={view}>
              <TooltipTrigger
                render={
                  <button
                    type="button"
                    onClick={() => selectView(view)}
                    aria-pressed={activeView === view}
                    className={`flex shrink-0 items-center rounded-full px-2.5 py-0.5 text-[11px] whitespace-nowrap transition-colors ${
                      activeView === view
                        ? "bg-secondary text-foreground"
                        : "text-muted-foreground hover:bg-secondary/50 hover:text-foreground/80"
                    }`}
                  />
                }
              >
                {VIEW_LABEL[view]}
              </TooltipTrigger>
              <TooltipContent side="bottom" className="text-[10px]">{`${VIEW_LABEL[view]} (Shift+←/→)`}</TooltipContent>
            </Tooltip>
          ))}
        </div>

        {/* Project filter select — only visible in the project view when projects are loaded */}
        {activeView === "project" && projects.length > 0 && (
          <div className="flex shrink-0 items-center gap-1.5 border-b border-border/50 px-2 py-1.5">
            <Select
              id="linear-project-filter"
              value={projectFilter ?? ""}
              onValueChange={(v) => setProjectFilter(v === "" ? null : v)}
              options={[{ value: "", label: "Todos" }, ...projects.map((p) => ({ value: p.id, label: p.name }))]}
              className="h-6 w-auto min-w-28 flex-1 px-2 py-0 text-[11px]"
            />
          </div>
        )}

        <TrackerSearchField
          ref={searchRef}
          value={query}
          onChange={setQuery}
          label="Search issues"
          onUp={() =>
            (
              rootRef.current?.querySelector<HTMLElement>("#linear-project-filter") ??
              rootRef.current?.querySelector<HTMLElement>("#linear-team-filter")
            )?.focus()
          }
          onDown={cursorToFirstRow}
          onEnter={openFirstMatch}
          onLeave={() => rootRef.current?.focus({ preventScroll: true })}
        />

        {showVault && !vaultConfigured && (
          <div className="shrink-0 border-b border-border/50 bg-secondary/30 px-3 py-1 text-[10px] text-muted-foreground">
            Set an Obsidian vault in Settings to show vault issues.
          </div>
        )}

        {showVault && vaultConfigured && vaultError && (
          <div
            role="alert"
            className="shrink-0 border-b border-border/50 bg-destructive/10 px-3 py-1 text-[10px] text-red-400"
          >
            {vaultError}
          </div>
        )}

        {syncStatus?.state === "error" && syncStatus.error && (
          <Tooltip>
            <TooltipTrigger
              render={<div className="shrink-0 truncate bg-destructive/10 px-3 py-1 text-[10px] text-red-400" />}
            >
              Sync error: {syncStatus.error}
            </TooltipTrigger>
            <TooltipContent side="bottom" className="max-w-xs">{syncStatus.error}</TooltipContent>
          </Tooltip>
        )}

        <div className="min-h-0 flex-1 overflow-y-auto" data-scrollable>
          {isLoading ? (
            <div className="flex h-full flex-col items-center justify-center gap-2 px-6">
              <ProgressBar className="max-w-32" />
              <span className="text-[11px] text-muted-foreground">Syncing…</span>
            </div>
          ) : visibleCount === 0 ? (
            <div className="flex h-full items-center justify-center">
              <span className="text-xs text-muted-foreground">
                {syncStatus?.lastSync == null
                  ? "Waiting for the first sync…"
                  : searching
                    ? `No issues match "${query.trim()}"`
                    : "No issues"}
              </span>
            </div>
          ) : (
            groups.map((group) => (
              <LinearGroupSection
                key={group.key}
                group={group}
                expanded={searching || !isGroupFolded(group.key, group.state, foldCtx)}
                searching={searching}
                onToggle={() => toggleGroup(group.key)}
                foldCtx={foldCtx}
                onToggleGroup={toggleGroup}
                expandedIssueIds={expandedIssueIds}
                onToggleIssue={toggleIssueExpand}
                childMap={childMap}
                onOpen={(id) => setDetailIssueId(id)}
                onOpenVault={(row) =>
                  workspaceId &&
                  openVaultDetail({ workspaceId, projectDir: row.vault.projectDir, id: row.id })
                }
                onOpenVaultObsidian={(row) =>
                  workspaceId &&
                  openVaultInObsidian({ workspaceId, projectDir: row.vault.projectDir, id: row.id })
                }
                onOpenVaultTab={(row) =>
                  workspaceId &&
                  openVaultTab({ workspaceId, projectDir: row.vault.projectDir, id: row.id }, row.title)
                }
                copyIssue={copyIssue}
                allIssues={issues}
              />
            ))
          )}
        </div>
        {!isLoading && visibleCount > 0 && keyListenerActive && <PanelHintFooter hints={[...linearHints({ showVault }), { keys: ["ctrl+f"], label: "search" }]} />}
      </div>
    </TooltipProvider>
  );
}

function subGroupKey(groupKey: string, stateKey: string): string {
  return `${groupKey}|state:${stateKey || "none"}`;
}

function LinearGroupSection({
  group,
  expanded,
  onToggle,
  searching,
  foldCtx,
  onToggleGroup,
  expandedIssueIds,
  onToggleIssue,
  childMap,
  onOpen,
  onOpenVault,
  onOpenVaultObsidian,
  onOpenVaultTab,
  copyIssue,
  allIssues,
}: {
  group: IssueGroup;
  expanded: boolean;
  onToggle: () => void;
  searching: boolean;
  foldCtx: FoldContext;
  onToggleGroup: (key: string) => void;
  expandedIssueIds: ReadonlySet<string>;
  onToggleIssue: (issueId: string) => void;
  childMap: ReadonlyMap<string, IssueView[]>;
  onOpen: (issueId: string) => void;
  onOpenVault: (row: VaultRow) => void;
  onOpenVaultObsidian: (row: VaultRow) => void;
  onOpenVaultTab: (row: VaultRow) => void;
  copyIssue: (identifier: string) => void;
  allIssues: readonly IssueView[];
}) {

  // Render an issue and (when expanded) its full sub-issue tree, recursively.
  // `seen` guards malformed parent cycles (§9 canon).
  function renderNode(issue: PanelRow, depth: number, seen: ReadonlySet<string>): React.ReactNode {
    if (isVaultRow(issue)) {
      return (
        <VaultIssueRow
          key={`vault:${issue.id}`}
          row={issue}
          selected={false}
          onOpen={() => onOpenVault(issue)}
          onOpenObsidian={() => onOpenVaultObsidian(issue)}
          onOpenTab={() => onOpenVaultTab(issue)}
        />
      );
    }
    const children = seen.has(issue.id) ? [] : (childMap.get(issue.id) ?? []);
    const hasChildren = children.length > 0;
    const issueExpanded = expandedIssueIds.has(issue.id);
    const nextSeen = hasChildren ? new Set([...seen, issue.id]) : seen;
    return (
      <div key={issue.id}>
        <LinearIssueRow
          issue={issue}
          depth={depth}
          hasChildren={hasChildren}
          expanded={issueExpanded}
          onToggleExpand={() => onToggleIssue(issue.id)}
          onOpen={onOpen}
          copyIssue={copyIssue}
          allIssues={allIssues}
        />
        {hasChildren && issueExpanded && children.map((c) => renderNode(c, depth + 1, nextSeen))}
      </div>
    );
  }

  return (
    <div>
      <GroupHeader
        groupKey={group.key}
        label={group.label}
        stateType={group.stateType}
        color={group.color}
        count={group.issues.length}
        expanded={expanded}
        onToggle={onToggle}
      />
      {expanded && !group.stateSubGroups && group.issues.map((issue) => renderNode(issue, 0, new Set<string>()))}
      {expanded && group.stateSubGroups?.map((sub) => {
        const subKey = subGroupKey(group.key, sub.key);
        const subExpanded = searching || !isGroupFolded(subKey, sub.state, foldCtx);
        return (
          <div key={subKey}>
            <GroupHeader
              groupKey={subKey}
              label={sub.label}
              stateType={sub.stateType}
              color={sub.color}
              count={sub.issues.length}
              expanded={subExpanded}
              onToggle={() => onToggleGroup(subKey)}
              nested
            />
            {subExpanded && sub.issues.map((issue) => renderNode(issue, 0, new Set<string>()))}
          </div>
        );
      })}
    </div>
  );
}

function GroupHeader({
  groupKey,
  label,
  stateType,
  color,
  count,
  expanded,
  onToggle,
  nested = false,
}: {
  groupKey: string;
  label: string;
  stateType: string | null;
  color: string | null;
  count: number;
  expanded: boolean;
  onToggle: () => void;
  nested?: boolean;
}) {
  return (
    <button
      type="button"
      data-nav-item
      data-nav-expanded={expanded}
      data-group-key={groupKey}
      onClick={onToggle}
      className={`flex w-full items-center gap-1.5 bg-secondary/40 py-1.5 text-left text-[11px] font-medium text-foreground/70 transition-colors hover:bg-secondary/60 ${nested ? "pl-5 pr-3" : "px-3"}`}
    >
      {expanded
        ? <ChevronDown size={11} className="shrink-0 text-muted-foreground" />
        : <ChevronRight size={11} className="shrink-0 text-muted-foreground" />
      }
      {stateType ? (
        <LinearStatusIcon stateType={stateType} color={color} size={13} className="shrink-0" title={label} />
      ) : color ? (
        <span className="size-1.5 shrink-0 rounded-full" style={{ background: color }} />
      ) : null}
      <span className="truncate">{label}</span>
      <span className="tabular-nums text-muted-foreground/50">{count}</span>
    </button>
  );
}

function AssigneeAvatarSmall({ name, avatarUrl }: { name: string; avatarUrl?: string }) {
  const [imgFailed, setImgFailed] = useState(false);
  if (avatarUrl && !imgFailed) {
    return (
      <Tooltip>
        <TooltipTrigger
          render={
            <img
              src={avatarUrl}
              alt={name}
              width={14}
              height={14}
              onError={() => setImgFailed(true)}
              className="size-3.5 shrink-0 rounded-full object-cover"
            />
          }
        />
        <TooltipContent side="bottom">{name}</TooltipContent>
      </Tooltip>
    );
  }
  return (
    <Tooltip>
      <TooltipTrigger
        render={
          <span className="flex size-3.5 shrink-0 items-center justify-center rounded-full bg-secondary text-[7px] font-medium text-foreground/70" />
        }
      >
        {name.slice(0, 2).toUpperCase()}
      </TooltipTrigger>
      <TooltipContent side="bottom">{name}</TooltipContent>
    </Tooltip>
  );
}

/// One row-level verb affordance (mirrors ClickUpPanel's RowAction): a
/// span[role=button] because the row itself is a <button> (nested buttons are
/// invalid HTML), with the delay-0 tooltip the panel already provides.
function RowAction({
  label,
  onClick,
  active = false,
  children,
}: {
  label: string;
  onClick: () => void;
  active?: boolean;
  children: React.ReactNode;
}) {
  return (
    <Tooltip>
      <TooltipTrigger
        render={
          <span
            role="button"
            tabIndex={-1}
            aria-label={label}
            onClick={(e) => {
              e.stopPropagation();
              onClick();
            }}
            className={`flex size-4 shrink-0 items-center justify-center rounded transition-colors ${
              active
                ? "text-primary hover:bg-secondary/60"
                : "text-muted-foreground hover:bg-secondary/60 hover:text-foreground"
            }`}
          />
        }
      >
        {children}
      </TooltipTrigger>
      <TooltipContent side="bottom" className="text-[10px]">{label}</TooltipContent>
    </Tooltip>
  );
}

function LinearIssueRow({
  issue,
  depth = 0,
  hasChildren = false,
  expanded = false,
  onToggleExpand,
  onOpen,
  copyIssue,
  allIssues,
}: {
  issue: IssueView;
  depth?: number;
  hasChildren?: boolean;
  expanded?: boolean;
  onToggleExpand?: () => void;
  onOpen: (issueId: string) => void;
  copyIssue: (identifier: string) => void;
  allIssues: readonly IssueView[];
}) {
  const priorityStr = linearPriorityStr(issue.priority);
  const now = Date.now();
  // dueDate from backend is epoch seconds; multiply by 1000 to compare with Date.now() (ms).
  const overdue = issue.dueDate != null && issue.dueDate * 1000 < now && !isClosedState(issue);

  // Sub-issue progress: count children from the full pool (not filtered).
  const subIssueTotal = allIssues.filter((i) => i.parentId === issue.id).length;
  const subIssueDone = allIssues.filter((i) => i.parentId === issue.id && isClosedState(i)).length;

  // Issue → agent verbs, read per-row (cheap derived atoms) so the prop chain
  // through the group/tree stays untouched. Reveal mirrors ClickUpPanel: the
  // trailing meta yields on hover / keyboard-cursor, the buttons take its place.
  const boundIssueId = useAtomValue(activeSessionLinearIssueAtom);
  const pinnedIssueIds = useAtomValue(activeSessionLinearPinsAtom);
  const openIssueTab = useSetAtom(openLinearIssueTabAction);
  const requestSend = useSetAtom(requestSendIssueAction);
  const spawnWorktree = useSetAtom(spawnWorktreeWithIssueAction);
  const togglePin = useSetAtom(togglePinIssueAction);
  const requestBind = useSetAtom(requestBindIssueAction);
  const reinject = useSetAtom(reinjectIssueAction);
  const pinned = pinnedIssueIds.includes(issue.id);
  const bound = issue.id === boundIssueId;
  const [closedOutSet, setClosedOut] = useAtom(linearClosedOutAtom);
  const closedOut = closedOutSet.has(issue.id);
  const [overlay, setOverlay] = useAtom(linearOverlayAtom);
  const addToast = useSetAtom(toastsAtom);
  const setDuplicateRequest = useSetAtom(linearDuplicateRequestAtom);
  const [pickerOpen, setPickerOpen] = useState(false);
  const [stateOptions, setStateOptions] = useState<WorkflowStateView[]>([]);
  const [statesLoading, setStatesLoading] = useState(false);
  const resolvedStatesRef = useRef(false);

  // Lazy-load team states when the picker opens for the first time.
  useEffect(() => {
    if (!pickerOpen || resolvedStatesRef.current) return;
    resolvedStatesRef.current = true;
    setStatesLoading(true);
    invoke<WorkflowStateView[]>("linear_read_team_states", { teamId: issue.teamId })
      .then(setStateOptions)
      .catch(() => {})
      .finally(() => setStatesLoading(false));
  }, [pickerOpen, issue.teamId]);

  function handleStateChange(stateId: string) {
    if (stateId === issue.stateId) return;
    setLinearOverlayEntry(setOverlay, issue.id, "state", stateId);
    invoke("linear_set_issue_state", { issueId: issue.id, stateId }).catch((err) => {
      clearLinearOverlayEntry(setOverlay, issue.id, "state");
      // Linear rejects a move into a Duplicate-typed state until we record
      // which issue this duplicates — open the picker instead of erroring out.
      if (/duplicate relation/i.test(String(err))) {
        setDuplicateRequest({ issueId: issue.id, teamId: issue.teamId, stateId });
        return;
      }
      addToast({ message: "State change failed", description: String(err), type: "error" });
    });
  }

  // Apply overlay: resolve the displayed state from the overlay or mirror.
  const overlayEntry = overlay[`${issue.id}:state`];
  const displayStateId = overlayEntry !== undefined ? (overlayEntry.value ?? issue.stateId) : issue.stateId;
  const pendingState = overlayEntry !== undefined;
  const resolvedState = stateOptions.find((s) => s.id === displayStateId);
  const displayStateType = resolvedState?.type ?? issue.stateType;
  const displayStateColor = resolvedState?.color ?? issue.stateColor;
  const displayStateName = resolvedState?.name ?? issue.stateName;

  async function handleUncloseOut() {
    try {
      await invoke("linear_unmark_closed_out", { issueId: issue.id });
      setClosedOut((prev) => {
        const next = new Set(prev);
        next.delete(issue.id);
        return next;
      });
    } catch {
      // Badge stays — silently ignore.
    }
  }

  // Detail indicators (mirror data only): a non-empty body = has description;
  // an inline image / Linear upload reference in the body = has attachment
  // (Linear's native attachments aren't mirrored — they live in the detail's
  // live fetch — so "attachment" here means content embedded in the body, which
  // is exactly what the user sees as an attachment in an issue).
  const desc = issue.description?.trim();
  const hasDescription = !!desc && desc.length > 0;
  const hasAttachment =
    !!desc && (desc.includes("![") || desc.includes("uploads.linear.app"));

  return (
    <button
      type="button"
      data-nav-item
      data-issue-id={issue.id}
      data-issue-copy-id={issue.identifier ?? issue.id}
      data-has-subtree={hasChildren ? "true" : undefined}
      onClick={() => onOpen(issue.id)}
      style={{ paddingLeft: 12 + depth * 16 }}
      className="group flex w-full items-center gap-1.5 py-1 pr-3 text-left transition-colors hover:bg-secondary/40"
    >
      {/* Chevron slot: same-width spacer keeps columns aligned (§9) */}
      {hasChildren ? (
        <span
          role="button"
          tabIndex={-1}
          aria-label={expanded ? "Collapse sub-issues" : "Expand sub-issues"}
          onClick={(e) => {
            e.stopPropagation();
            onToggleExpand?.();
          }}
          className="flex size-3.5 shrink-0 items-center justify-center rounded text-muted-foreground hover:bg-secondary/60 hover:text-foreground"
        >
          {expanded ? <ChevronDown size={11} /> : <ChevronRight size={11} />}
        </span>
      ) : (
        <span className="w-3.5 shrink-0" aria-hidden />
      )}

      <PriorityIcon priority={priorityStr} size={12} className="shrink-0" />
      {/* Stop-propagation wrapper keeps the picker's inner button from triggering row open */}
      <span
        className="shrink-0"
        onClick={(e) => e.stopPropagation()}
        onKeyDown={(e) => e.stopPropagation()}
      >
        <StatePicker
          currentStateId={displayStateId ?? undefined}
          currentStateName={displayStateName}
          currentStateType={displayStateType}
          currentStateColor={displayStateColor}
          states={stateOptions}
          loading={statesLoading}
          onSelect={handleStateChange}
          pending={pendingState}
          open={pickerOpen}
          onOpenChange={setPickerOpen}
        />
      </span>

      {/* Copyable identifier — click copies (§12); Ctrl+C on the cursor row also copies */}
      {(issue.identifier ?? issue.id) && (
        <Tooltip>
          <TooltipTrigger
            render={
              <span
                role="button"
                tabIndex={-1}
                aria-label="Copy issue ID"
                onClick={(e) => {
                  e.stopPropagation();
                  copyIssue(issue.identifier ?? issue.id);
                }}
                className="shrink-0 font-mono text-[10px] tabular-nums text-muted-foreground/60 transition-colors hover:text-foreground"
              />
            }
          >
            {issue.identifier ?? issue.id}
          </TooltipTrigger>
          <TooltipContent side="bottom" className="text-[10px]">Copy issue ID</TooltipContent>
        </Tooltip>
      )}

      <Tooltip>
        <TooltipTrigger
          render={<span tabIndex={-1} className="min-w-0 flex-1 truncate text-left text-[11px] text-foreground/80" />}
        >
          {issue.title}
        </TooltipTrigger>
        <TooltipContent side="bottom" className="max-w-xs text-[10px]">{issue.title}</TooltipContent>
      </Tooltip>

      {/* Trailing meta: detail/attachment indicators, sub-issue progress, labels,
          estimate, due, assignee avatar. Stays visible on hover (the title
          truncates to make room for the verb buttons — ClickUp parity; labels
          are never hidden). */}
      <span className="flex shrink-0 items-center gap-1">
        {/* Closed-out badge + un-close-out affordance */}
        {closedOut && (
          <Tooltip>
            <TooltipTrigger
              render={
                <span
                  role="button"
                  tabIndex={-1}
                  aria-label="Unmark closed out"
                  onClick={(e) => {
                    e.stopPropagation();
                    void handleUncloseOut();
                  }}
                  className="shrink-0 cursor-pointer rounded-full bg-green-500/15 px-1.5 text-[9px] font-medium text-green-400 hover:bg-red-500/15 hover:text-red-400"
                />
              }
            >
              done
            </TooltipTrigger>
            <TooltipContent side="bottom" className="text-[10px]">Closed out — click to unmark</TooltipContent>
          </Tooltip>
        )}
        {/* Detail indicators: description + attachment (mirror-derived) */}
        {hasDescription && (
          <AlignLeft size={10} className="shrink-0 text-muted-foreground/50" aria-label="Has description" />
        )}
        {hasAttachment && (
          <Paperclip size={10} className="shrink-0 text-muted-foreground/50" aria-label="Has attachment" />
        )}
        {/* Sub-issue progress: N/M when this issue has children */}
        {subIssueTotal > 0 && (
          <Tooltip>
            <TooltipTrigger
              render={
                <span className="shrink-0 text-[9px] tabular-nums text-muted-foreground/60" />
              }
            >
              {subIssueDone}/{subIssueTotal}
            </TooltipTrigger>
            <TooltipContent side="bottom" className="text-[10px]">
              {subIssueDone} of {subIssueTotal} sub-issues done
            </TooltipContent>
          </Tooltip>
        )}

        {/* Label chips (up to 2) */}
        {issue.labels.slice(0, 2).map((label) => (
          <span
            key={label.id}
            className="max-w-16 shrink-0 truncate rounded-full px-1.5 text-[9px] leading-4"
            style={{
              background: label.color ? `${label.color}33` : "var(--color-secondary)",
              color: label.color ?? "var(--color-secondary-foreground)",
            }}
          >
            {label.name}
          </span>
        ))}

        {/* Estimate chip — maps to t-shirt label when team uses tShirt estimation */}
        {issue.estimate != null && (() => {
          const TSHIRT: Record<number, string> = { 1: "XS", 2: "S", 3: "M", 4: "L", 5: "XL", 6: "XXL" };
          const isTshirt = issue.estimationType === "tShirt";
          const label = isTshirt ? (TSHIRT[issue.estimate] ?? String(issue.estimate)) : String(issue.estimate);
          const tooltip = isTshirt ? `${label} (size)` : `${issue.estimate} points`;
          return (
            <Tooltip>
              <TooltipTrigger
                render={
                  <span className="flex size-3.5 shrink-0 items-center justify-center rounded bg-secondary text-[9px] font-semibold tabular-nums text-muted-foreground" />
                }
              >
                {label}
              </TooltipTrigger>
              <TooltipContent side="bottom" className="text-[10px]">{tooltip}</TooltipContent>
            </Tooltip>
          );
        })()}

        {/* Due date */}
        {issue.dueDate != null && (
          <span
            className={`shrink-0 text-[9px] tabular-nums ${overdue ? "text-red-400" : "text-muted-foreground/60"}`}
          >
            {formatDueDate(issue.dueDate)}
          </span>
        )}

        {/* Assignee avatar */}
        {issue.assigneeName && (
          <AssigneeAvatarSmall name={issue.assigneeName} avatarUrl={issue.assigneeAvatarUrl} />
        )}
      </span>

      <span className={ROW_ACTIONS_CLASS}>
        <RowAction label={LINEAR_ACTION_LABELS.openAsTab} onClick={() => openIssueTab(issue.id)}>
          <PanelRight size={10} />
        </RowAction>
        <RowAction label={LINEAR_ACTION_LABELS.send} onClick={() => requestSend(issue.id)}>
          <Send size={10} />
        </RowAction>
        <RowAction label={LINEAR_ACTION_LABELS.spawn} onClick={() => void spawnWorktree(issue.id)}>
          <GitBranchPlus size={10} />
        </RowAction>
        <RowAction
          label={pinned ? LINEAR_ACTION_LABELS.unpin : LINEAR_ACTION_LABELS.pin}
          onClick={() => void togglePin(issue.id)}
          active={pinned}
        >
          {pinned ? <PinOff size={10} /> : <Pin size={10} />}
        </RowAction>
        <RowAction
          label={bound ? LINEAR_ACTION_LABELS.unbind : LINEAR_ACTION_LABELS.bind}
          onClick={() => void requestBind(issue.id)}
          active={bound}
        >
          {bound ? <Unlink size={10} /> : <Link2 size={10} />}
        </RowAction>
        {(bound || pinned) && (
          <RowAction label={LINEAR_ACTION_LABELS.reinject} onClick={() => void reinject(issue.id)}>
            <RefreshCw size={10} />
          </RowAction>
        )}
      </span>
    </button>
  );
}

// Backend timestamps are epoch SECONDS; multiply by 1000 for JS Date/Date.now().
function formatDueDate(secs: number): string {
  return new Date(secs * 1000).toLocaleDateString(undefined, { month: "short", day: "numeric" });
}
