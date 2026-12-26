import { vi } from "vitest";

// No app import here: the `@tauri-apps/api/core` mock factory loads this module, and one that
// reaches the real tree would wait on its own mock forever.
export interface SpecChange {
  name: string;
  status: string;
  created: string;
  artifacts: string[];
  tabs: string[];
  specs: { name: string; path: string }[];
}

export interface Read {
  sessionId: string;
  changeName: string;
  artifactPath: string;
}

export interface SpecBackend {
  list: (sessionId: string) => SpecChange[] | Promise<SpecChange[]>;
  read: (read: Read) => string | Promise<string>;
}

export function bodyOf({ sessionId, changeName, artifactPath }: Read): string {
  return `text of ${changeName}/${artifactPath} in ${sessionId}`;
}

export const reads: Read[] = [];
let backend: SpecBackend = { list: () => [], read: bodyOf };

export function setBackend(next: SpecBackend) {
  reads.length = 0;
  backend = next;
}

async function fakeInvoke(cmd: string, args: unknown): Promise<unknown> {
  switch (cmd) {
    case "list_openspec_changes":
      return backend.list((args as Read).sessionId);
    case "read_openspec_artifact":
      reads.push(args as Read);
      return backend.read(args as Read);
    case "count_spec_annotations_by_prefix":
    case "get_spec_annotations":
      return [];
    default:
      return null;
  }
}

export function mockCore(actual: object) {
  return { ...actual, invoke: vi.fn(fakeInvoke) };
}
