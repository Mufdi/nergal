import { useId, useRef, useState, type ReactNode } from "react";
import { X } from "lucide-react";
import { openPlacement } from "@/lib/sessionOpenIntent";

export interface ChipSearchEntry {
  key: string;
  label: string;
}

/// Search field with removable picks. Keys it consumes stop here, because a host such as the
/// agent picker acts on every `Enter` and `Escape` that reaches it.
export function ChipSearchInput({
  chips,
  chipIcon,
  onRemove,
  query,
  onQueryChange,
  results,
  onPick,
  placeholder,
  label,
  inputId,
  listAbove = false,
}: {
  chips: ChipSearchEntry[];
  chipIcon: ReactNode;
  onRemove: (key: string) => void;
  query: string;
  onQueryChange: (query: string) => void;
  /// Results of the current `query` only: `Enter` picks from them.
  results: ChipSearchEntry[];
  onPick: (key: string) => void;
  placeholder: string;
  label?: string;
  inputId?: string;
  listAbove?: boolean;
}) {
  const [open, setOpen] = useState(false);
  const [activeIdx, setActiveIdx] = useState(0);
  const inputRef = useRef<HTMLInputElement>(null);
  const listId = useId();
  const showList = open && results.length > 0;
  const active = Math.min(activeIdx, results.length - 1);
  const optionId = (i: number) => `${listId}-${i}`;

  function changeQuery(next: string) {
    onQueryChange(next);
    setActiveIdx(0);
    setOpen(true);
  }

  function pick(key: string) {
    onPick(key);
    changeQuery("");
  }

  function handleKeyDown(e: React.KeyboardEvent<HTMLInputElement>) {
    // WebKitGTK sends the Enter that commits a composition after compositionend, with keyCode 229.
    if (e.nativeEvent.isComposing || e.keyCode === 229) {
      e.stopPropagation();
      return;
    }
    if (e.key === "Enter") {
      if (openPlacement(e) === "beside" || !query.trim()) return;
      e.preventDefault();
      e.stopPropagation();
      if (showList) pick(results[active].key);
      return;
    }
    if (!showList) return;
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      const delta = e.key === "ArrowDown" ? 1 : -1;
      const next = Math.max(0, Math.min(active + delta, results.length - 1));
      setActiveIdx(next);
      document.getElementById(optionId(next))?.scrollIntoView({ block: "nearest" });
    } else if (e.key === "Escape") {
      setOpen(false);
    } else {
      return;
    }
    e.preventDefault();
    e.stopPropagation();
  }

  return (
    <div className="grid gap-1.5">
      {chips.length > 0 && (
        <div className="flex flex-wrap gap-1">
          {chips.map((chip) => (
            <span
              key={chip.key}
              className="inline-flex max-w-full items-center gap-1 rounded-full border border-border/60 bg-secondary/40 px-2 py-0.5 text-[11px] text-foreground"
            >
              {chipIcon}
              <span className="truncate">{chip.label}</span>
              <button
                type="button"
                aria-label={`Remove ${chip.label}`}
                onClick={() => {
                  onRemove(chip.key);
                  inputRef.current?.focus();
                }}
                onKeyDown={(e) => {
                  if (e.key === " " || (e.key === "Enter" && openPlacement(e) !== "beside")) {
                    e.stopPropagation();
                  }
                }}
                className="shrink-0 rounded text-muted-foreground/70 outline-none hover:text-foreground focus:text-foreground focus:ring-1 focus:ring-orange-500/60"
              >
                <X className="size-3" />
              </button>
            </span>
          ))}
        </div>
      )}
      <div className="relative">
        <input
          ref={inputRef}
          id={inputId}
          role="combobox"
          aria-activedescendant={showList ? optionId(active) : undefined}
          aria-label={label}
          aria-expanded={showList}
          aria-controls={listId}
          value={query}
          onChange={(e) => changeQuery(e.target.value)}
          onFocus={() => setOpen(true)}
          onBlur={() => setOpen(false)}
          onKeyDown={handleKeyDown}
          placeholder={placeholder}
          className="w-full rounded-md border border-border bg-transparent px-2 py-1 text-xs text-foreground outline-none placeholder:text-muted-foreground/50 focus:border-ring"
        />
        {showList && (
          <div
            id={listId}
            role="listbox"
            // Keeps the focus in the input, so a click or a scrollbar drag does not close the list.
            onMouseDown={(e) => e.preventDefault()}
            className={`absolute inset-x-0 z-10 max-h-52 overflow-y-auto rounded-md border border-border bg-popover shadow-lg ${
              listAbove ? "bottom-full mb-1" : "top-full mt-1"
            }`}
          >
            {results.map((r, i) => (
              <button
                key={r.key}
                id={optionId(i)}
                type="button"
                role="option"
                tabIndex={-1}
                aria-selected={i === active}
                onMouseEnter={() => setActiveIdx(i)}
                onClick={() => pick(r.key)}
                className={`flex w-full items-center gap-2 px-2 py-1.5 text-left text-xs outline-none ${
                  i === active ? "bg-secondary text-foreground" : "text-foreground/80 hover:bg-secondary/50"
                }`}
              >
                {chipIcon}
                <span className="truncate">{r.label}</span>
              </button>
            ))}
          </div>
        )}
      </div>
    </div>
  );
}
