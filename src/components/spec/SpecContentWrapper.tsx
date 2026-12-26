import { useCallback } from "react";
import { useAtomValue, useSetAtom } from "jotai";
import { SpecPanel } from "@/components/spec/SpecPanel";
import { setDirtyAction } from "@/stores/rightPanel";
import { activeSessionIdAtom } from "@/stores/workspace";

interface SpecContentWrapperProps {
  tabId: string;
  changeName: string;
  initialSpecPath?: string;
}

export function SpecContentWrapper({ tabId, changeName, initialSpecPath }: SpecContentWrapperProps) {
  const setDirty = useSetAtom(setDirtyAction);
  // Reading the active session here (instead of taking it as a prop baked at
  // tab-open time) makes the spec list+content follow worktree switches, so a
  // tab opened in worktree A re-resolves through worktree B when the user
  // switches sessions (BUG-03 strict intent).
  const sessionId = useAtomValue(activeSessionIdAtom);
  const handleDirtyChange = useCallback((dirty: boolean) => {
    setDirty({ tabId, dirty });
  }, [tabId, setDirty]);
  if (!sessionId) {
    return (
      <div className="flex h-full items-center justify-center">
        <span className="text-sm text-muted-foreground">No active session</span>
      </div>
    );
  }
  return (
    <SpecPanel
      // Nothing of the previous session (choice, open spec, pending reads) may survive a switch.
      key={sessionId}
      tabId={tabId}
      changeName={changeName}
      sessionId={sessionId}
      initialSpecPath={initialSpecPath}
      onDirtyChange={handleDirtyChange}
    />
  );
}
