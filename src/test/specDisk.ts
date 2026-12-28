export interface DiskWrite {
  key: string;
  before: string | null;
  content: string;
}

export interface SaveRequest {
  sessionId: string;
  changeName: string;
  artifactPath: string;
  content: string;
  expected: string | null;
}

interface Target {
  sessionId: string;
  changeName: string;
  artifactPath: string;
}

export interface AnnotationRow {
  id: string;
  ann_type: string;
  target: string;
  content: string;
  start_meta: string;
  end_meta: string;
}

const TAB_ORDER = ["proposal", "design", "plan", "specs", "tasks"];
const CHANGES = "openspec/changes/";

/// `demo/plan.md` is an artifact of the change `demo`; `_master/...` is a consolidated spec.
function relOf(ref: string): string {
  return ref.startsWith("_master/") ? `openspec/${ref.slice("_master/".length)}` : `${CHANGES}${ref}`;
}

/// The openspec folder of each session behind the backend commands. A ref without a session is
/// the one of session `A`; an archived change is written as `archive/<folder>/<file>`.
export function createSpecDisk(files: Record<string, string>, sessions: string[] = ["A"]) {
  const disk = new Map<string, string>();
  const keyOf = (ref: string, sessionId = "A") => `${sessionId}|${relOf(ref)}`;
  for (const session of sessions) {
    for (const [ref, text] of Object.entries(files)) disk.set(keyOf(ref, session), text);
  }
  const writes: DiskWrite[] = [];
  const saves: SaveRequest[] = [];
  const annotations = new Map<string, AnnotationRow[]>();
  const state = {
    failWrites: null as string | null,
  };

  const under = (sessionId: string, folder: string) =>
    [...disk.keys()].some((key) => key.startsWith(`${sessionId}|${folder}/`));

  /// Active first, then the archive, as the backend resolves a change.
  function fileOf({ sessionId, changeName, artifactPath }: Target): string {
    if (changeName === "_master") return `${sessionId}|openspec/${artifactPath}`;
    const folder = under(sessionId, `${CHANGES}${changeName}`)
      ? `${CHANGES}${changeName}`
      : `${CHANGES}archive/${changeName}`;
    return `${sessionId}|${folder}/${artifactPath}`;
  }

  function listChanges(sessionId: string) {
    const found = new Map<string, { status: string; files: string[] }>();
    const masterSpecs: string[] = [];
    for (const key of disk.keys()) {
      const [owner, rel] = key.split("|");
      if (owner !== sessionId) continue;
      if (rel.startsWith("openspec/specs/")) {
        masterSpecs.push(rel.slice("openspec/".length));
        continue;
      }
      const parts = rel.slice(CHANGES.length).split("/");
      const status = parts[0] === "archive" ? "archived" : "active";
      if (status === "archived") parts.shift();
      const [name, ...file] = parts;
      const change = found.get(name) ?? { status, files: [] };
      change.files.push(file.join("/"));
      found.set(name, change);
    }
    const specEntries = (paths: string[]) => paths.map((path) => ({ name: path.split("/")[1], path }));
    const list = [...found].map(([name, { status, files }]) => {
      const specs = files.filter((f) => f.startsWith("specs/"));
      const tabs = TAB_ORDER.filter((tab) => (tab === "specs" ? specs.length > 0 : files.includes(`${tab}.md`)));
      return { name, status, created: "", artifacts: tabs, tabs, specs: specEntries(specs) };
    });
    if (masterSpecs.length > 0) {
      list.push({
        name: "_master",
        status: "master",
        created: "",
        artifacts: [],
        tabs: ["specs"],
        specs: specEntries(masterSpecs),
      });
    }
    return list;
  }

  const handlers: Record<string, (args: Record<string, unknown>) => unknown> = {
    list_openspec_changes: ({ sessionId }) => listChanges(sessionId as string),
    read_openspec_artifact: (args) => disk.get(fileOf(args as unknown as Target)) ?? null,
    write_openspec_artifact: (args) => {
      const { sessionId, changeName, artifactPath, content, expected } = args as unknown as SaveRequest;
      const wanted = expected ?? null;
      saves.push({ sessionId, changeName, artifactPath, content, expected: wanted });
      if (changeName === "_master") throw "master specs are read-only";
      const active = under(sessionId, `${CHANGES}${changeName}`);
      if (!active && wanted === null) throw "change not found or is archived";
      if (state.failWrites) throw state.failWrites;
      const key = `${sessionId}|${CHANGES}${changeName}/${artifactPath}`;
      const current = disk.get(key) ?? null;
      if (wanted !== null && current === null) return { status: "missing" };
      if (current !== null && current !== wanted) return { status: "changed", disk: current };
      writes.push({ key, before: current, content });
      disk.set(key, content);
      return { status: "written" };
    },
    get_spec_annotations: ({ specKey }) => annotations.get(specKey as string) ?? [],
    count_spec_annotations_by_prefix: ({ prefix }) =>
      [...annotations]
        .filter(([key, rows]) => key.startsWith(prefix as string) && rows.length > 0)
        .map(([key, rows]) => [key, rows.length]),
    save_spec_annotation: ({ id, specKey, annType, target, content, startMeta, endMeta }) => {
      const key = specKey as string;
      annotations.set(key, [
        ...(annotations.get(key) ?? []),
        {
          id: id as string,
          ann_type: annType as string,
          target: target as string,
          content: content as string,
          start_meta: startMeta as string,
          end_meta: endMeta as string,
        },
      ]);
    },
    clear_spec_annotations: ({ specKey }) => void annotations.delete(specKey as string),
  };

  return Object.assign(state, {
    disk,
    writes,
    saves,
    annotations,
    handlers,
    keyOf,
    read: (ref: string, sessionId?: string) => disk.get(keyOf(ref, sessionId)) ?? null,
    /// What another program does to the file. Nothing reports it: the app has to read again.
    outside: (ref: string, text: string, sessionId?: string) => void disk.set(keyOf(ref, sessionId), text),
    remove: (ref: string, sessionId?: string) => void disk.delete(keyOf(ref, sessionId)),
    /// Moves the change folder, as the archive command does.
    archive(changeName: string, folder: string, sessionId = "A"): void {
      const prefix = `${sessionId}|${CHANGES}${changeName}/`;
      for (const [key, text] of [...disk]) {
        if (!key.startsWith(prefix)) continue;
        disk.delete(key);
        disk.set(`${sessionId}|${CHANGES}archive/${folder}/${key.slice(prefix.length)}`, text);
      }
    },
  });
}

export type SpecDisk = ReturnType<typeof createSpecDisk>;
