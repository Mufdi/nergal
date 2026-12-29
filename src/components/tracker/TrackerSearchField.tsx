import type { KeyboardEvent, Ref } from "react";
import { Search, X } from "lucide-react";

export function TrackerSearchField({
  ref,
  value,
  onChange,
  label,
  onUp,
  onDown,
  onEnter,
  onLeave,
}: {
  ref: Ref<HTMLInputElement>;
  value: string;
  onChange: (value: string) => void;
  label: string;
  onUp: () => void;
  onDown: () => void;
  onEnter: () => void;
  onLeave: () => void;
}) {
  // e.key, not e.code: WebKitGTK native key events can arrive without `code`.
  function onKeyDown(e: KeyboardEvent<HTMLInputElement>) {
    if (e.nativeEvent.isComposing || e.ctrlKey || e.altKey || e.metaKey || e.shiftKey) return;
    const act = {
      ArrowUp: onUp,
      ArrowDown: onDown,
      Enter: onEnter,
      Escape: value ? () => onChange("") : onLeave,
    }[e.key];
    if (!act) return;
    e.preventDefault();
    e.stopPropagation();
    act();
  }

  return (
    <div className="shrink-0 border-b border-border/50 px-2 py-1.5">
      <div className="relative">
        <Search
          size={11}
          aria-hidden
          className="pointer-events-none absolute left-2 top-1/2 -translate-y-1/2 text-muted-foreground"
        />
        <input
          ref={ref}
          value={value}
          onChange={(e) => onChange(e.target.value)}
          onKeyDown={onKeyDown}
          placeholder={label}
          aria-label={label}
          className="nergal-focus-ring h-6 w-full rounded-md border border-border/40 bg-muted/40 px-6 text-[11px] text-foreground outline-none placeholder:text-muted-foreground/60"
        />
        {value && (
          <button
            type="button"
            aria-label="Clear search"
            onClick={(e) => {
              onChange("");
              e.currentTarget.parentElement?.querySelector("input")?.focus();
            }}
            className="absolute right-1 top-1/2 flex size-4 -translate-y-1/2 items-center justify-center rounded text-muted-foreground transition-colors hover:bg-secondary/60 hover:text-foreground"
          >
            <X size={11} />
          </button>
        )}
      </div>
    </div>
  );
}
