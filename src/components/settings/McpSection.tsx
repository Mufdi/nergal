import { useAtom, useSetAtom, useStore } from "jotai";
import { configAtom, settingsOpenAtom } from "@/stores/config";
import { openAgentActivityView } from "@/stores/agentActivity";
import { confirm } from "@/lib/confirm";
import { freeModeDisabled, nextAgentControl } from "@/lib/agentControlSwitches";
import type { AgentControlConfig } from "@/lib/types";
import { Button } from "@/components/ui/button";
import { toastsAtom } from "@/stores/toast";
import { invoke } from "@/lib/tauri";
import { Switch } from "@/components/ui/switch";
import { SummarySection } from "./SummarySection";

const DEFAULT_THREAD_DEADLINE_SECS = 3600;

export function McpSection() {
  const [config, setConfig] = useAtom(configAtom);
  const setToasts = useSetAtom(toastsAtom);
  const store = useStore();

  async function toggle(enabled: boolean) {
    setConfig((p) => ({ ...p, mcp_server_enabled: enabled })); // optimistic
    try {
      await invoke("mcp_set_enabled", { enabled });
      setToasts({
        message: "MCP server",
        description: enabled
          ? "Enabled — registered with Claude Code."
          : "Disabled — deregistered from Claude Code.",
        type: "success",
      });
    } catch (e) {
      setConfig((p) => ({ ...p, mcp_server_enabled: !enabled })); // rollback
      setToasts({ message: "MCP server", description: String(e), type: "error" });
    }
  }

  const worktreesEnabled = config.agent_spawned_worktrees?.enabled ?? false;
  async function toggleWorktrees(enabled: boolean) {
    setConfig((p) => ({
      ...p,
      agent_spawned_worktrees: {
        enabled,
        request_timeout_secs: p.agent_spawned_worktrees?.request_timeout_secs ?? 3600,
        max_pending_per_session: p.agent_spawned_worktrees?.max_pending_per_session ?? 3,
        soft_worktree_cap: p.agent_spawned_worktrees?.soft_worktree_cap ?? 0,
      },
    })); // optimistic
    try {
      await invoke("agent_worktrees_set_enabled", { enabled });
      setToasts({
        message: "Agent-spawned worktrees",
        description: enabled
          ? "Enabled — agents can request a worktree session (you approve each one)."
          : "Disabled — requests are refused.",
        type: "success",
      });
    } catch (e) {
      setConfig((p) => ({
        ...p,
        agent_spawned_worktrees: {
          ...(p.agent_spawned_worktrees ?? {
            request_timeout_secs: 3600,
            max_pending_per_session: 3,
            soft_worktree_cap: 0,
          }),
          enabled: !enabled,
        },
      })); // rollback
      setToasts({ message: "Agent-spawned worktrees", description: String(e), type: "error" });
    }
  }

  const crossEnabled = config.cross_session?.enabled ?? false;
  async function toggleCrossSession(enabled: boolean) {
    setConfig((p) => ({
      ...p,
      cross_session: {
        enabled,
        max_hops: p.cross_session?.max_hops ?? 4,
        deadline_secs: p.cross_session?.deadline_secs ?? DEFAULT_THREAD_DEADLINE_SECS,
      },
    })); // optimistic
    try {
      await invoke("cross_session_set_enabled", { enabled });
      setToasts({
        message: "Cross-session messaging",
        description: enabled
          ? "Enabled — agents can message each other's live sessions."
          : "Disabled — all delivery halted.",
        type: "success",
      });
    } catch (e) {
      setConfig((p) => ({
        ...p,
        cross_session: { ...(p.cross_session ?? { max_hops: 4, deadline_secs: DEFAULT_THREAD_DEADLINE_SECS }), enabled: !enabled },
      })); // rollback
      setToasts({ message: "Cross-session messaging", description: String(e), type: "error" });
    }
  }

  const agentControl: AgentControlConfig = config.agent_control ?? { enabled: false, free_mode: false };
  async function setAgentControl(patch: Partial<AgentControlConfig>) {
    const previous = agentControl;
    setConfig((p) => ({ ...p, agent_control: nextAgentControl(previous, patch) })); // optimistic
    try {
      await invoke("agent_control_set", { enabled: patch.enabled ?? null, freeMode: patch.free_mode ?? null });
    } catch (e) {
      setConfig((p) => ({ ...p, agent_control: previous })); // rollback
      setToasts({ message: "Agent control", description: String(e), type: "error" });
    }
  }

  async function toggleFreeMode(enabled: boolean) {
    if (enabled) {
      const ok = await confirm({
        title: "Turn on free mode?",
        body: "Agents will run destructive commands without asking you: code-execution settings, capability switches and worktree escalation inputs. Every action stays logged.",
        confirmLabel: "Turn on",
        destructive: true,
        enterConfirms: false,
      });
      if (!ok) return;
    }
    await setAgentControl({ free_mode: enabled });
  }

  return (
    <div className="space-y-4 pt-1">
      <div className="flex items-start gap-3 text-sm">
        <Switch
          id="setting-mcp_server_enabled"
          checked={config.mcp_server_enabled}
          onCheckedChange={toggle}
          aria-label="Expose session directory to agents"
          className="mt-1"
        />
        <label htmlFor="setting-mcp_server_enabled" className="flex flex-col gap-0.5 cursor-pointer">
          <span className="font-medium">Expose session directory to agents (MCP)</span>
          <span className="text-xs text-muted-foreground">
            Lets the agents you run discover their sibling sessions
            (<code className="text-[11px]">whoami</code>, <code className="text-[11px]">list_sessions</code>,
            {" "}<code className="text-[11px]">get_session</code>) over a local, uid-restricted socket, and
            registers a <code className="text-[11px]">nergal mcp</code> server with Claude Code.
          </span>
        </label>
      </div>
      <p className="rounded-md border border-border/40 bg-muted/30 px-3 py-2 text-xs text-muted-foreground">
        When enabled, any process running as your user that reaches the socket can read every live
        session's metadata (workspace paths, branch, recently-touched files) across all workspaces.
        The uid is the only access boundary — this is a single-user desktop posture. Off by default.
      </p>
      <div className="flex items-start gap-3 border-t border-border/40 pt-4 text-sm">
        <Switch
          id="setting-cross_session_enabled"
          checked={crossEnabled}
          onCheckedChange={toggleCrossSession}
          aria-label="Enable cross-session messaging"
          className="mt-1"
        />
        <label htmlFor="setting-cross_session_enabled" className="flex flex-col gap-0.5 cursor-pointer">
          <span className="font-medium">Cross-session messaging</span>
          <span className="text-xs text-muted-foreground">
            Lets a live session's agent message another live session
            (<code className="text-[11px]">send_to_session</code>, <code className="text-[11px]">read_messages</code>).
            nergal routes delivery by waking the target's terminal. Relayed context is labeled advisory,
            never carrying your authority. This is the master kill-switch — off halts all delivery.
            Requires the MCP server above to be enabled.
          </span>
        </label>
      </div>
      <div className="flex items-start gap-3 border-t border-border/40 pt-4 text-sm">
        <Switch
          id="setting-agent_spawned_worktrees_enabled"
          checked={worktreesEnabled}
          onCheckedChange={toggleWorktrees}
          aria-label="Enable agent-spawned worktree sessions"
          className="mt-1"
        />
        <label
          htmlFor="setting-agent_spawned_worktrees_enabled"
          className="flex flex-col gap-0.5 cursor-pointer"
        >
          <span className="font-medium">Agent-spawned worktree sessions</span>
          <span className="text-xs text-muted-foreground">
            Lets an agent <em>request</em> a new dedicated worktree session
            (<code className="text-[11px]">create_worktree_session</code>) under an active
            workspace. Every request waits for your explicit approval in a gate that shows the
            requesting session, prompt, target agent and permission preset — nothing is created
            until you approve, unless Agent control below approves it for you. The most resource-sensitive capability; off by default. Requires
            the MCP server above to be enabled.
          </span>
        </label>
      </div>
      <div className="space-y-3 border-t border-border/40 pt-4">
        <div className="flex items-start gap-3 text-sm">
          <Switch
            id="setting-agent_control_enabled"
            checked={agentControl.enabled}
            onCheckedChange={(enabled) => void setAgentControl({ enabled })}
            aria-label="Enable agent control"
            className="mt-1"
          />
          <label htmlFor="setting-agent_control_enabled" className="flex flex-col gap-0.5 cursor-pointer">
            <span className="font-medium">Agent control</span>
            <span className="text-xs text-muted-foreground">
              Lets agents and terminals of your user drive Nergal through{" "}
              <code className="text-[11px]">nergal ctl</code>: settings, themes, sessions and worktrees. Every
              call is logged in Agent activity. Destructive calls wait for your confirmation. Also approves agent
              worktree requests without a gate popup when they carry no escalation input. Off by default.
            </span>
          </label>
        </div>
        <div className="flex items-start gap-3 text-sm">
          <Switch
            id="setting-agent_control_free_mode"
            checked={agentControl.free_mode}
            disabled={freeModeDisabled(agentControl)}
            onCheckedChange={(enabled) => void toggleFreeMode(enabled)}
            aria-label="Enable free mode"
            className="mt-1"
          />
          <label
            htmlFor="setting-agent_control_free_mode"
            className={`flex flex-col gap-0.5 ${freeModeDisabled(agentControl) ? "opacity-60" : "cursor-pointer"}`}
          >
            <span className="font-medium">Free mode</span>
            <span className="text-xs text-muted-foreground">
              Skips the confirmation for destructive calls. Turning a switch on always asks. Available only while
              agent control is on.
            </span>
          </label>
        </div>
        <Button
          variant="outline"
          size="sm"
          onClick={() => {
            store.set(settingsOpenAtom, false);
            openAgentActivityView(store);
          }}
        >
          Open agent activity
        </Button>
      </div>
      <SummarySection />
    </div>
  );
}
