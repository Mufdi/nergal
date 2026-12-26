import { atom, type getDefaultStore } from "jotai";
import type { UnlistenFn } from "@tauri-apps/api/event";
import { invoke, listen } from "@/lib/tauri";
import { confirm as swalConfirm } from "@/lib/confirm";
import { escapeHtml } from "@/lib/escapeHtml";
import { focusZoneAtom } from "./shortcuts";
import { toastsAtom } from "./toast";
import { configAtom } from "./config";
import { MAX_COLLAPSED_GROUPS, boundRecent } from "./linearPrefs";
import {
  activeSessionIdAtom,
  activeWorkspaceAtom,
  expandedWorkspaceIdsAtom,
  freshSessionsAtom,
  workspacesAtom,
  type Session,
} from "./workspace";
import { sessionScopedMapAtom } from "./sessionScope";
import { openTabAction } from "./rightPanel";
import { vaultIssueTab, type VaultIssueTarget } from "./linearVaultTab";
import { openInObsidian } from "@/lib/obsidian";

// ── Writeback: optimistic overlay (task 6.1 / Decision 1) ──

/// Per-field key for the overlay atom.
export type LinearOverlayKey = `${string}:${string}`; // `${issueId}:${field}`

/// A pending edit sent to the API but not yet ack'd by a mirror reconcile.
/// The overlay is volatile — it is never written to SQLite.
export interface LinearOverlayEntry {
  value: string | null;
}

/// In-memory optimistic overlay keyed by `${issueId}:${field}`. Cleared on
/// API success (mirror reconcile will carry the truth); reverted on failure.
export const linearOverlayAtom = atom<Record<LinearOverlayKey, LinearOverlayEntry>>({});

/// Set an overlay entry for `issueId:field`.
export function setLinearOverlayEntry(
  set: (updater: (prev: Record<LinearOverlayKey, LinearOverlayEntry>) => Record<LinearOverlayKey, LinearOverlayEntry>) => void,
  issueId: string,
  field: string,
  value: string | null,
) {
  const key: LinearOverlayKey = `${issueId}:${field}`;
  set((prev) => ({ ...prev, [key]: { value } }));
}

/// Clear an overlay entry (on API success or failure).
export function clearLinearOverlayEntry(
  set: (updater: (prev: Record<LinearOverlayKey, LinearOverlayEntry>) => Record<LinearOverlayKey, LinearOverlayEntry>) => void,
  issueId: string,
  field: string,
) {
  const key: LinearOverlayKey = `${issueId}:${field}`;
  set((prev) => {
    const next = { ...prev };
    delete next[key];
    return next;
  });
}

// ── Duplicate-of picker (BUG-35) ──

/// Non-null when a state change was rejected with "missing duplicate relation"
/// — Linear needs the canonical issue this one duplicates before it can move
/// into a Duplicate-typed state. The DuplicateOfPicker resolves it, then calls
/// `linear_mark_issue_duplicate` (relation + state in one shot).
export interface LinearDuplicateRequest {
  issueId: string;
  teamId: string;
  stateId: string;
}

export const linearDuplicateRequestAtom = atom<LinearDuplicateRequest | null>(null);

// ── Closure offer atom (task 6.1) ──

export interface LinearClosureOffer {
  issueId: string;
  sessionId: string;
  prUrl?: string;
}

/// Non-null when the Linear closure prompt is open. Raised by ship-success (prUrl
/// set) or by the manual "Close out issue" verb (no prUrl).
export const linearClosureOfferAtom = atom<LinearClosureOffer | null>(null);

// ── Closed-out set (task 6.1 / 6.3) ──

/// Issue ids that have been closed out locally. Drives the panel/detail badge.
/// Uses a Set for O(1) membership checks — never written before a server ack.
export const linearClosedOutAtom = atom<Set<string>>(new Set<string>());

// ── WorkflowState shape (returned by linear_read_team_states) ──

export interface WorkflowStateView {
  id: string;
  name: string;
  type: string;
  color?: string;
  position: number;
}

/// Returned by linear_read_team_cycles — the cycle picker source.
export interface CycleView {
  id: string;
  name?: string;
  number?: number;
}

type Store = ReturnType<typeof getDefaultStore>;

// ── Backend view shapes ──

export interface IssueView {
  id: string;
  identifier?: string;
  teamId: string;
  title: string;
  description?: string;
  priority: number;
  stateId?: string;
  stateName?: string;
  stateType?: string;
  stateColor?: string;
  statePosition?: number;
  assigneeId?: string;
  assigneeName?: string;
  assigneeAvatarUrl?: string;
  projectId?: string;
  projectName?: string;
  cycleId?: string;
  cycleName?: string;
  cycleNumber?: number;
  cycleStartsAt?: number;
  parentId?: string;
  updatedAt?: number;
  createdAt?: number;
  dueDate?: number;
  url?: string;
  estimate?: number;
  estimationType?: string;
  stale: boolean;
  labels: { id: string; name: string; color?: string }[];
}

