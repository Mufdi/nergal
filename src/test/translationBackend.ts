// No app import here: the `@tauri-apps/api/core` mock factory loads this module.

export interface TranslateArgs {
  requestId: string;
  sessionId: string;
  language: string;
  passages: string[];
}

export interface TranslateRequest {
  args: TranslateArgs;
  resolve: (answers: (string | null)[]) => void;
  reject: (error: { code: string; message: string }) => void;
}

export interface Call {
  cmd: string;
  args: Record<string, unknown>;
}

export interface AnnotationRow {
  id: string;
  ann_type: string;
  target: string;
  content: string;
  start_meta: string;
  end_meta: string;
}

function createBackend() {
  const backend = {
    language: "Spanish",
    calls: [] as Call[],
    requests: [] as TranslateRequest[],
    changes: [] as string[],
    /// Keyed `change/artifactPath`; a missing key makes the read fail.
    artifacts: new Map<string, string>(),
    notes: new Map<string, string>(),
    files: new Map<string, string>(),
    annotations: [] as AnnotationRow[],
    summarySettings: null as null | Record<string, unknown>,

    reset(): void {
      backend.language = "Spanish";
      backend.calls.length = 0;
      backend.requests.length = 0;
      backend.changes = [];
      backend.artifacts.clear();
      backend.notes.clear();
      backend.files.clear();
      backend.annotations = [];
      backend.summarySettings = null;
    },

    called: (cmd: string) => backend.calls.filter((c) => c.cmd === cmd),

    async invoke(cmd: string, args: Record<string, unknown> = {}): Promise<unknown> {
      backend.calls.push({ cmd, args });
      switch (cmd) {
        case "translation_language":
          return backend.language;
        case "translate_passages":
          return new Promise((resolve, reject) => {
            backend.requests.push({ args: args as unknown as TranslateArgs, resolve, reject });
          });
        case "list_openspec_changes":
          return backend.changes.map((name) => ({
            name,
            status: "active",
            created: "",
            artifacts: ["proposal", "tasks"],
            tabs: ["proposal", "tasks"],
            specs: [],
          }));
        case "read_openspec_artifact": {
          const text = backend.artifacts.get(`${args.changeName}/${args.artifactPath}`);
          if (text === undefined) throw "failed to read";
          return text;
        }
        case "read_vault_note": {
          const body = backend.notes.get(args.path as string);
          if (body === undefined) throw "no such note";
          return body;
        }
        case "resolve_vault_note":
          return `${args.name as string}.md`;
        case "read_file_content": {
          const text = backend.files.get(args.path as string);
          if (text === undefined) throw "No such file or directory (os error 2)";
          return text;
        }
        case "get_annotations":
          return backend.annotations;
        case "get_spec_annotations":
        case "count_spec_annotations_by_prefix":
        case "take_recovery_notices":
          return [];
        case "summary_get_settings":
          return backend.summarySettings;
        default:
          return null;
      }
    },
  };
  return backend;
}

export const backend = createBackend();
