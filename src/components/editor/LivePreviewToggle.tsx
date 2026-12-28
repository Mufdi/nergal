import { Eye } from "lucide-react";
import { ShortcutKbd } from "@/components/ui/ShortcutKbd";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";
import { cn } from "@/lib/utils";

interface LivePreviewToggleProps {
  live: boolean;
  onToggle: () => void;
  /// False where the key of the mode does something else.
  shortcut?: boolean;
}

export function LivePreviewToggle({ live, onToggle, shortcut = true }: LivePreviewToggleProps) {
  return (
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
              "flex size-5 cursor-pointer items-center justify-center rounded transition-colors hover:bg-secondary/60 hover:text-foreground focus:outline-none focus:ring-1 focus:ring-inset focus:ring-ring",
              live ? "bg-secondary text-foreground" : "text-muted-foreground",
            )}
          />
        }
      >
        <Eye size={12} />
      </TooltipTrigger>
      <TooltipContent side="bottom" className="text-[10px]">
        Live preview
        {shortcut && <ShortcutKbd action="toggle-markdown-preview" spaced={false} />}
      </TooltipContent>
    </Tooltip>
  );
}
