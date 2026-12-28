import { Eye } from "lucide-react";
import { ShortcutKbd } from "@/components/ui/ShortcutKbd";
import { Tooltip, TooltipContent, TooltipProvider, TooltipTrigger } from "@/components/ui/tooltip";
import { cn } from "@/lib/utils";

export function LivePreviewToggle({ live, onToggle }: { live: boolean; onToggle: () => void }) {
  return (
    <TooltipProvider delay={0}>
      <Tooltip>
        <TooltipTrigger
          render={
            <button
              type="button"
              aria-label="Live preview"
              aria-pressed={live}
              onClick={onToggle}
              // A panel header starts a drag on pointer down.
              onPointerDown={(e) => e.stopPropagation()}
              // The focus stays in the editor.
              onMouseDown={(e) => e.preventDefault()}
              className={cn(
                "flex size-5 cursor-pointer items-center justify-center rounded transition-colors hover:bg-secondary/60 hover:text-foreground",
                live ? "bg-secondary text-foreground" : "text-muted-foreground",
              )}
            />
          }
        >
          <Eye size={12} />
        </TooltipTrigger>
        <TooltipContent>
          Live preview
          <ShortcutKbd action="toggle-markdown-preview" spaced={false} />
        </TooltipContent>
      </Tooltip>
    </TooltipProvider>
  );
}
