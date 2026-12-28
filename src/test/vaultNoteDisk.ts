export const VAULT = "/vault/V";

export interface DiskWrite {
  path: string;
  before: string | null;
  content: string;
}

export interface SaveRequest {
  workspaceId: unknown;
  path: string;
  content: string;
  expected: string | null;
}

const ISSUE_NOTE = /\/Linear\/[A-Za-z][A-Za-z0-9]*-\d+\.md$/;

/// A vault behind the backend commands. Paths given to the helpers are relative to the vault.
export function createVaultDisk(notes: Record<string, string>) {
  const abs = (rel: string) => `${VAULT}/${rel}`;
  const files = new Map(Object.entries(notes).map(([rel, text]) => [abs(rel), text]));
  const writes: DiskWrite[] = [];
  const saves: SaveRequest[] = [];
  const state = {
    /// The vault folder cannot be resolved, so neither a read nor a save works.
    unreachable: false,
    failWrites: null as string | null,
    /// Notes whose bytes are not UTF-8.
    invalid: new Set<string>(),
    onWrite: (_path: string) => {},
  };

  function check(path: string): void {
    if (state.unreachable) throw "failed to resolve the vault: No such file or directory (os error 2)";
    if (!path.startsWith(`${VAULT}/`)) throw "note is outside the configured vault";
  }

  const handlers: Record<string, (args: Record<string, unknown>) => unknown> = {
    read_vault_note: ({ path }) => {
      const file = path as string;
      check(file);
      if (state.invalid.has(file)) throw "stream did not contain valid UTF-8";
      return files.get(file) ?? null;
    },
    save_vault_note: ({ workspaceId, path, content, expected }) => {
      const file = path as string;
      const wanted = (expected ?? null) as string | null;
      saves.push({ workspaceId, path: file, content: content as string, expected: wanted });
      check(file);
      if (ISSUE_NOTE.test(file)) throw "Issue notes are edited in the Linear panel.";
      if (state.failWrites) throw state.failWrites;
      const current = files.get(file) ?? null;
      if (wanted !== null && current === null) return { status: "missing" };
      if (current !== null && current !== wanted) return { status: "changed", disk: current };
      writes.push({ path: file, before: current, content: content as string });
      files.set(file, content as string);
      state.onWrite(file);
      return { status: "written" };
    },
  };

  return Object.assign(state, {
    abs,
    files,
    writes,
    saves,
    handlers,
    read: (rel: string) => files.get(abs(rel)) ?? null,
    /// What another program does to the file. Nothing reports it: the app has to read again.
    outside(rel: string, text: string): void {
      files.set(abs(rel), text);
      state.onWrite(abs(rel));
    },
    remove(rel: string): void {
      files.delete(abs(rel));
    },
  });
}

export type VaultDisk = ReturnType<typeof createVaultDisk>;
