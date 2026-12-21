import { useAtomValue, useSetAtom } from "jotai";
import { Bot } from "lucide-react";
import { browserAgentStateAtom, indicatedSessions, stopIndicatedAgentsAction } from "@/stores/browserAgent";

export function BrowserAgentChip() {
  const states = useAtomValue(browserAgentStateAtom);
  const stop = useSetAtom(stopIndicatedAgentsAction);
  if (indicatedSessions(states, Date.now()).length === 0) return null;

  return (
    <div
      role="status"
      className="flex items-center gap-1 rounded bg-primary/15 px-1.5 py-0 text-[10px] text-primary"
    >
      <Bot className="size-3 shrink-0" />
      Agent using browser
      <button
        type="button"
        aria-label="Stop agents using the browser"
        onClick={() => void stop().catch(() => {})}
        className="nergal-focus-ring rounded px-1 text-[9px] font-medium uppercase tracking-wider hover:bg-primary/20"
      >
        Stop
      </button>
    </div>
  );
}