export interface LinearAttachment {
  id: string;
  title?: string;
  subtitle?: string;
  url: string;
}

export interface LinearRelation {
  relationType: string;
  relatedId: string;
  relatedIdentifier?: string;
  relatedTitle?: string;
}

export interface LinearActivityEntry {
  id: string;
  createdAt?: number;
  actor?: string;
  actorAvatarUrl?: string;
  kind: "created" | "state" | "assignee" | "label" | "cycle" | "priority" | "estimate" | "dueDate" | "title" | "description";
  from?: string;
  to?: string;
  added: string[];
  removed: string[];
}

export interface LinearIssueDetail {
  comments: LinearComment[];
  attachments: LinearAttachment[];
  relations: LinearRelation[];
  activity: LinearActivityEntry[];
}

export interface TeamView {
  id: string;
  name: string;
  key: string;
}

export interface LinearWorkspace {
  orgId: string;
  name: string;
  urlKey?: string;
  active: boolean;
}

export interface SyncStatus {
  state: "idle" | "no_key" | "needs_team" | "syncing" | "ok" | "error";
  viewerId?: string;
  viewerName?: string;
  selectedTeamIds: string[];
  lastSync?: number;
  baselineDone: boolean;
  keyOnDisk: boolean;
  error?: string;
}

export interface LinearComment {
  id: string;
  body?: string;
  createdAt?: number;
  author?: string;
  parentId?: string | null;
}

// ── Data atoms ──

export const linearSyncStatusAtom = atom<SyncStatus | null>(null);

/// Gates TopBar entry: configured when we have a key and are past no_key/idle.
export const linearConfiguredAtom = atom((get) => {
  const status = get(linearSyncStatusAtom);
  return status !== null && status.state !== "no_key" && status.state !== "idle";
});

export const linearIssuesAtom = atom<IssueView[]>([]);
export const linearTeamsAtom = atom<TeamView[]>([]);
export const linearKeyOnDiskAtom = atom(false);

// ── UI prefs ──

export type LinearGroupBy = "state" | "project" | "assignee" | "cycle";
export const GROUP_BY_ORDER: LinearGroupBy[] = ["state", "project", "assignee", "cycle"];

/// Sort applied to issues within each group (and to nested sub-issue siblings).
/// Linear priority int: 0=none,1=urgent,2=high,3=medium,4=low — "priority
/// ascending" means urgent first, none last (mirrors ClickUp's sortKey null-last).
export type LinearSortField = "updated" | "created" | "priority" | "due";
export interface LinearSort {
  field: LinearSortField;
  dir: "asc" | "desc";
}
export const linearSortAtom = atom<LinearSort>({ field: "updated", dir: "desc" });

/// null = "Todos" (all teams).
export const linearTeamFilterAtom = atom<string | null>(null);
export const linearGroupByAtom = atom<LinearGroupBy>("state");
/// Default true: show only issues assigned to the viewer.
export const linearAssignedToMeAtom = atom(true);

/// Issue currently open in the floating detail module (null = closed).
const linearDetailIssueIdBaseAtom = atom<string | null>(null);

/// Opening a Linear detail over the vault detail makes the vault detail close
/// itself; its focus-restore must not steal focus from the new card.
export const linearDetailIssueIdAtom = atom(
  (get) => get(linearDetailIssueIdBaseAtom),
  (get, set, update: string | null | ((prev: string | null) => string | null)) => {
    const next = typeof update === "function" ? update(get(linearDetailIssueIdBaseAtom)) : update;
    if (next !== null && get(linearVaultDetailAtom) !== null) suppressVaultDetailCloseFocus();
    set(linearDetailIssueIdBaseAtom, next);
  },
);

/// Active label filter: set of label ids. Empty set = no filter.
export const linearLabelFilterAtom = atom<ReadonlySet<string>>(new Set<string>());

type SetUpdate = ReadonlySet<string> | ((prev: ReadonlySet<string>) => ReadonlySet<string>);
type LinearPrefKey = "linear_hidden_states" | "linear_collapsed_groups";

// Only the changed key goes to `save_config` (merged over the on-disk config):
// sending the whole configAtom would also persist unsaved Settings drafts.
function linearPrefAtom(key: LinearPrefKey, max?: number) {
  return atom(
    (get) => new Set(get(configAtom)[key] ?? []),
    (get, set, update: SetUpdate) => {
      const prev = new Set(get(configAtom)[key] ?? []);
      const resolved = typeof update === "function" ? update(prev) : update;
      const next = max === undefined ? resolved : boundRecent(resolved, max);
      const values = [...next];
      set(configAtom, (cfg) => ({ ...cfg, [key]: values }));
      invoke("save_config", { config: { [key]: values } }).catch((err) =>
        console.error(`[linear] persisting ${key} failed:`, err),
      );
    },
  );
}

