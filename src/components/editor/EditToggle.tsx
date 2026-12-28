import { Pencil } from "lucide-react";
import { ShortcutKbd } from "@/components/ui/ShortcutKbd";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";
import { cn } from "@/lib/utils";

interface EditToggleProps {
  editing: boolean;
  /// Why the text cannot be edited, `null` when it can.
  readOnlyReason: string | null;
  onToggle: () => void;
}

export function EditToggle({ editing, readOnlyReason, onToggle }: EditToggleProps) {
  const disabled = readOnlyReason !== null;
  return (
    <Tooltip>
      <TooltipTrigger
        render={
          <button
            type="button"
            aria-label="Edit"
            aria-pressed={editing}
            // Not `disabled`: a disabled button gets no hover, so its reason could not be read.
            aria-disabled={disabled}
            aria-description={readOnlyReason ?? undefined}
            onClick={() => !disabled && onToggle()}
            className={cn(
              "flex size-5 items-center justify-center rounded hover:bg-secondary hover:text-foreground aria-disabled:opacity-70 focus:outline-none focus:ring-1 focus:ring-inset focus:ring-ring",
              editing ? "bg-secondary text-foreground" : "text-muted-foreground",
            )}
          />
        }
      >
        <Pencil size={12} />
      </TooltipTrigger>
      <TooltipContent side="bottom" className="text-[10px]">
        {readOnlyReason ?? (
          <>
            Edit
            <ShortcutKbd action="toggle-markdown-preview" spaced={false} />
          </>
        )}
      </TooltipContent>
    </Tooltip>
  );
}
