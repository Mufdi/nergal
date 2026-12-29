import { useSetAtom } from "jotai";
import { invoke } from "@tauri-apps/api/core";
import { Copy } from "lucide-react";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";
import type { ModelSection } from "@/lib/diffModel";
import { toastsAtom } from "@/stores/toast";

export function CopyDiffButton({ sections }: { sections: ModelSection[] }) {
  const setToasts = useSetAtom(toastsAtom);

  function copyDiff() {
    const text = sections.map((section) => section.text).join("");
    void invoke("terminal_clipboard_write", { text })
      .then(() => setToasts({ message: "Diff copied", type: "success", skipHistory: true }))
      .catch(() => setToasts({ message: "Copy failed", type: "error", skipHistory: true }));
  }

  return (
    <Tooltip>
      <TooltipTrigger
        render={
          <button
            type="button"
            onClick={copyDiff}
            className="flex size-5 shrink-0 items-center justify-center rounded text-muted-foreground hover:bg-secondary hover:text-foreground transition-colors"
            aria-label="Copy diff"
          />
        }
      >
        <Copy size={11} />
      </TooltipTrigger>
      <TooltipContent side="bottom" className="text-[10px]">Copy diff</TooltipContent>
    </Tooltip>
  );
}
