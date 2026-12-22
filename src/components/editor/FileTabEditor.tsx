import { useAtomValue } from "jotai";
import { CodeEditor } from "@/components/editor/CodeEditor";
import { activeSessionIdAtom } from "@/stores/workspace";

export function FileTabEditor({ tabId, filePath, sessionId, gotoLine }: { tabId: string; filePath: string; sessionId: string; gotoLine: number | null }) {
  // The panel only renders the active session's tabs, so the session active at
  // render owns this tab; by the time a session switch unmounts the editor the
  // active session is already another one. Keying by it gives each session's
  // tab its own editor.
  const owner = useAtomValue(activeSessionIdAtom) ?? "";
  return (
    <CodeEditor
      key={JSON.stringify([owner, tabId, sessionId, filePath])}
      owner={owner}
      tabId={tabId}
      filePath={filePath}
      sessionId={sessionId}
      gotoLine={gotoLine}
    />
  );
}
