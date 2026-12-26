import type { RefObject } from "react";
import { LinearIssueChipInput } from "@/components/linear/LinearIssueChipInput";
import { VaultNoteChipInput } from "@/components/settings/VaultNoteChipInput";
import type { SessionContextPicks } from "@/stores/sessionContext";

export type ContextRow = "notes" | "issue";

export function SessionContextRows({
  rows,
  current,
  rowRefs,
  onRowFocus,
  workspaceId,
  picks,
  onChange,
}: {
  rows: ContextRow[];
  current: ContextRow | null;
  rowRefs: RefObject<Partial<Record<ContextRow, HTMLDivElement | null>>>;
  onRowFocus: (row: ContextRow) => void;
  workspaceId: string | null;
  picks: SessionContextPicks;
  onChange: (picks: SessionContextPicks) => void;
}) {
  return (
    <div className="flex flex-col rounded-md border border-border/60 bg-card/40 pb-1">
      <span className="px-2.5 pt-1.5 pb-0.5 text-[10px] font-medium uppercase tracking-wider text-muted-foreground">
        Context
      </span>
      {rows.map((row) => (
        <div
          key={row}
          ref={(el) => {
            rowRefs.current[row] = el;
          }}
          onFocus={() => onRowFocus(row)}
          className={`px-2.5 py-1 ${current === row ? "bg-secondary" : ""}`}
        >
          {row === "notes" ? (
            <VaultNoteChipInput
              value={picks.notes}
              onChange={(notes) => onChange({ ...picks, notes })}
              workspaceId={workspaceId}
              vaultSubdir={null}
              label="Notes to pin"
              placeholder="Notes to pin: search by title"
              listAbove
            />
          ) : (
            <LinearIssueChipInput
              value={picks.issue}
              onChange={(issue) => onChange({ ...picks, issue })}
              label="Linear issue"
              placeholder="Linear issue: search by ID or title"
              listAbove
            />
          )}
        </div>
      ))}
    </div>
  );
}
