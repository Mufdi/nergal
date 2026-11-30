import { useState } from "react";
import { useAtomValue } from "jotai";
import { AlertTriangle } from "lucide-react";
import { codexHookNoticeVisibleAtom, refreshAgents } from "@/stores/agent";

export function CodexHookNotice() {
  const visible = useAtomValue(codexHookNoticeVisibleAtom);
  const [busy, setBusy] = useState(false);

  if (!visible) return null;

  const rescan = async () => {
    setBusy(true);
    try {
      await refreshAgents();
    } catch (err) {
      console.warn("[agents] refresh failed:", err);
    } finally {
      setBusy(false);
    }
  };

  return (
    <div
      role="status"
      data-testid="codex-hook-notice"
      className="flex shrink-0 items-start gap-2 rounded-md border border-amber-500/40 bg-amber-500/10 px-3 py-2 text-xs text-amber-500"
    >
      <AlertTriangle size={12} className="mt-0.5 shrink-0" />
      <span className="flex-1">
        Codex no está ejecutando los hooks de Nergal. Apruébalos y actívalos con{" "}
        <code className="rounded bg-amber-500/20 px-1 font-mono text-[10px]">/hooks</code> en Codex,
        y luego pulsa Reescanear.
      </span>
      <button
        type="button"
        data-testid="codex-hook-notice-rescan"
        disabled={busy}
        onClick={rescan}
        className="shrink-0 rounded border border-amber-500/40 px-2 py-0.5 text-amber-500 hover:bg-amber-500/20 disabled:opacity-50"
      >
        Reescanear
      </button>
    </div>
  );
}
