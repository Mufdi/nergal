import { useSetAtom } from "jotai";
import { invoke } from "@tauri-apps/api/core";
import { Copy } from "lucide-react";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";
import type { ModelSection } from "@/lib/diffModel";
import { toastsAtom } from "@/stores/toast";

export function DiffPath({ path }: { path: string }) {
  const cut = path.lastIndexOf("/") + 1;
  if (cut === 0) return path;
  return (
    <>
      <span data-diff-folder className="text-muted-foreground">
        {path.slice(0, cut)}
      </span>
      {path.slice(cut)}
    </>
  );
}

const BAR_SEGMENTS = 5;

function barKinds(adds: number, removes: number): ("add" | "remove" | "none")[] {
  const total = adds + removes;
  if (total === 0) return Array<"none">(BAR_SEGMENTS).fill("none");
  // Each side with a change keeps a segment, however small its share.
  const added = Math.min(
    Math.max(Math.round((BAR_SEGMENTS * adds) / total), adds > 0 ? 1 : 0),
    removes > 0 ? BAR_SEGMENTS - 1 : BAR_SEGMENTS,
  );
  return Array.from({ length: BAR_SEGMENTS }, (_, i) => (i < added ? "add" : "remove"));
}

export function DiffStat({ adds, removes }: { adds: number; removes: number }) {
  return (
    <span className="flex shrink-0 items-center gap-1.5 text-[10px] tabular-nums">
      <span className="text-green-400">+{adds}</span>
      <span className="text-red-400">-{removes}</span>
      <span aria-hidden data-diff-bar className="flex gap-px">
        {barKinds(adds, removes).map((kind, i) => (
          <span key={i} data-segment={kind} className="size-1.5 rounded-[1px]" />
        ))}
      </span>
    </span>
  );
}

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
