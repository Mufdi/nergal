import { useState, useEffect, useRef, useId } from "react";
import { KeyHints } from "@/components/ui/KeyHints";
import { Dialog, DialogContent, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import type { ClearChatsOption } from "@/lib/sidebarConversations";

interface Props {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  options: ClearChatsOption[];
  onPick: (option: ClearChatsOption) => void;
}

export function ClearChatsDialog({ open, onOpenChange, options, onPick }: Props) {
  const [selectedIdx, setSelectedIdx] = useState(0);
  const listRef = useRef<HTMLDivElement>(null);
  const baseId = useId();
  const optionId = (id: string) => `${baseId}-${id}`;

  useEffect(() => {
    if (!open) return;
    setSelectedIdx(0);
    requestAnimationFrame(() => listRef.current?.focus());
  }, [open]);

  function pick(option: ClearChatsOption | undefined) {
    if (!option) return;
    onPick(option);
    onOpenChange(false);
  }

  function handleKeyDown(e: React.KeyboardEvent<HTMLDivElement>) {
    if (options.length === 0) return;
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      e.stopPropagation();
      const step = e.key === "ArrowDown" ? 1 : -1;
      setSelectedIdx((i) => (i + step + options.length) % options.length);
    } else if (e.key === "Enter") {
      e.preventDefault();
      e.stopPropagation();
      pick(options[selectedIdx]);
    }
  }

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>Clear chats — pick a conversation</DialogTitle>
        </DialogHeader>
        <div
          ref={listRef}
          tabIndex={0}
          role="listbox"
          aria-label="Conversations to delete"
          aria-activedescendant={options[selectedIdx] ? optionId(options[selectedIdx].id) : undefined}
          onKeyDown={handleKeyDown}
          className="flex flex-col gap-1 max-h-72 overflow-y-auto outline-none rounded focus:ring-1 focus:ring-orange-500/50"
        >
          {options.map((option, i) => (
            <button
              key={option.id}
              id={optionId(option.id)}
              data-nav-item
              tabIndex={-1}
              role="option"
              onMouseEnter={() => setSelectedIdx(i)}
              aria-selected={i === selectedIdx}
              onClick={() => pick(option)}
              className={`flex items-center gap-2 rounded-md px-3 py-2 text-left text-[11px] transition-colors ${
                option.destructive
                  ? i === selectedIdx
                    ? "border border-destructive bg-destructive/20 text-destructive"
                    : "border border-destructive/40 bg-destructive/10 text-destructive"
                  : i === selectedIdx
                    ? "border border-orange-500 bg-orange-500/10 text-foreground"
                    : "border border-border bg-card text-foreground/70 hover:bg-secondary hover:text-foreground"
              }`}
            >
              <span className="flex-1 truncate">{option.label}</span>
            </button>
          ))}
        </div>
        <KeyHints
          hints={[
            { keys: "↑↓", label: "navigate" },
            { keys: "Enter", label: "delete" },
            { keys: "Esc", label: "cancel" },
          ]}
        />
      </DialogContent>
    </Dialog>
  );
}
