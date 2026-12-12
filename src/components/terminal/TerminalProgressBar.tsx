import type { Pane } from "@/lib/paneLayout";
import type { ProgressEntry } from "@/stores/terminalProgress";

export interface ProgressBarModel {
  width: number;
  ariaNow: number | undefined;
  className: string;
}

export function progressBarModel(_entry: Pick<ProgressEntry, "state" | "value">): ProgressBarModel {
  return { width: 0, ariaNow: undefined, className: "" };
}

export function paneTerminalKey(_pane: Pane): string {
  return "";
}
