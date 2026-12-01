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
      <span className="flex-1">
        {notice.state === "other_thread"
          ? "Codex cambió a otra conversación. El panel de git sigue mostrando el worktree de esta sesión. Vuelve a la conversación original en Codex; el aviso desaparece con tu próximo turno en ella."
          : `Codex está trabajando en ${notice.cwd ?? "otro directorio"}, fuera del worktree de esta sesión. El panel de git no muestra esos cambios.`}
      </span>
    </div>
  );
}
