import { CodeEditor } from "@/components/editor/CodeEditor";

export function FileTabEditor({ filePath, sessionId, gotoLine }: { tabId: string; filePath: string; sessionId: string; gotoLine: number | null }) {
  return <CodeEditor filePath={filePath} sessionId={sessionId} gotoLine={gotoLine} />;
}