/// Hidden workflow states, keyed by normalized state name so one choice spans
/// every team that shares the name.
export const linearHiddenStatesAtom = linearPrefAtom("linear_hidden_states");

/// Folded group and sub-group keys (`state:<id>`, `<section>|state:<name>`, ...);
/// all derive from server ids/names so they stay valid across restarts.
export const linearCollapsedGroupsAtom = linearPrefAtom(
  "linear_collapsed_groups",
  MAX_COLLAPSED_GROUPS,
);

/// When true, completed/canceled/duplicate issues show (local filter, no fetch).
/// Default on — the user wants terminal issues visible (they ARE mirrored).
export const linearShowCompletedAtom = atom(
  (get) => get(configAtom).linear_show_completed ?? true,
  (get, set, update: boolean | ((prev: boolean) => boolean)) => {
    const prev = get(configAtom).linear_show_completed ?? true;
    const next = typeof update === "function" ? update(prev) : update;
    set(configAtom, (cfg) => ({ ...cfg, linear_show_completed: next }));
    invoke("save_config", { config: { linear_show_completed: next } }).catch((err) =>
      console.error("[linear] persisting linear_show_completed failed:", err),
    );
  },
);

/// Active project filter — null = "Todos" (group all by project); a project id = filter + group by state.
export const linearProjectFilterAtom = atom<string | null>(null);

export interface VaultIssueView {
  id: string;
  title: string;
  projectDir: string;
  project?: string;
  linearStatus?: string;
  linearStatusType?: string;
  linearPriority?: string;
  milestone?: string;
  estimate?: number;
  labels: string[];
  assignee?: string;
  promotedTo?: string;
  hash: string;
}

export interface VaultNoteView extends VaultIssueView {
  body: string;
  editable: boolean;
}

export interface VaultRow {
  source: "vault";
  id: string;
  title: string;
  vault: VaultIssueView;
  stateName?: string;
  stateType?: string;
  groupKey: string;
  groupLabel: string;
}

export function isVaultRow(row: IssueView | VaultRow): row is VaultRow {
  return "source" in row && row.source === "vault";
}

export interface VaultListing {
  vaultConfigured: boolean;
  workspaceId: string;
  issues: VaultIssueView[];
}

export const linearShowVaultAtom = atom(
  (get) => get(configAtom).linear_show_vault ?? false,
  (get, set, update: boolean | ((prev: boolean) => boolean)) => {
    const prev = get(configAtom).linear_show_vault ?? false;
    const next = typeof update === "function" ? update(prev) : update;
    set(configAtom, (cfg) => ({ ...cfg, linear_show_vault: next }));
    invoke("save_config", { config: { linear_show_vault: next } }).catch((err) =>
      console.error("[linear] persisting linear_show_vault failed:", err),
    );
  },
);

export const linearVaultIssuesAtom = atom<VaultIssueView[]>([]);
/// Starts true so the no-vault notice never flashes before the first listing.
export const linearVaultConfiguredAtom = atom(true);

export interface LinearVaultDetailTarget {
  workspaceId: string;
  projectDir: string;
  id: string;
}

export const linearVaultDetailAtom = atom<LinearVaultDetailTarget | null>(null);
export const linearVaultDetailModeAtom = atom<"view" | "edit">("view");

let _suppressVaultDetailCloseFocus = false;
export function suppressVaultDetailCloseFocus(): void {
  _suppressVaultDetailCloseFocus = true;
}
export function consumeVaultDetailCloseFocusSuppress(): boolean {
  const v = _suppressVaultDetailCloseFocus;
  _suppressVaultDetailCloseFocus = false;
  return v;
}

export const openLinearVaultDetailAtom = atom(null, (get, set, target: LinearVaultDetailTarget) => {
  if (get(linearDetailIssueIdAtom) !== null) suppressLinearDetailCloseFocus();
  set(linearDetailIssueIdAtom, null);
  const current = get(linearVaultDetailAtom);
  const same =
    current !== null &&
    current.workspaceId === target.workspaceId &&
    current.projectDir === target.projectDir &&
    current.id === target.id;
  if (!same) set(linearVaultDetailAtom, target);
});

export const linearVaultErrorAtom = atom<string | null>(null);

let lastVaultWorkspaceId: string | null = null;

