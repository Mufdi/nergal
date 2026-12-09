import { useState, useEffect, useRef, useId } from "react";
import { KeyHints, type KeyHint } from "@/components/ui/KeyHints";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";

export interface PickerOption {
  id: string;
  label: string;
  dots?: readonly string[];
  destructive?: boolean;
  separated?: boolean;
}

interface Props<T extends PickerOption> {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  title: string;
  description?: string;
  ariaLabel: string;
  options: T[];
  onPick: (option: T) => void;
  confirmLabel: string;
}

export function PickerDialog<T extends PickerOption>({
  open,
  onOpenChange,
  title,
  description,
  ariaLabel,
  options,
  onPick,
  confirmLabel,
}: Props<T>) {
  const [selectedIdx, setSelectedIdx] = useState(0);
  const listRef = useRef<HTMLDivElement>(null);
  const baseId = useId();
  const optionId = (id: string) => `${baseId}-${id}`;

  useEffect(() => {
    if (!open) return;
    setSelectedIdx(0);
    requestAnimationFrame(() => listRef.current?.focus());
  }, [open]);

  useEffect(() => {
    setSelectedIdx((i) => Math.min(i, Math.max(0, options.length - 1)));
  }, [options.length]);

  useEffect(() => {
    if (!open) return;
    const id = options[selectedIdx]?.id;
    if (!id) return;
    document.getElementById(optionId(id))?.scrollIntoView({ block: "nearest" });
  });

  function pick(option: T | undefined) {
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

  const hints: KeyHint[] = [
    { keys: "↑↓", label: "navigate" },
    { keys: "Enter", label: confirmLabel },
    { keys: "Esc", label: "cancel" },
  ];

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="sm:max-w-md">
        <DialogHeader className="pr-8">
          <DialogTitle>{title}</DialogTitle>
          {description && <DialogDescription>{description}</DialogDescription>}
        </DialogHeader>
        <div
          ref={listRef}
          tabIndex={0}
          role="listbox"
          aria-label={ariaLabel}
          aria-activedescendant={options[selectedIdx] ? optionId(options[selectedIdx].id) : undefined}
          onKeyDown={handleKeyDown}
          className="flex flex-col gap-1 max-h-72 overflow-y-auto outline-none"
        >
          {options.map((option, i) => {
            const selected = i === selectedIdx;
            return (
              <div key={option.id} className={option.separated ? "mt-1 border-t border-border/60 pt-2" : undefined}>
                <button
                  id={optionId(option.id)}
                  data-nav-item
                  data-nav-selected={selected ? "true" : undefined}
                  tabIndex={-1}
                  type="button"
                  role="option"
                  onMouseEnter={() => setSelectedIdx(i)}
                  aria-selected={selected}
                  onClick={() => pick(option)}
                  className={`flex w-full items-center gap-2 rounded-md border px-3 py-2 text-left text-[11px] transition-colors ${
                    option.destructive
                      ? selected
                        ? "border-destructive bg-destructive/20 text-destructive"
                        : "border-destructive/40 bg-destructive/10 text-destructive"
                      : selected
                        ? "border-orange-500 bg-orange-500/10 text-foreground"
                        : "border-border bg-card text-foreground/70 hover:bg-secondary hover:text-foreground"
                  }`}
                >
                  {option.dots && option.dots.length > 0 && (
                    <span className="flex shrink-0 items-center gap-1" aria-hidden="true">
                      {option.dots.map((dot, di) => (
                        <span key={di} className={`size-2 rounded-full ${dot}`} />
                      ))}
                    </span>
                  )}
                  <span className="flex-1 truncate">{option.label}</span>
                </button>
              </div>
            );
          })}
        </div>
        <KeyHints hints={hints} />
      </DialogContent>
    </Dialog>
  );
}
