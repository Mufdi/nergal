import { PanelRight } from "lucide-react";
import { ObsidianIcon } from "@/components/icons/ObsidianIcon";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";
import { PriorityIcon } from "@/components/clickup/PriorityIcon";
import { LinearStatusIcon } from "@/components/linear/LinearStatusIcon";
import { LINEAR_ACTION_LABELS, type VaultRow } from "@/stores/linear";
import { vaultRowAttributes } from "@/stores/linearVaultRow";

const PRIORITY_BY_NAME: Record<string, string> = {
  urgent: "urgent",
  high: "high",
  medium: "normal",
  low: "low",
};

export function vaultPriority(name: string | undefined): string | null {
  return PRIORITY_BY_NAME[(name ?? "").trim().toLowerCase()] ?? null;
}

export function VaultIssueRow({
  row,
  onOpen,
  onOpenObsidian,
  onOpenTab,
}: {
  row: VaultRow;
  selected?: boolean;
  onOpen: () => void;
  onOpenObsidian: () => void;
  onOpenTab: () => void;
}) {
  const priority = vaultPriority(row.vault.linearPriority);
  return (
    <div
      role="button"
      tabIndex={-1}
      {...vaultRowAttributes(row)}
      onClick={onOpen}
      style={{ paddingLeft: 12 }}
      className="group flex w-full cursor-pointer items-center gap-1.5 py-1 pr-3 text-left transition-colors hover:bg-secondary/40"
    >
      <span className="w-3.5 shrink-0" aria-hidden />
      <PriorityIcon priority={priority} size={12} className="shrink-0" />
      <LinearStatusIcon
        stateType={row.stateType}
        color={null}
        size={13}
        className="shrink-0"
        title={row.stateName}
      />
      <span className="shrink-0 font-mono text-[10px] tabular-nums text-muted-foreground/60">{row.id}</span>
      <Tooltip>
        <TooltipTrigger
          render={<span tabIndex={-1} className="min-w-0 flex-1 truncate text-left text-[11px] text-foreground/80" />}
        >
          {row.title}
        </TooltipTrigger>
        <TooltipContent side="bottom" className="max-w-xs text-[10px]">{row.title}</TooltipContent>
      </Tooltip>
      <span className="flex shrink-0 items-center gap-1">
        {row.vault.labels.slice(0, 2).map((label) => (
          <span
            key={label}
            className="max-w-16 shrink-0 truncate rounded-full bg-secondary px-1.5 text-[9px] leading-4 text-secondary-foreground"
          >
            {label}
          </span>
        ))}
        <Tooltip>
          <TooltipTrigger
            render={
              <button
                type="button"
                tabIndex={-1}
                aria-label="Open in Obsidian"
                onClick={(e) => {
                  e.stopPropagation();
                  onOpenObsidian();
                }}
                className="flex shrink-0 rounded p-0.5 text-muted-foreground/60 transition-colors hover:bg-secondary/60 hover:text-foreground"
              />
            }
          >
            <ObsidianIcon size={10} />
          </TooltipTrigger>
          <TooltipContent side="bottom" className="text-[10px]">Open in Obsidian (O)</TooltipContent>
        </Tooltip>
      </span>
      <span className="hidden shrink-0 items-center gap-0.5 group-hover:flex group-data-[nav-selected=true]:flex">
        <Tooltip>
          <TooltipTrigger
            render={
              <span
                role="button"
                tabIndex={-1}
                aria-label={LINEAR_ACTION_LABELS.openAsTab}
                onClick={(e) => {
                  e.stopPropagation();
                  onOpenTab();
                }}
                className="flex size-4 shrink-0 items-center justify-center rounded text-muted-foreground transition-colors hover:bg-secondary/60 hover:text-foreground"
              />
            }
          >
            <PanelRight size={10} />
          </TooltipTrigger>
          <TooltipContent side="bottom" className="text-[10px]">{LINEAR_ACTION_LABELS.openAsTab}</TooltipContent>
        </Tooltip>
      </span>
    </div>
  );
}