/// Another workspace's rows are cleared before the listing so they never stay on
/// screen, where opening one would pair the new workspace id with a stale project
/// dir. A refresh of the same workspace keeps its rows so a save does not blank the list.
export async function refreshLinearVault(store: Store, workspaceId: string): Promise<void> {
  if (lastVaultWorkspaceId !== workspaceId) store.set(linearVaultIssuesAtom, []);
  lastVaultWorkspaceId = workspaceId;
  try {
    const listing = await invoke<VaultListing>("linear_vault_list_issues", { workspaceId });
    if (store.get(activeWorkspaceAtom)?.id !== workspaceId) return;
    store.set(linearVaultIssuesAtom, listing.issues);
    store.set(linearVaultConfiguredAtom, listing.vaultConfigured);
    store.set(linearVaultErrorAtom, null);
  } catch (err) {
    console.warn("[linear] vault listing failed:", err);
    if (store.get(activeWorkspaceAtom)?.id === workspaceId) {
      store.set(linearVaultIssuesAtom, []);
      store.set(linearVaultErrorAtom, "Could not read the vault issues.");
    }
  }
}

export interface MergeVaultRowsInput {
  mirrorIssues: readonly IssueView[];
  mirrorProjects: readonly { id: string; name: string }[];
  vault: readonly VaultIssueView[];
  groupBy: LinearGroupBy;
  labelFilter: ReadonlySet<string>;
  projectFilter: string | null;
}

const normalizeName = (name: string | undefined) => (name ?? "").trim().toLowerCase();

/// Assigned-to-me and team never hide a vault row: backlog notes are mostly
/// unassigned, and the sweep writes the assignee's display name, not the viewer id.
export function mergeVaultRows(input: MergeVaultRowsInput): VaultRow[] {
  const { mirrorIssues, mirrorProjects, vault, groupBy, labelFilter, projectFilter } = input;
  const live = mirrorIssues.filter((i) => !i.stale);
  const liveIdentifiers = new Set(live.flatMap((i) => (i.identifier ? [i.identifier] : [])));

  const projectFilterActive = projectFilter !== null && groupBy === "project";
  const effectiveGroupBy: LinearGroupBy = projectFilterActive ? "state" : groupBy;

  const labelNames = new Set<string>();
  for (const issue of live) {
    for (const l of issue.labels) if (labelFilter.has(l.id)) labelNames.add(l.name);
  }
  const projectName = projectFilterActive
    ? mirrorProjects.find((p) => p.id === projectFilter)?.name
    : undefined;

  // A vault row joins an existing mirror group only if that group survives
  // the mirror filters, otherwise it would attach to a group that is not shown.
  const visibleMirror = live.filter(
    (i) =>
      (labelFilter.size === 0 || i.labels.some((l) => labelFilter.has(l.id))) &&
      (!projectFilterActive || i.projectId === projectFilter),
  );
  const stateKeyByName = new Map<string, string>();
  const assigneeKeyByName = new Map<string, string>();
  for (const i of visibleMirror) {
    const stateName = normalizeName(i.stateName);
    if (stateName && !stateKeyByName.has(stateName)) {
      stateKeyByName.set(stateName, `state:${i.stateId ?? i.stateName}`);
    }
    const assignee = normalizeName(i.assigneeName);
    if (assignee && i.assigneeId && !assigneeKeyByName.has(assignee)) {
      assigneeKeyByName.set(assignee, `assignee:${i.assigneeId}`);
    }
  }
  const projectIdByName = new Map(mirrorProjects.map((p) => [normalizeName(p.name), p.id]));

  const rows: VaultRow[] = [];
  for (const note of vault) {
    if (liveIdentifiers.has(note.id)) continue;
    if (labelFilter.size > 0 && !note.labels.some((l) => labelNames.has(l))) continue;
    if (projectFilterActive && (projectName === undefined || note.project !== projectName)) continue;

    let groupKey: string;
    let groupLabel: string;
    if (effectiveGroupBy === "state") {
      groupLabel = note.linearStatus ?? "No state";
      groupKey =
        stateKeyByName.get(normalizeName(note.linearStatus)) ??
        `vault-state:${note.linearStatus ?? "none"}`;
    } else if (effectiveGroupBy === "project") {
      groupLabel = note.project ?? "No project";
      const mirrorId = projectIdByName.get(normalizeName(note.project));
      groupKey = !note.project
        ? "project:none"
        : mirrorId
          ? `project:${mirrorId}`
          : `vault-project:${note.project}`;
    } else if (effectiveGroupBy === "assignee") {
      groupLabel = note.assignee ?? "Unassigned";
      groupKey = !note.assignee
        ? "assignee:none"
        : (assigneeKeyByName.get(normalizeName(note.assignee)) ?? `vault-assignee:${note.assignee}`);
    } else {
      groupLabel = "Vault";
      groupKey = "vault-cycle";
    }

    rows.push({
      source: "vault",
      id: note.id,
      title: note.title,
      vault: note,
      stateName: note.linearStatus,
      stateType: note.linearStatusType,
      groupKey,
      groupLabel,
    });
  }
  return rows;
}

