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

export async function runCtlRequest(_handlers: CtlHandlers, _req: CtlRequest): Promise<CtlReply> {
  throw new Error("not implemented");
}
