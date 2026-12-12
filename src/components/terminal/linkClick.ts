import type { ResolvedPath } from "@/lib/openFileTab";
import type { LinkKind } from "./linkDetect";
import { parseAllowedUri } from "./linkUri";

export type ClickRoute = "open-osc8" | "open-detected" | "defer-path" | "forward-to-app" | "none";

export interface ClickCandidate {
  kind: LinkKind;
  cached: "hit" | "miss" | "unknown";
}

export function clickRoute(args: {
  osc8Uri: string | null;
  ctrl: boolean;
  shift: boolean;
  candidate: ClickCandidate | null;
  altScreen: boolean;
}): { route: ClickRoute; consumed: boolean } {
  if (args.osc8Uri !== null) return { route: "open-osc8", consumed: true };
  const { candidate } = args;
  if (args.ctrl && !args.shift && candidate) {
    if (candidate.kind !== "path" || candidate.cached === "hit") return { route: "open-detected", consumed: true };
    if (candidate.cached === "unknown") return { route: "defer-path", consumed: true };
  }
  return { route: args.altScreen ? "forward-to-app" : "none", consumed: false };
}

export function shouldForwardDeferred(args: {
  stillRegistered: boolean;
  isAltScreenNow: boolean;
  clickSeqAtClick: number;
  clickSeqNow: number;
}): boolean {
  return args.stillRegistered && args.isAltScreenNow && args.clickSeqAtClick === args.clickSeqNow;
}

export interface Cell {
  row: number;
  col: number;
}

export interface ClickModifiers {
  ctrl: boolean;
  shift: boolean;
  alt: boolean;
}

export interface DeferredPathCtx {
  token: string;
  ownerSessionId: string;
  cell: Cell;
  modifiers: ClickModifiers;
  clickSeqAtClick: number;
}

export interface DeferredPathDeps {
  resolve: (ownerSessionId: string, token: string) => Promise<ResolvedPath | null>;
  isStillRegistered: () => boolean;
  isAltScreenNow: () => boolean;
  clickSeqNow: () => number;
  sendMouseButton: (kind: "press" | "release", cell: Cell, modifiers: ClickModifiers) => void;
  openFileTab: (args: { resolved: ResolvedPath; sessionId: string; line: number | null }) => void;
  cachePut: (token: string, resolved: ResolvedPath | null) => void;
}

export async function handleDeferredPath(ctx: DeferredPathCtx, deps: DeferredPathDeps): Promise<void> {
  const resolved = await deps.resolve(ctx.ownerSessionId, ctx.token);
  deps.cachePut(ctx.token, resolved);
  if (!deps.isStillRegistered()) return;
  if (resolved) {
    deps.openFileTab({ resolved, sessionId: ctx.ownerSessionId, line: resolved.line });
    return;
  }
  const forward = shouldForwardDeferred({
    stillRegistered: true,
    isAltScreenNow: deps.isAltScreenNow(),
    clickSeqAtClick: ctx.clickSeqAtClick,
    clickSeqNow: deps.clickSeqNow(),
  });
  if (!forward) return;
  deps.sendMouseButton("press", ctx.cell, ctx.modifiers);
  deps.sendMouseButton("release", ctx.cell, ctx.modifiers);
}

export interface OpenUriDeps {
  shellOpen: (uri: string) => Promise<void> | void;
  resolveFile: (ownerSessionId: string, path: string) => Promise<ResolvedPath | null>;
  openFileTab: (args: { resolved: ResolvedPath; sessionId: string; line: number | null }) => void;
  warn: (message: string) => void;
}

export async function openTerminalUri(
  uri: string,
  ctx: { ownerSessionId: string; isFreeShell: boolean },
  deps: OpenUriDeps,
): Promise<void> {
  const parsed = parseAllowedUri(uri);
  if (parsed.kind === "web") {
    await deps.shellOpen(parsed.uri);
    return;
  }
  if (parsed.kind === "file") {
    if (ctx.isFreeShell) {
      deps.warn("terminal link blocked: file links need a session");
      return;
    }
    const resolved = await deps.resolveFile(ctx.ownerSessionId, parsed.path);
    if (resolved) deps.openFileTab({ resolved, sessionId: ctx.ownerSessionId, line: resolved.line });
    return;
  }
  deps.warn(`terminal link blocked: scheme ${parsed.scheme}`);
}
