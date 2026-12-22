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

export const INDICATOR_TAIL_MS = 3_000;
const NOTICE_MAX = 80;

export function indicatorView(input: AgentIndicatorInput, now: number): AgentIndicatorView {
  const shown =
    input.enabled && (input.state === "active" || now - input.lastActionAt <= INDICATOR_TAIL_MS);
  const dialog = input.enabled ? input.dialog : undefined;
  const message = dialog && dialog.message.length > NOTICE_MAX
    ? `${dialog.message.slice(0, NOTICE_MAX)}…`
    : dialog?.message;
  return {
    pill: shown,
    strip: shown,
    chip: shown,
    label: shown ? "Agent is using this page" : "",
    notice: dialog ? `A page dialog is held for the agent: ${message}` : null,
  };
}