/// Copy an issue identifier to the OS clipboard + toast. Routes through the
/// robust terminal_clipboard_write (Wayland plugin stalls async) matching
/// copyTaskIdAction in clickup.ts.
export const copyLinearIssueAction = atom(null, (_get, set, identifier: string) => {
  void invoke("terminal_clipboard_write", { text: identifier })
    .then(() =>
      set(toastsAtom, { message: "Issue ID copied", description: identifier, type: "success" }),
    )
    .catch((err) =>
      set(toastsAtom, { message: "Copy failed", description: String(err), type: "error" }),
    );
});

// ── Session ↔ issue binding + issue-to-agent verbs (linear-agent-integration) ──

/// session_id → active issue id (command results are authoritative; absent key
/// falls back to the Session row). Mirrors `clickupBindingMapAtom`.
export const linearBindingMapAtom = sessionScopedMapAtom<string | null>();

/// session_id → pinned issue ids (command results are authoritative; absent key
/// falls back to the Session row).
export const linearPinsMapAtom = sessionScopedMapAtom<string[]>();

/// Pending send-as-prompt confirmation (the send auto-submits a turn, so the
/// user reviews the composed block first). null = dialog closed.
export const linearSendConfirmAtom = atom<{ sessionId: string; issueId: string } | null>(null);

/// One-shot flag: when a worktree spawn closes the floating detail, the detail's
/// close-effect must NOT restore focus to the panel — focus belongs to the new
/// session's terminal. Module-level (not an atom) so the store action can set it
/// and the component effect consumes it (mirrors ClickUp's suppressCloseFocusRef,
/// which is component-local because ClickUp's convert-to-tab is the only setter).
let _suppressDetailCloseFocus = false;
export function suppressLinearDetailCloseFocus(): void {
  _suppressDetailCloseFocus = true;
}
export function consumeLinearDetailCloseFocusSuppress(): boolean {
  const v = _suppressDetailCloseFocus;
  _suppressDetailCloseFocus = false;
  return v;
}

/// Shared binding resolution for surfaces that render per-session rows (session
/// tabs): runtime map wins, Session row seeds.
export function resolveActiveLinearIssue(
  map: Record<string, string | null>,
  session: Pick<Session, "id" | "active_linear_issue_id">,
): string | null {
  const runtime = map[session.id];
  return runtime !== undefined ? runtime : (session.active_linear_issue_id ?? null);
}

function findSession(workspaces: { sessions: Session[] }[], sessionId: string): Session | null {
  for (const ws of workspaces) {
    for (const s of ws.sessions) {
      if (s.id === sessionId) return s;
    }
  }
  return null;
}

/// Public binding resolver keyed by sessionId — wraps the module-private
/// findSession so ShipDialog.tsx can resolve the shipped session's bound issue
/// without reading the active session (which may differ from the shipped one).
/// Mirrors resolveActiveClickUpTaskById in clickup.ts.
export function resolveActiveLinearIssueById(
  workspaces: { sessions: Session[] }[],
  bindingMap: Record<string, string | null>,
  sessionId: string,
): string | null {
  const runtime = bindingMap[sessionId];
  if (runtime !== undefined) return runtime;
  return findSession(workspaces, sessionId)?.active_linear_issue_id ?? null;
}

export const activeSessionLinearIssueAtom = atom<string | null>((get) => {
  const id = get(activeSessionIdAtom);
  if (!id) return null;
  const runtime = get(linearBindingMapAtom)[id];
  if (runtime !== undefined) return runtime;
  return findSession(get(workspacesAtom), id)?.active_linear_issue_id ?? null;
});

export const activeSessionLinearPinsAtom = atom<string[]>((get) => {
  const id = get(activeSessionIdAtom);
  if (!id) return [];
  const runtime = get(linearPinsMapAtom)[id];
  if (runtime !== undefined) return runtime;
  return findSession(get(workspacesAtom), id)?.pinned_linear_issue_ids ?? [];
});

/// Unbind/unpin affect future spawns/resumes only — context already in a
/// running agent's window is not retracted (design Decision 7).
export const FUTURE_SPAWNS_HINT =
  "Affects future spawns/resumes — the live window keeps its context.";

/// Issue verbs shared by the panel rows, the floating-detail toolbar and the
/// contextual keys (S/W/P/B/R inside the linear zone).
export interface LinearIssueActions {
  send: (issueId: string) => void;
  spawn: (issueId: string) => void;
  togglePin: (issueId: string) => void;
  toggleBind: (issueId: string) => void;
  reinject: (issueId: string) => void;
}

