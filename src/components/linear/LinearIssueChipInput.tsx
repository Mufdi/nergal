import { useState } from "react";
import { useAtomValue } from "jotai";
import { CircleDot } from "lucide-react";
import { ChipSearchInput } from "@/components/ui/ChipSearchInput";
import { linearIssuesAtom, type IssueView } from "@/stores/linear";
import type { PickedIssue } from "@/stores/sessionContext";

const MAX_RESULTS = 8;

const issueLabel = (issue: PickedIssue) => [issue.identifier, issue.title].filter(Boolean).join(" ");

/// The mirror's order (most recent first), except that an exact identifier leads.
function matching(issues: IssueView[], text: string): IssueView[] {
  const q = text.trim().toLowerCase();
  if (!q) return [];
  const exact = (i: IssueView) => i.identifier?.toLowerCase() === q;
  const rest = issues.filter((i) => !exact(i) && issueLabel(i).toLowerCase().includes(q));
  return [...issues.filter(exact), ...rest].slice(0, MAX_RESULTS);
}

export function LinearIssueChipInput({
  value,
  onChange,
  label,
  placeholder,
  listAbove,
}: {
  value: PickedIssue | null;
  onChange: (issue: PickedIssue | null) => void;
  label?: string;
  placeholder?: string;
  listAbove?: boolean;
}) {
  const issues = useAtomValue(linearIssuesAtom);
  const [query, setQuery] = useState("");
  // The picked issue stays listed: dropping it would hand its identifier's `Enter` to another.
  const found = matching(issues, query);

  return (
    <ChipSearchInput
      chips={value ? [{ key: value.id, label: issueLabel(value) }] : []}
      chipIcon={<CircleDot className="size-3 shrink-0 text-muted-foreground" />}
      onRemove={() => onChange(null)}
      query={query}
      onQueryChange={setQuery}
      results={found.map((i) => ({ key: i.id, label: issueLabel(i) }))}
      onPick={(id) => {
        const issue = issues.find((i) => i.id === id);
        if (issue) onChange({ id, identifier: issue.identifier, title: issue.title });
      }}
      label={label}
      placeholder={placeholder ?? "Type to search issues…"}
      listAbove={listAbove}
    />
  );
}
