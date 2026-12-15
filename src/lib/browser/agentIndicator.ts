export interface AgentIndicatorInput {
  enabled: boolean;
  state: "idle" | "active";
  lastActionAt: number;
  dialog?: { kind: string; message: string };
}

export interface AgentIndicatorView {
  pill: boolean;
  strip: boolean;
  chip: boolean;
  label: string;
  notice: string | null;
}

export function indicatorView(_input: AgentIndicatorInput, _now: number): AgentIndicatorView {
  return { pill: false, strip: false, chip: false, label: "", notice: null };
}