/// Action labels advertise the contextual key (tooltip-as-source-of-truth).
export const LINEAR_ACTION_LABELS = {
  send: "Send as prompt (S)",
  spawn: "Spawn worktree session (W)",
  pin: "Attach as context (P)",
  unpin: `Unpin (P) — ${FUTURE_SPAWNS_HINT.toLowerCase()}`,
  bind: "Bind as active issue (B)",
  unbind: `Unbind (B) — ${FUTURE_SPAWNS_HINT.toLowerCase()}`,
  reinject: "Re-inject into the live session (R)",
  closeOut: "Close out issue (C) — mark done & unbind",
  openAsTab: "Open as tab (T)",
} as const;

/// Human label for an issue: identifier (ENG-123) when present, else the title.
function issueDisplay(get: Store["get"], issueId: string): string {
  const issue = get(linearIssuesAtom).find((i) => i.id === issueId);
  if (!issue) return issueId;
  return issue.identifier ?? issue.title;
}

export const openLinearIssueTabAction = atom(
  null,
  (get, set, issueId: string, snapshot?: Pick<IssueView, "identifier" | "title">) => {
    if (!get(activeSessionIdAtom)) {
      set(toastsAtom, {
        message: "Open as tab",
        description: "Tabs are session-scoped — select a session first.",
        type: "info",
      });
      return;
    }
    // The mirror omits stale issues, so a drilled-in sub-issue only has a name through the caller's snapshot.
    const issue = get(linearIssuesAtom).find((i) => i.id === issueId) ?? snapshot;
    const label = issue
      ? [issue.identifier, issue.title].filter(Boolean).join(" ")
      : "Issue";
    set(openTabAction, {
      tab: { id: `linear-issue:${issueId}`, type: "linear-issue", label, data: { issueId } },
      activate: true,
    });
  },
);

export const linearVaultTabEditingAtom = atom(false);

export const openVaultIssueTabAction = atom(
  null,
  (get, set, target: VaultIssueTarget, title: string): boolean => {
    if (!get(activeSessionIdAtom)) {
      set(toastsAtom, {
        message: "Open as tab",
        description: "Tabs are session-scoped — select a session first.",
        type: "info",
      });
      return false;
    }
    set(openTabAction, { tab: vaultIssueTab(target, title), activate: true });
    return true;
  },
);

export const openVaultNoteInObsidianAction = atom(null, async (_get, set, target: VaultIssueTarget) => {
  try {
    const absPath = await invoke<string>("linear_vault_note_path", {
      workspaceId: target.workspaceId,
      projectDir: target.projectDir,
      id: target.id,
    });
    await openInObsidian(target.workspaceId, absPath);
  } catch (err) {
    set(toastsAtom, {
      message: "Open in Obsidian failed",
      description: typeof err === "string" ? err : err instanceof Error ? err.message : "Could not open the note.",
      type: "error",
    });
  }
});

export const requestSendIssueAction = atom(null, (get, set, issueId: string) => {
  const sessionId = get(activeSessionIdAtom);
  if (!sessionId) {
    set(toastsAtom, {
      message: "Send as prompt",
      description: "No active session to send to.",
      type: "info",
    });
    return;
  }
  set(linearSendConfirmAtom, { sessionId, issueId });
});

export const togglePinIssueAction = atom(null, async (get, set, issueId: string) => {
  const sessionId = get(activeSessionIdAtom);
  if (!sessionId) {
    set(toastsAtom, {
      message: "Attach as context",
      description: "No active session to attach to.",
      type: "info",
    });
    return;
  }
  const pinned = get(activeSessionLinearPinsAtom).includes(issueId);
  try {
    const ids = await invoke<string[]>(pinned ? "linear_unpin_issue" : "linear_pin_issue", {
      sessionId,
      issueId,
    });
    set(linearPinsMapAtom, (prev) => ({ ...prev, [sessionId]: ids }));
    if (!pinned) {
      // Deliver to the live agent now (mirrors the ClickUp pin); the persisted
      // pin still seeds the next spawn/resume. No-op without a live PTY.
      void invoke("linear_reinject_issue", { sessionId, issueId }).catch(() => {});
    }
    set(
      toastsAtom,
      pinned
        ? { message: "Issue unpinned", description: FUTURE_SPAWNS_HINT, type: "info" }
        : {
            message: "Issue attached as context",
            description:
              "Attached + injected into the live session — also persists for future restarts.",
            type: "success",
          },
    );
  } catch (err) {
    set(toastsAtom, {
      message: pinned ? "Unpin failed" : "Pin failed",
      description: String(err),
      type: "error",
    });
  }
});

