export interface CtlRequest {
  id: string;
  command: string;
  args: Record<string, unknown>;
}

export type CtlReply =
  | { ok: true; result: unknown }
  | { ok: false; error: { reason: string; message: string } };

export type CtlHandler = (args: Record<string, unknown>) => unknown | Promise<unknown>;
export type CtlHandlers = Record<string, CtlHandler>;

const PASSTHROUGH_REASONS = new Set([
  "not_open",
  "unknown_theme",
  "unknown_session",
  "no_room",
  "last_pane",
  "shell_pane",
  "no_such_pane",
  "unknown_view",
  "tab_dirty",
  "tab_pinned",
  "nothing_to_reopen",
  "no_such_shell",
  "not_available",
  "not_active",
  "not_in_window",
  "unknown_workspace",
  "unknown_action",
  "no_such_tab",
  "pending_delete",
  "invalid_args",
]);

export async function runCtlRequest(handlers: CtlHandlers, req: CtlRequest): Promise<CtlReply> {
  const handler = Object.prototype.hasOwnProperty.call(handlers, req.command) ? handlers[req.command] : undefined;
  if (!handler) {
    return { ok: false, error: { reason: "frontend_error", message: `no frontend handler for ${req.command}` } };
  }
  try {
    return { ok: true, result: await handler(req.args) };
  } catch (err) {
    const message = err instanceof Error ? err.message : String(err);
    const reason = err instanceof Error && PASSTHROUGH_REASONS.has(err.name) ? err.name : "frontend_error";
    return { ok: false, error: { reason, message } };
  }
}
