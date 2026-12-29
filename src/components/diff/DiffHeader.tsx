import { useSetAtom } from "jotai";
import { invoke } from "@tauri-apps/api/core";
import { Check, CircleDot, Copy, Square, SquareCheck } from "lucide-react";
import { withHiddenMarks } from "@/components/diff/HiddenChars";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";
import type { ModelSection } from "@/lib/diffModel";
import { toastsAtom } from "@/stores/toast";
import type { ViewedState } from "@/stores/viewedFiles";

// A folder only fills what the names leave, so it gives way first. It keeps room for an ellipsis, or
// one letter of it would read as part of the name.
function PathParts({ path, yields = false }: { path: string; yields?: boolean }) {
  const cut = path.lastIndexOf("/") + 1;
  const name = path.slice(cut);
  return (
    <>
      {cut > 0 && (
        <span
          data-diff-folder
          className="w-0 max-w-max grow truncate text-muted-foreground"
          style={{ minWidth: `${Math.min(cut, 3)}ch` }}
        >
          {withHiddenMarks(path.slice(0, cut))}
        </span>
      )}
      <span
        data-diff-name
        className={`min-w-0 truncate ${yields ? "shrink-[100]" : ""}`}
        style={yields ? { minWidth: `${Math.min(name.length, 6)}ch` } : undefined}
      >
        {withHiddenMarks(name)}
      </span>
    </>
  );
}

export function DiffPath({ path, renamedFrom }: { path: string; renamedFrom?: string | null }) {
  return (
    <span className="flex min-w-0">
      {renamedFrom && (
        <>
          <PathParts path={renamedFrom} yields />
          <span className="shrink-0 whitespace-pre"> → </span>
        </>
      )}
      <PathParts path={path} />
    </span>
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

export function ViewedButton({ state, onToggle }: { state: ViewedState; onToggle: () => void }) {
  const viewed = state === "viewed";
  const Icon = viewed ? SquareCheck : Square;
  return (
    <span className="flex shrink-0 items-center gap-1.5 text-[10px]">
      {state === "changed" && (
        <span className="flex items-center gap-1 text-foreground/80">
          <CircleDot size={10} aria-hidden className="text-warning" />
          <span>Changed since viewed</span>
        </span>
      )}
      <Tooltip>
        <TooltipTrigger
          render={
            <button
              type="button"
              onClick={onToggle}
              aria-pressed={viewed}
              className={`flex h-5 shrink-0 items-center gap-1 rounded px-1 font-sans transition-colors ${
                viewed
                  ? "bg-secondary text-foreground"
                  : "text-muted-foreground hover:bg-secondary hover:text-foreground"
              }`}
            />
          }
        >
          <Icon size={11} aria-hidden />
          Viewed
        </TooltipTrigger>
        <TooltipContent side="bottom" className="text-[10px]">
          {viewed ? "Remove the viewed mark (V)" : "Mark as viewed (V)"}
        </TooltipContent>
      </Tooltip>
    </span>
  );
}

export function ViewedMarkIcon({ state }: { state: ViewedState }) {
  if (state === null) return null;
  const viewed = state === "viewed";
  const Icon = viewed ? Check : CircleDot;
  return (
    <span
      role="img"
      aria-label={viewed ? "Viewed" : "Changed since viewed"}
      className={`flex shrink-0 items-center ${viewed ? "text-success" : "text-warning"}`}
    >
      <Icon size={10} aria-hidden />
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