export const performBindIssueAction = atom(
  null,
  async (get, set, args: { sessionId: string; issueId: string }) => {
    try {
      await invoke("linear_bind_issue", args);
      set(linearBindingMapAtom, (prev) => ({ ...prev, [args.sessionId]: args.issueId }));
      if (get(linearDetailIssueIdAtom) !== null) set(linearDetailIssueIdAtom, null);
      // Deliver the brief to the live agent now, SUBMITTED as a turn (binding is
      // the deliberate "work on this" act). Still seeds future spawns/resumes.
      // No-op without a live PTY.
      void invoke("linear_reinject_issue", { ...args, submit: true }).catch(() => {});
      set(toastsAtom, {
        message: "Bound as active issue",
        description:
          "Write-back target for this session (shown in the tab chip) — brief submitted to the live session; also persists for future spawns/resumes.",
        type: "success",
      });
    } catch (err) {
      set(toastsAtom, { message: "Bind failed", description: String(err), type: "error" });
    }
  },
);

export const unbindIssueAction = atom(null, async (get, set) => {
  const sessionId = get(activeSessionIdAtom);
  if (!sessionId) return;
  try {
    await invoke("linear_unbind_issue", { sessionId });
    set(linearBindingMapAtom, (prev) => ({ ...prev, [sessionId]: null }));
    set(toastsAtom, { message: "Issue unbound", description: FUTURE_SPAWNS_HINT, type: "info" });
  } catch (err) {
    set(toastsAtom, { message: "Unbind failed", description: String(err), type: "error" });
  }
});

/// Bind toggle: same issue → unbind; different active issue → confirm the
/// replacement (Decision 2 rebind rule); no active issue → bind directly.
export const requestBindIssueAction = atom(null, async (get, set, issueId: string) => {
  const sessionId = get(activeSessionIdAtom);
  if (!sessionId) {
    set(toastsAtom, {
      message: "Bind issue",
      description: "No active session to bind to.",
      type: "info",
    });
    return;
  }
  const current = get(activeSessionLinearIssueAtom);
  if (current === issueId) {
    await set(unbindIssueAction);
    return;
  }
  if (current) {
    const confirmed = await swalConfirm({
      title: "Replace active issue?",
      body: `This session is bound to "${escapeHtml(issueDisplay(get, current))}". Binding "${escapeHtml(issueDisplay(get, issueId))}" replaces it as the write-back target. The replaced issue stays in Linear.`,
      confirmLabel: "Replace",
      kind: "question",
    });
    if (!confirmed) return;
  }
  await set(performBindIssueAction, { sessionId, issueId });
});

const startingIssues = new Set<string>();

export const spawnWorktreeWithIssueAction = atom(null, async (get, set, issueId: string) => {
  const workspace = get(activeWorkspaceAtom);
  if (!workspace) {
    set(toastsAtom, {
      message: "Spawn worktree",
      description: "No active workspace — open a session first.",
      type: "info",
    });
    return;
  }
  if (!workspace.is_git) {
    set(toastsAtom, {
      message: "Spawn worktree",
      description: "Not a git workspace — worktrees need a git repository.",
      type: "info",
    });
    return;
  }
  // The copy of `.worktreeinclude` takes seconds, and a second start would make a second session.
  if (startingIssues.has(issueId)) return;
  startingIssues.add(issueId);
  const toastId = `linear-spawn:${issueId}`;
  set(toastsAtom, {
    id: toastId,
    message: "Creating worktree session…",
    type: "info",
    duration: null,
    skipHistory: true,
  });
  try {
    const session = await invoke<Session>("linear_spawn_worktree_with_issue", {
      workspaceId: workspace.id,
      issueId,
    });
    set(workspacesAtom, (prev) =>
      prev.map((w) => (w.id === workspace.id ? { ...w, sessions: [...w.sessions, session] } : w)),
    );
    set(freshSessionsAtom, (prev) => new Set([...prev, session.id]));
    set(expandedWorkspaceIdsAtom, (prev) => new Set([...(prev ?? []), workspace.id]));
    // Activation spawns the PTY, which consumes the backend-queued initial
    // prompt — same flow as the ClickUp worktree verb.
    set(activeSessionIdAtom, session.id);
    // When spawned from the floating detail, close it and send focus to the new
    // session's prompt (not back to the panel). The suppress flag stops the
    // detail's close-effect from yanking focus to the panel; setting the focus
    // zone to "terminal" makes TerminalManager focus the freshly active PTY.
    if (get(linearDetailIssueIdAtom) === issueId) {
      suppressLinearDetailCloseFocus();
      set(linearDetailIssueIdAtom, null);
      set(focusZoneAtom, "terminal");
    }
    set(toastsAtom, {
      id: toastId,
      message: `Worktree session: ${session.name}`,
      description: "Issue bound and queued as the initial prompt.",
      type: "success",
    });
  } catch (err) {
    set(toastsAtom, {
      id: toastId,
      message: "Spawn worktree failed",
      description: String(err),
      type: "error",
    });
  } finally {
    startingIssues.delete(issueId);
  }
});

