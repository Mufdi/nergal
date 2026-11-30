import { useAtomValue, useSetAtom } from "jotai";
import { AlertTriangle } from "lucide-react";
import { Button } from "@/components/ui/button";
import { codexHookNoticeVisibleAtom, codexRescanBusyAtom, rescanCodexHooks } from "@/stores/agent";
import { toastsAtom } from "@/stores/toast";

export function CodexHookNotice() {
  const visible = useAtomValue(codexHookNoticeVisibleAtom);
  const busy = useAtomValue(codexRescanBusyAtom);
  const addToast = useSetAtom(toastsAtom);

  if (!visible) return null;

  const rescan = async () => {
    try {
      await rescanCodexHooks();
    } catch (err) {
      console.warn("[agents] refresh failed:", err);
      addToast({
        message: "No se pudo reescanear",
        description: "Inténtalo de nuevo en unos segundos.",
        type: "error",
      });
    }
  };

  return (
    <div
      role="alert"
      data-testid="codex-hook-notice"
      className="flex shrink-0 items-start gap-2 rounded-lg border border-yellow-500/30 bg-yellow-500/10 px-3 py-2 text-xs text-yellow-400"
    >
      <AlertTriangle size={12} className="mt-0.5 shrink-0" />
      <span className="flex-1">
        Codex no está ejecutando los hooks de Nergal. Apruébalos y actívalos con{" "}
        <code className="rounded bg-yellow-500/20 px-1 font-mono text-[10px]">/hooks</code> en Codex,
        y luego pulsa Reescanear.
      </span>
      <Button
        type="button"
        variant="outline"
        size="xs"
        data-testid="codex-hook-notice-rescan"
        disabled={busy}
        onClick={rescan}
        className="border-yellow-500/30 text-yellow-400 hover:bg-yellow-500/20 focus:ring-1 focus:ring-inset focus:ring-primary"
      >
        Reescanear
      </Button>
    </div>
  );
}
