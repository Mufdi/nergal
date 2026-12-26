import { atom, type Atom } from "jotai";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { appStore } from "./jotaiStore";
import { invoke } from "@/lib/tauri";
import { activeSessionAtom } from "./workspace";
import { sessionScopedMapAtom } from "./sessionScope";

/// Capability flags emitted by the Rust adapter via custom Serialize on
/// `AgentCapability` (see `src-tauri/src/agents/mod.rs`). Stored as a string
/// union here so TypeScript catches typos at gating sites; the Rust serializer
/// is the source of truth — keep this list in sync.
export type AgentCapability =
  | "PLAN_REVIEW"
  | "ASK_USER_BLOCKING"
  | "TOOL_CALL_EVENTS"
  | "STRUCTURED_TRANSCRIPT"
  | "RAW_COST_PER_MESSAGE"
  | "TASK_LIST"
  | "SESSION_RESUME"
  | "ANNOTATIONS_INJECT";

/// All capabilities CC declares. Used as the default set for legacy sessions
/// that predate the agent_id column being plumbed end-to-end (Tauri commands
/// returning `Session` without `agent_capabilities`).
export const FULL_CAPABILITY_SET: ReadonlySet<AgentCapability> = new Set<AgentCapability>([
  "PLAN_REVIEW",
  "ASK_USER_BLOCKING",
  "TOOL_CALL_EVENTS",
  "STRUCTURED_TRANSCRIPT",
  "RAW_COST_PER_MESSAGE",
  "TASK_LIST",
  "SESSION_RESUME",
  "ANNOTATIONS_INJECT",
]);

/// Detection result for a single registered adapter, emitted by the backend
/// on startup and on `nergal rescan-agents` via the `agents:detected` event.
export interface AgentDetection {
  id: string;
  installed: boolean;
  binary_path: string | null;
  config_path: string | null;
  version: string | null;
  hook_status?: HookStatus;
}

export type HookStatus = "ok" | "needs_attention" | "unknown";

export const codexHookStatusAtom = atom<HookStatus | null>(null);

// `activeAgentMetadataAtom` has no production writer, so the session row is the fallback source.
const activeAgentIdAtom = atom<string | undefined>(
  (get) => get(activeAgentMetadataAtom)?.id ?? get(activeSessionAtom)?.agent_id,
);

export const codexHookNoticeVisibleAtom = atom<boolean>((get) => {
  return get(activeAgentIdAtom) === "codex" && get(codexHookStatusAtom) === "needs_attention";
});

export type CodexThreadState = "ok" | "other_thread" | "outside_worktree";

export interface CodexThreadEntry {
  state: CodexThreadState;
  cwd: string | null;
}

export const codexThreadStateAtom = sessionScopedMapAtom<CodexThreadEntry>();

export const codexThreadNoticeAtom = atom<CodexThreadEntry | null>((get) => {
  const session = get(activeSessionAtom);
  if (!session || get(activeAgentIdAtom) !== "codex") return null;
  const entry = get(codexThreadStateAtom)[session.id];
  return entry && entry.state !== "ok" ? entry : null;
});

export async function refreshAgents(): Promise<void> {
  await invoke("refresh_agents");
}

export const RESCAN_TIMEOUT_MS = 10_000;

export const codexRescanBusyAtom = atom(false);

let rescanTimer: ReturnType<typeof setTimeout> | null = null;
let hookTrustEvents = 0;

function endRescan() {
  if (rescanTimer) clearTimeout(rescanTimer);
  rescanTimer = null;
  appStore.set(codexRescanBusyAtom, false);
}

/// `refresh_agents` returns before the background refresh finishes, so the result arrives as an
/// `agents:hook-trust` event: stay busy until it lands or the timeout gives up.
export async function rescanCodexHooks(timeoutMs = RESCAN_TIMEOUT_MS): Promise<void> {
  appStore.set(codexRescanBusyAtom, true);
  if (rescanTimer) clearTimeout(rescanTimer);
  rescanTimer = setTimeout(endRescan, timeoutMs);
  try {
    await refreshAgents();
  } catch (err) {
    endRescan();
    throw err;
  }
}

function applyCodexEntry(codex: AgentDetection | undefined) {
  if (codex) appStore.set(codexHookStatusAtom, codex.hook_status ?? null);
}

/// Compact metadata about a single agent from the adapter's perspective.
export interface AgentMetadata {
  id: string;
  display_name: string;
  capabilities: AgentCapability[];
}

/// All adapters the runtime knows about, keyed by id. Populated synchronously
/// when a session is activated (from `Session.agent_capabilities` on the
/// session row) and refreshed when the backend emits `agents:detected`.
export const availableAgentsAtom = atom<AgentDetection[]>([]);

/// Active session's adapter metadata. `null` when no session is selected.
export const activeAgentMetadataAtom = atom<AgentMetadata | null>(null);

/// Effective capability set for the active session. Sync read for UI gating —
/// no async lookup, no TOCTOU window.
export const activeAgentCapabilitiesAtom = atom<ReadonlySet<AgentCapability>>(
  (get) => {
    const meta = get(activeAgentMetadataAtom);
    if (!meta) return FULL_CAPABILITY_SET;
    return new Set(meta.capabilities);
  },
);

const capabilityAtoms = new Map<AgentCapability, Atom<boolean>>();

/// `useAtomValue(hasCapabilityAtom("PLAN_REVIEW"))` is the canonical UI gate.
export function hasCapabilityAtom(cap: AgentCapability): Atom<boolean> {
  // One atom per capability: a new one on every render would resubscribe.
  let capability = capabilityAtoms.get(cap);
  if (!capability) {
    capability = atom((get) => get(activeAgentCapabilitiesAtom).has(cap));
    capabilityAtoms.set(cap, capability);
  }
  return capability;
}

/// Activate a session's agent metadata (called from session-activation flows).
/// Pass `null` to clear (e.g. when the last session is deleted).
export const activateAgentMetadataAtom = atom(
  null,
  (_get, set, meta: AgentMetadata | null) => {
    set(activeAgentMetadataAtom, meta);
  },
);

let detachAgentsDetectedListener: UnlistenFn | null = null;
let detachHookTrustListener: UnlistenFn | null = null;

/// Wire up the `agents:detected` listener so the store reflects whatever the
/// backend currently sees. Idempotent — call once at app startup. Detaches if
/// called again (returning the prior unlisten function for tests).
export async function setupAgentListeners(): Promise<UnlistenFn> {
  detachAgentsDetectedListener?.();
  detachHookTrustListener?.();
  const detachDetected = await listen<AgentDetection[]>(
    "agents:detected",
    (event) => {
      appStore.set(availableAgentsAtom, event.payload);
      applyCodexEntry(event.payload.find((a) => a.id === "codex"));
    },
  );
  const detachHookTrust = await listen<{ agent: string; status: HookStatus }>(
    "agents:hook-trust",
    (event) => {
      if (event.payload.agent === "codex") {
        hookTrustEvents += 1;
        appStore.set(codexHookStatusAtom, event.payload.status);
        endRescan();
      }
    },
  );
  const eventsAtRequest = hookTrustEvents;
  invoke<AgentDetection[]>("list_available_agents")
    .then((agents) => {
      if (hookTrustEvents !== eventsAtRequest) return;
      applyCodexEntry(Array.isArray(agents) ? agents.find((a) => a.id === "codex") : undefined);
    })
    .catch((err) => console.warn("[agents] list_available_agents failed:", err));
  detachAgentsDetectedListener = detachDetected;
  detachHookTrustListener = detachHookTrust;
  return () => {
    detachDetected();
    detachHookTrust();
  };
}