/// Explicit refresh of a live session's issue context (the "stale injected
/// context" risk, mirroring the Obsidian hot-reload rule): recompose +
/// bracketed paste into the live PTY, never automatic, never submits.
export const reinjectIssueAction = atom(null, async (get, set, issueId: string) => {
  const sessionId = get(activeSessionIdAtom);
  if (!sessionId) {
    set(toastsAtom, {
      message: "Reinject context",
      description: "No active session to reinject into.",
      type: "info",
    });
    return;
  }
  try {
    await invoke("linear_reinject_issue", { sessionId, issueId });
    set(toastsAtom, {
      message: "Context re-injected into session",
      description: "Seeded as context, not submitted.",
      type: "success",
    });
  } catch (err) {
    set(toastsAtom, { message: "Reinject failed", description: String(err), type: "error" });
  }
});

// ── Refresh + bootstrap ──

export async function refreshLinearMirror(store: Store): Promise<void> {
  try {
    const [issues, teams, closedOutIds] = await Promise.all([
      invoke<IssueView[]>("linear_read_issues", {}),
      invoke<TeamView[]>("linear_read_teams"),
      invoke<string[]>("linear_read_closed_out"),
    ]);
    store.set(linearIssuesAtom, issues);
    store.set(linearTeamsAtom, teams);
    store.set(linearClosedOutAtom, new Set(closedOutIds));
    clearReconciledOverlays(store, issues);
  } catch (err) {
    console.warn("[linear] mirror read failed:", err);
  }
}

/// "Mirror carries the truth": once a poll brings an issue's server value in
/// line with a pending optimistic overlay, drop that overlay entry. Without
/// this the overlay lingers forever (the writeback doesn't clear it on success
/// to avoid a flicker back to the stale mirror), leaving an edited row rendered
/// from the picker's state list instead of the mirror — visibly inconsistent
/// with un-edited rows of the same state.
function clearReconciledOverlays(store: Store, issues: IssueView[]): void {
  const overlay = store.get(linearOverlayAtom);
  const keys = Object.keys(overlay) as LinearOverlayKey[];
  if (keys.length === 0) return;
  const byId = new Map(issues.map((i) => [i.id, i]));
  let mutated = false;
  const next = { ...overlay };
  for (const key of keys) {
    const sep = key.indexOf(":");
    const issueId = key.slice(0, sep);
    const field = key.slice(sep + 1);
    const issue = byId.get(issueId);
    if (!issue) continue;
    const want = overlay[key].value;
    const reconciled =
      (field === "state" && issue.stateId === want) ||
      (field === "assignee" && (issue.assigneeId ?? null) === want) ||
      (field === "cycle" && (issue.cycleId ?? null) === want);
    if (reconciled) {
      delete next[key];
      mutated = true;
    }
  }
  if (mutated) store.set(linearOverlayAtom, next);
}

export async function setupLinearListeners(store: Store): Promise<UnlistenFn[]> {
  const unlisteners: UnlistenFn[] = [];

  unlisteners.push(
    await listen<SyncStatus>("linear:sync-status", (payload) => {
      store.set(linearSyncStatusAtom, payload);
    }),
  );

  unlisteners.push(
    await listen<null>("linear:changed", () => {
      void refreshLinearMirror(store);
    }),
  );

  unlisteners.push(
    await listen<string[]>("linear:assigned", (titles) => {
      if (!Array.isArray(titles) || titles.length === 0) return;
      store.set(toastsAtom, {
        message: titles.length === 1 ? "New Linear issue assigned" : `${titles.length} new Linear issues assigned`,
        description: titles.length === 1 ? titles[0] : titles.join(" · "),
        type: "info",
      });
    }),
  );

  // Scalar write-conflict: remote superseded a local edit while we held an
  // overlay entry (Decision 3). Warn via toast.
  unlisteners.push(
    await listen<{ issue_id: string; field: string; your_value: string; remote_value: string }>(
      "linear:write-conflict",
      (payload) => {
        store.set(toastsAtom, {
          message: "Linear write conflict",
          description: `${payload.field}: your change was superseded by a remote edit (remote: "${payload.remote_value}")`,
          type: "info",
        });
      },
    ),
  );

  try {
    const status = await invoke<SyncStatus>("linear_sync_status");
    store.set(linearSyncStatusAtom, status);
    if (status.keyOnDisk) store.set(linearKeyOnDiskAtom, status.keyOnDisk);
  } catch (err) {
    console.warn("[linear] sync status read failed:", err);
  }
  await refreshLinearMirror(store);

  return unlisteners;
}
