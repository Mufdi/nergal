export interface Call {
  cmd: string;
  args: Record<string, unknown>;
}

export interface Write {
  key: string;
  before: string | null;
  content: string;
}

export interface Copy {
  sessionId: string;
  path: string;
  content: string;
  announcedAt: number | null;
}

export interface Toast {
  id?: string;
  title?: string;
  description?: string;
  duration?: number | null;
  button?: { title: string; onClick: () => void };
}

export interface Gate {
  started: boolean;
  release: (error?: string) => void;
}

interface Hold {
  cmd: string;
  path: string | undefined;
  gate: Gate;
  wait: Promise<string | undefined>;
}

const DAY_MS = 24 * 60 * 60 * 1000;
const SAVE_COMMANDS = ["save_file_if_unchanged", "write_file_content"];

function createFake() {
  let holds: Hold[] = [];
  let gates: Gate[] = [];
  const saving = new Map<string, number>();

  const fake = {
    disk: new Map<string, string>(),
    readOnly: new Set<string>(),
    calls: [] as Call[],
    writes: [] as Write[],
    copies: [] as Copy[],
    toasts: [] as Toast[],
    dismissed: [] as string[],
    clipboard: [] as string[],
    opened: [] as unknown[],
    listeners: new Map<string, Set<(payload: unknown) => void>>(),
    handlers: new Map<string, (args: Record<string, unknown>) => unknown>(),
    closeHandler: null as null | ((event: { preventDefault: () => void }) => unknown),
    onDestroy: null as null | (() => void),
    refuseCopies: null as null | ((path: string) => boolean),
    maxSaving: 0,

    reset(): void {
      holds = [];
      gates = [];
      saving.clear();
      fake.disk.clear();
      fake.readOnly.clear();
      for (const list of [fake.calls, fake.writes, fake.copies, fake.toasts, fake.dismissed, fake.clipboard, fake.opened]) {
        list.length = 0;
      }
      fake.listeners.clear();
      fake.handlers.clear();
      fake.closeHandler = null;
      fake.onDestroy = null;
      fake.refuseCopies = null;
      fake.maxSaving = 0;
    },

    key: (sessionId: string, path: string) => `${sessionId}:${path}`,

    hold(cmd: string, path?: string): Gate {
      let open: (error?: string) => void = () => {};
      const wait = new Promise<string | undefined>((resolve) => {
        open = resolve;
      });
      const gate: Gate = { started: false, release: (error) => open(error) };
      holds.push({ cmd, path, gate, wait });
      gates.push(gate);
      return gate;
    },

    releaseAll(): void {
      holds = [];
      for (const gate of gates) gate.release();
      gates = [];
    },

    called: (cmd: string) => fake.calls.filter((c) => c.cmd === cmd),

    emit(event: string, payload: unknown): void {
      for (const handler of fake.listeners.get(event) ?? []) handler(payload);
    },

    listen(event: string, handler: (payload: unknown) => void): Promise<() => void> {
      const set = fake.listeners.get(event) ?? new Set();
      fake.listeners.set(event, set.add(handler));
      return Promise.resolve(() => {
        set.delete(handler);
      });
    },

    async invoke(cmd: string, args: Record<string, unknown> = {}): Promise<unknown> {
      fake.calls.push({ cmd, args });
      const path = args.path as string | undefined;
      const key = fake.key(String(args.sessionId), String(path));
      const isSave = SAVE_COMMANDS.includes(cmd);
      if (isSave) {
        saving.set(key, (saving.get(key) ?? 0) + 1);
        fake.maxSaving = Math.max(fake.maxSaving, saving.get(key) ?? 0);
      }
      try {
        const at = holds.findIndex((h) => h.cmd === cmd && (h.path === undefined || h.path === path));
        if (at >= 0) {
          const [held] = holds.splice(at, 1);
          held.gate.started = true;
          const error = await held.wait;
          if (error) throw error;
        }
        return run(cmd, args, key);
      } finally {
        if (isSave) saving.set(key, (saving.get(key) ?? 1) - 1);
      }
    },

    sileo: {
      action: (opts: Toast) => show(opts),
      success: (opts: Toast) => show(opts),
      error: (opts: Toast) => show(opts),
      info: (opts: Toast) => show(opts),
      warning: (opts: Toast) => show(opts),
      dismiss: (id: string) => {
        fake.dismissed.push(id);
      },
    },
  };

  function show(opts: Toast): string {
    fake.toasts.push(opts);
    return opts.id ?? `toast-${fake.toasts.length}`;
  }

  function write(key: string, content: string): void {
    fake.writes.push({ key, before: fake.disk.get(key) ?? null, content });
    fake.disk.set(key, content);
  }

  function run(cmd: string, args: Record<string, unknown>, key: string): unknown {
    const current = fake.disk.get(key) ?? null;
    switch (cmd) {
      case "read_file_content":
        if (current === null) throw "No such file or directory (os error 2)";
        return current;
      case "write_file_content":
        if (fake.readOnly.has(key)) throw "Permission denied (os error 13)";
        write(key, args.content as string);
        return "ok";
      case "save_file_if_unchanged": {
        if (fake.readOnly.has(key)) throw "Permission denied (os error 13)";
        const expected = args.expected as string | null;
        if (expected !== null && current === null) return { status: "missing" };
        if (current !== null && current !== expected) return { status: "changed", disk: current };
        write(key, args.content as string);
        return { status: "written" };
      }
      case "write_recovery_copy":
        if (fake.refuseCopies?.(args.path as string)) throw "No space left on device (os error 28)";
        fake.copies.push({
          sessionId: args.sessionId as string,
          path: args.path as string,
          content: args.content as string,
          announcedAt: args.announced === true ? Date.now() : null,
        });
        return undefined;
      case "take_recovery_notices": {
        const kept = fake.copies.filter((c) => c.announcedAt === null || Date.now() - c.announcedAt <= 30 * DAY_MS);
        fake.copies.splice(0, fake.copies.length, ...kept);
        const fresh = kept.filter((c) => c.announcedAt === null);
        for (const copy of fresh) copy.announcedAt = Date.now();
        return fresh.map((c) => ({ path: c.path }));
      }
      case "terminal_clipboard_write":
        fake.clipboard.push(args.text as string);
        return undefined;
      default:
        return fake.handlers.get(cmd)?.(args);
    }
  }

  return fake;
}

export type Fake = ReturnType<typeof createFake>;

// The world is re-imported for every simulated app launch; the disk and the copies outlive it.
const holder = globalThis as { fakeFileBackend?: Fake };
export const fake: Fake = (holder.fakeFileBackend ??= createFake());
