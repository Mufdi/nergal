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

export function AgentControlSection() {
  const [config, setConfig] = useAtom(configAtom);
  const setToasts = useSetAtom(toastsAtom);
  const store = useStore();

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
    <div className="space-y-3 pt-1">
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
  );
}
