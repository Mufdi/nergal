import { useAtomValue } from "jotai";
import { isShellPane, type Pane } from "@/lib/paneLayout";
import { freeShellKey } from "@/lib/shellPane";
import {
  rowProgressAtomFor,
  termProgressAtomFor,
  type ProgressEntry,
} from "@/stores/terminalProgress";

export interface ProgressBarModel {
  width: number;
  ariaNow: number | undefined;
  className: string;
}

const INDETERMINATE_WIDTH = 33;

function clampPercent(value: number | null): number {
  return Math.min(100, Math.max(0, value ?? 0));
}

export function progressBarModel(entry: Pick<ProgressEntry, "state" | "value">): ProgressBarModel {
  if (entry.state === "indeterminate") {
    return {
      width: INDETERMINATE_WIDTH,
      ariaNow: undefined,
      className: "nergal-progress-indeterminate bg-primary",
    };
  }
  const percent = clampPercent(entry.value);
  const className =
    entry.state === "error" ? "bg-destructive" : entry.state === "paused" ? "bg-yellow-500" : "bg-primary";
  return { width: percent, ariaNow: percent, className };
}

export function paneTerminalKey(pane: Pane): string {
  if (isShellPane(pane)) return freeShellKey(pane.shellId as string);
  return pane.sessionId ?? "";
}

export function TerminalProgressBar({
  entry,
  className = "",
}: {
  entry: ProgressEntry | null;
  className?: string;
}) {
  if (!entry) return null;
  const model = progressBarModel(entry);
  return (
    <div
      role="progressbar"
      aria-label="Terminal progress"
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={model.ariaNow}
      data-terminal-progress
      className={`nergal-terminal-progress pointer-events-none h-0.5 overflow-hidden ${className}`}
    >
      <div className={`h-full ${model.className}`} style={{ width: `${model.width}%` }} />
    </div>
  );
}

export function TermProgressBar({ termKey, className }: { termKey: string; className?: string }) {
  const entry = useAtomValue(termProgressAtomFor(termKey));
  return <TerminalProgressBar entry={entry} className={className} />;
}

export function RowProgressBar({ ownerId, className }: { ownerId: string; className?: string }) {
  const entry = useAtomValue(rowProgressAtomFor(ownerId));
  return <TerminalProgressBar entry={entry} className={className} />;
}
