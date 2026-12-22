import reasons from "@/lib/ctl/frontend-reasons.json";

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

const PASSTHROUGH_REASONS = new Set<string>(reasons);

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
