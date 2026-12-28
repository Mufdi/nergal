import { vi } from "vitest";

// No app import here: the Tauri mock factories load this module.
export interface Entry {
  id: string;
  title: string;
  version: string;
  published_at: string;
  url: string | null;
  has_page: boolean;
  earlier?: boolean;
}

export interface Listing {
  conversation: string | null;
  entries: Entry[];
}

export interface ArtifactsBackend {
  list: (sessionId: string) => Listing | Promise<Listing>;
  read?: (artifactId: string) => string | Promise<string>;
}

export function deferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (reason: unknown) => void;
  const promise = new Promise<T>((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}

export function pageOf(artifactId: string): string {
  return `<p>page of ${artifactId}</p>`;
}

export const sent = { lists: [] as string[], reads: [] as string[], opened: [] as string[] };
let backend: ArtifactsBackend = { list: () => ({ conversation: null, entries: [] }) };
const handlers = new Map<string, Set<(event: { payload: unknown }) => void>>();

export function setArtifactsBackend(next: ArtifactsBackend) {
  sent.lists.length = 0;
  sent.reads.length = 0;
  sent.opened.length = 0;
  backend = next;
}

export function emitHook(payload: Record<string, unknown>) {
  for (const handler of handlers.get("hook:event") ?? []) handler({ payload });
}

async function fakeInvoke(cmd: string, args?: Record<string, string>): Promise<unknown> {
  switch (cmd) {
    case "list_published_artifacts":
      sent.lists.push(args!.sessionId);
      return backend.list(args!.sessionId);
    case "read_published_artifact":
      sent.reads.push(args!.artifactId);
      return (backend.read ?? pageOf)(args!.artifactId);
    case "detect_editors":
      return [];
    default:
      return null;
  }
}

export function mockCore(actual: object) {
  return { ...actual, invoke: vi.fn(fakeInvoke) };
}

export function mockEvent() {
  return {
    listen: async (name: string, handler: (event: { payload: unknown }) => void) => {
      const set = handlers.get(name) ?? new Set();
      handlers.set(name, set.add(handler));
      return () => void set.delete(handler);
    },
    emit: async () => {},
  };
}

export function mockShell() {
  return { open: vi.fn(async (target: string) => void sent.opened.push(target)) };
}
