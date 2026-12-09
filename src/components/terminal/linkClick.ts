import type { ResolvedPath } from "@/lib/openFileTab";
import type { LinkKind } from "./linkDetect";

export type ClickRoute = "open-osc8" | "open-detected" | "defer-path" | "forward-to-app" | "none";

export interface ClickCandidate {
  kind: LinkKind;
  cached: "hit" | "miss" | "unknown";
}

export function clickRoute(_args: {
  osc8Uri: string | null;
  ctrl: boolean;
  shift: boolean;
  candidate: ClickCandidate | null;
  altScreen: boolean;
}): { route: ClickRoute; consumed: boolean } {
  return { route: "none", consumed: false };
}

export function shouldForwardDeferred(_args: {
  stillRegistered: boolean;
  isAltScreenNow: boolean;
  clickSeqAtClick: number;
  clickSeqNow: number;
}): boolean {
  return false;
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

export async function handleDeferredPath(_ctx: DeferredPathCtx, _deps: DeferredPathDeps): Promise<void> {}

export interface OpenUriDeps {
  shellOpen: (uri: string) => Promise<void> | void;
  resolveFile: (ownerSessionId: string, path: string) => Promise<ResolvedPath | null>;
  openFileTab: (args: { resolved: ResolvedPath; sessionId: string; line: number | null }) => void;
  warn: (message: string) => void;
}

export async function openTerminalUri(
  _uri: string,
  _ctx: { ownerSessionId: string; isFreeShell: boolean },
  _deps: OpenUriDeps,
): Promise<void> {}
