import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import { ChevronDown, ChevronUp, X } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Kbd } from "@/components/ui/kbd";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";
import { findBarKeyAction, findBarKeyInput } from "./findBarEvent";
import type { FindController } from "./terminalFind";

interface TerminalFindBarProps {
  controller: FindController;
  counter: string;
  onClose: () => void;
  registerInput: (input: HTMLInputElement | null) => void;
}

function ActionTooltip({ label, keys, children }: { label: string; keys?: string; children: React.ReactElement }) {
  return (
    <Tooltip>
      <TooltipTrigger render={children} />
      <TooltipContent side="bottom">
        {label}
        {keys && <Kbd keys={keys} />}
      </TooltipContent>
    </Tooltip>
  );
}

export function TerminalFindBar({ controller, counter, onClose, registerInput }: TerminalFindBarProps) {
  const [query, setQuery] = useState("");
  const [caseSensitive, setCaseSensitive] = useState(controller.isCaseSensitive());
  const rootRef = useRef<HTMLDivElement>(null);
  const inputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    registerInput(inputRef.current);
    inputRef.current?.focus();
    return () => registerInput(null);
  }, [registerInput]);

  function cycleTab(e: KeyboardEvent) {
    const focusable = Array.from(rootRef.current?.querySelectorAll<HTMLElement>("input, button") ?? []);
    if (focusable.length === 0) return;
    const index = focusable.indexOf(document.activeElement as HTMLElement);
    const next = e.shiftKey ? index - 1 : index + 1;
    focusable[(next + focusable.length) % focusable.length].focus();
  }

  function onKeyDown(e: KeyboardEvent) {
    e.stopPropagation();
    const action = findBarKeyAction(findBarKeyInput(e), e.target === inputRef.current);
    if (action === null) return;
    e.preventDefault();
    if (action === "close") onClose();
    else if (action === "cycle") cycleTab(e);
    else controller.enter(action === "previous");
  }

  return (
    <div
      ref={rootRef}
      role="search"
      onKeyDown={onKeyDown}
      className="flex max-w-full items-center gap-1 rounded-lg border border-border bg-card p-1 shadow-lg"
    >
      <Input
        ref={inputRef}
        value={query}
        placeholder="Find"
        aria-label="Find in terminal"
        spellCheck={false}
        autoComplete="off"
        className="h-6 w-44 min-w-0 flex-1 text-xs md:text-xs"
        onChange={(e) => {
          setQuery(e.target.value);
          controller.setQuery(e.target.value);
        }}
      />
      <span className="min-w-16 px-1 text-center text-[11px] text-muted-foreground" aria-live="polite">
        {counter}
      </span>
      <ActionTooltip label="Match case">
        <Button
          variant={caseSensitive ? "secondary" : "ghost"}
          size="xs"
          className="nergal-focus-ring"
          aria-label="Match case"
          aria-pressed={caseSensitive}
          onClick={() => {
            setCaseSensitive(!caseSensitive);
            controller.setCaseSensitive(!caseSensitive);
          }}
        >
          Aa
        </Button>
      </ActionTooltip>
      <ActionTooltip label="Previous match" keys="shift+enter">
        <Button variant="ghost" size="icon-xs" className="nergal-focus-ring" aria-label="Previous match" onClick={() => controller.enter(true)}>
          <ChevronUp />
        </Button>
      </ActionTooltip>
      <ActionTooltip label="Next match" keys="enter">
        <Button variant="ghost" size="icon-xs" className="nergal-focus-ring" aria-label="Next match" onClick={() => controller.enter(false)}>
          <ChevronDown />
        </Button>
      </ActionTooltip>
      <ActionTooltip label="Close" keys="escape">
        <Button variant="ghost" size="icon-xs" className="nergal-focus-ring" aria-label="Close find" onClick={onClose}>
          <X />
        </Button>
      </ActionTooltip>
    </div>
  );
}
