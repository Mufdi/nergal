import { useCallback } from "react";
import { useAtomValue, useSetAtom } from "jotai";
import { CodeEditor } from "@/components/editor/CodeEditor";
import { setDirtyAction } from "@/stores/rightPanel";
import { activeSessionIdAtom } from "@/stores/workspace";

export function FileTabEditor({ tabId, filePath, sessionId, gotoLine }: { tabId: string; filePath: string; sessionId: string; gotoLine: number | null }) {
  const setDirty = useSetAtom(setDirtyAction);
  // The panel only renders the active session's tabs, so the session active at
  // render owns this tab; by the time a session switch unmounts the editor the
  // active session is already another one. Keying by it gives each session's
  // tab its own editor, whose unmount clears the marker of the right tab.
  const ownerSession = useAtomValue(activeSessionIdAtom);
  const handleDirtyChange = useCallback((dirty: boolean) => {
    setDirty({ tabId, dirty, sessionId: ownerSession });
  }, [tabId, ownerSession, setDirty]);
  return <CodeEditor key={ownerSession ?? ""} filePath={filePath} sessionId={sessionId} gotoLine={gotoLine} onDirtyChange={handleDirtyChange} />;
}
