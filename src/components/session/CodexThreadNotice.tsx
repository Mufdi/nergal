import { useAtomValue } from "jotai";
import { AlertTriangle } from "lucide-react";
import { codexThreadNoticeAtom } from "@/stores/agent";

export function CodexThreadNotice() {
  const notice = useAtomValue(codexThreadNoticeAtom);

  if (!notice) return null;

  return (
    <div
      role="alert"
      data-testid="codex-thread-notice"
      className="flex shrink-0 items-start gap-2 rounded-lg border border-yellow-500/30 bg-yellow-500/10 text-yellow-400 px-3 py-2 text-xs"
    >
      <AlertTriangle size={12} className="mt-0.5 shrink-0" />
      <span className="flex-1 min-w-0 break-words">
        {notice.state === "other_thread" ? (
          "Codex switched to another conversation. Go back to the original one; this notice clears on your next turn there."
        ) : (
          <>
            Codex is working in{" "}
            <code className="rounded bg-yellow-500/20 px-1 font-mono text-[10px] break-all">
              {notice.cwd ?? "another directory"}
            </code>
            , outside this session's worktree. The git panel does not show those changes.
          </>
        )}
      </span>
    </div>
  );
}
