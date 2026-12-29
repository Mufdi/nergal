import { atom, type Getter, type PrimitiveAtom, type Setter } from "jotai";
import { invoke } from "@/lib/tauri";
import { prAnnotationsKey } from "@/stores/git";
import { isSessionClosed, sessionScopedMapAtom } from "@/stores/sessionScope";
import { toastsAtom } from "@/stores/toast";

interface ViewedAnswer {
  requested: string;
  path: string;
  marked: string | null;
  current: string | null;
}

export interface ViewedMark {
  marked: string | null;
  /// Digest of the file now. Null without a mark, and when the file has no diff.
  current: string | null;
  /// Grows with each answer of the backend, 0 for a press that is not saved yet.
  answer: number;
  /// Pull requests only: the text that `current` belongs to.
  text?: string;
}

export type ViewedState = "viewed" | "changed" | null;

interface Track {
  checks: number;
  waiting: (() => void)[];
  saves: number;
  /// Clock of the newest press or applied answer. An answer to an older check is stale.
  since: number;
  confirmed: ViewedMark | undefined;
  queue: Promise<unknown>;
}

export interface OwnerMarks {
  files: ReadonlyMap<string, ViewedMark>;
  /// From a requested spelling to the path relative to the working directory.
  aliases: ReadonlyMap<string, string>;
  /// Mutable on purpose: it lives and goes with the owner, and no view reads it.
  tracks: Map<string, Track>;
}

type MarksMap = Record<string, OwnerMarks>;

export const viewedFilesMapAtom = sessionScopedMapAtom<OwnerMarks>();

// Keyed like prAnnotationsMapAtom (`${workspaceId}:${prNumber}`), so a plain atom.
export const viewedPrFilesMapAtom = atom<MarksMap>({});

interface Owner {
  key: string;
  map: PrimitiveAtom<MarksMap>;
  closed: () => boolean;
}

const sessionOwner = (sessionId: string): Owner => ({
  key: sessionId,
  map: viewedFilesMapAtom,
  closed: () => isSessionClosed(sessionId),
});

const prOwner = (workspaceId: string, prNumber: number): Owner => ({
  key: prAnnotationsKey(workspaceId, prNumber),
  map: viewedPrFilesMapAtom,
  closed: () => false,
});

const NO_MARK: ViewedMark = { marked: null, current: null, answer: 0 };
// The webview has no digest of a pull request text, so a press shows this one until the save answers.
const UNSAVED = "unsaved";

let clock = 0;

export function markOf(owner: OwnerMarks | undefined, path: string): ViewedMark | undefined {
  return owner?.files.get(owner.aliases.get(path) ?? path);
}

export function selectViewed(get: Getter, sessionId: string, path: string): ViewedMark | undefined {
  return markOf(get(viewedFilesMapAtom)[sessionId], path);
}

export function listState(mark: ViewedMark | undefined): ViewedState {
  if (!mark?.marked || mark.current === null) return null;
  return mark.marked === mark.current ? "viewed" : "changed";
}

export function sessionDiffState(mark: ViewedMark | undefined, digest: string): ViewedState {
  if (!mark?.marked || mark.current === null) return null;
  return mark.marked === digest ? "viewed" : "changed";
}

export function prDiffState(mark: ViewedMark | undefined, text: string): ViewedState {
  const state = listState(mark);
  return state === "viewed" && mark?.text !== text ? "changed" : state;
}

function marksOf(get: Getter, set: Setter, owner: Owner): OwnerMarks {
  const known = get(owner.map)[owner.key];
  if (known) return known;
  const fresh: OwnerMarks = { files: new Map(), aliases: new Map(), tracks: new Map() };
  set(owner.map, (prev) => ({ ...prev, [owner.key]: fresh }));
  return fresh;
}

function trackOf(tracks: Map<string, Track>, path: string): Track {
  let track = tracks.get(path);
  if (!track) {
    track = {
      checks: 0,
      waiting: [],
      saves: 0,
      since: 0,
      confirmed: undefined,
      queue: Promise.resolve(),
    };
    tracks.set(path, track);
  }
  return track;
}

function update(
  get: Getter,
  set: Setter,
  owner: Owner,
  change: (files: Map<string, ViewedMark>, aliases: Map<string, string>) => void,
) {
  const marks = marksOf(get, set, owner);
  const files = new Map(marks.files);
  const aliases = new Map(marks.aliases);
  change(files, aliases);
  set(owner.map, (prev) => ({ ...prev, [owner.key]: { ...marks, files, aliases } }));
}

function applyAnswers(
  get: Getter,
  set: Setter,
  owner: Owner,
  started: number,
  answers: ViewedAnswer[],
  texts: ReadonlyMap<string, string> | null,
) {
  const { tracks } = marksOf(get, set, owner);
  const fresh = answers.filter(({ requested, path }) =>
    [requested, path].every((key) => {
      const track = trackOf(tracks, key);
      return track.saves === 0 && track.since <= started;
    }),
  );
  if (fresh.length === 0) return;
  const answer = ++clock;
  update(get, set, owner, (files, aliases) => {
    for (const { requested, path, marked, current } of fresh) {
      trackOf(tracks, path).since = started;
      if (requested !== path) aliases.set(requested, path);
      files.set(path, marked === null ? NO_MARK : { marked, current, answer, text: texts?.get(requested) });
    }
  });
}

async function check(
  get: Getter,
  set: Setter,
  owner: Owner,
  paths: string[],
  texts: ReadonlyMap<string, string> | null,
  ask: () => Promise<ViewedAnswer[]>,
): Promise<void> {
  if (paths.length === 0 || owner.closed()) return;
  const { tracks } = marksOf(get, set, owner);
  const asked = paths.map((path) => trackOf(tracks, path));
  const started = ++clock;
  for (const track of asked) track.checks++;
  try {
    const answers = await ask();
    if (!owner.closed()) applyAnswers(get, set, owner, started, answers, texts);
  } catch (err) {
    console.warn("[viewed] check failed:", err);
  }
  asked.forEach((track, i) => {
    track.checks--;
    const known = markOf(get(owner.map)[owner.key], paths[i]) !== undefined;
    if (!known && track.checks > 0) return;
    for (const run of track.waiting.splice(0)) run();
  });
}

interface Press {
  path: string;
  text: string;
  digest: string;
  stateOnScreen: (mark: ViewedMark | undefined) => ViewedState;
  save: (text: string | null) => Promise<ViewedAnswer>;
}

async function toggle(get: Getter, set: Setter, owner: Owner, press: Press): Promise<void> {
  if (owner.closed()) return;
  const { path, text, digest } = press;
  const { tracks } = marksOf(get, set, owner);
  const asked = trackOf(tracks, path);
  if (!markOf(get(owner.map)[owner.key], path) && asked.checks > 0) {
    await new Promise<void>((resolve) => asked.waiting.push(resolve));
    if (owner.closed()) return;
  }

  const marks = marksOf(get, set, owner);
  const key = marks.aliases.get(path) ?? path;
  const before = marks.files.get(key);
  const removes = press.stateOnScreen(before) === "viewed";
  const track = trackOf(tracks, key);
  if (track.saves === 0) track.confirmed = before;
  track.saves++;
  const pressed = ++clock;
  track.since = pressed;
  update(get, set, owner, (files) => {
    files.set(key, removes ? NO_MARK : { marked: digest, current: digest, answer: 0, text });
  });

  // One save at a time per file: the backend gives no order between two commands.
  const saved = track.queue.then(() => press.save(removes ? null : text));
  track.queue = saved.catch(() => {});
  let relative = key;
  let failed = false;
  try {
    const { path: stored, marked, current } = await saved;
    relative = stored;
    track.confirmed = marked === null ? NO_MARK : { marked, current, answer: ++clock, text };
  } catch (err) {
    console.warn("[viewed] save failed:", err);
    failed = true;
  }
  track.saves--;
  if (owner.closed()) return;
  if (track.since === pressed) {
    const { confirmed } = track;
    // A check that began during the save may have read the mark from before it.
    track.since = ++clock;
    trackOf(tracks, relative).since = track.since;
    update(get, set, owner, (files, aliases) => {
      files.delete(key);
      if (relative !== key) aliases.set(key, relative);
      if (confirmed) files.set(relative, confirmed);
    });
  }
  if (failed) set(toastsAtom, { message: "Could not save the viewed mark", type: "error" });
}

export const refreshViewedAtom = atom(
  null,
  (get, set, { sessionId, paths }: { sessionId: string; paths: string[] }) =>
    check(get, set, sessionOwner(sessionId), paths, null, () =>
      invoke<ViewedAnswer[]>("get_viewed_files", { sessionId, paths }),
    ),
);

export const toggleViewedAtom = atom(
  null,
  (
    get,
    set,
    press: { sessionId: string; path: string; diffText: string; digest: string },
  ) => {
    const { sessionId, path, diffText, digest } = press;
    return toggle(get, set, sessionOwner(sessionId), {
      path,
      text: diffText,
      digest,
      stateOnScreen: (mark) => sessionDiffState(mark, digest),
      save: (text) =>
        invoke<ViewedAnswer>("set_file_viewed", { sessionId, filePath: path, diffText: text }),
    });
  },
);

export interface PrFileText {
  path: string;
  diff_text: string;
}

export const refreshViewedPrAtom = atom(
  null,
  (
    get,
    set,
    { workspaceId, prNumber, files }: { workspaceId: string; prNumber: number; files: PrFileText[] },
  ) =>
    check(
      get,
      set,
      prOwner(workspaceId, prNumber),
      files.map((file) => file.path),
      new Map(files.map((file) => [file.path, file.diff_text])),
      () => invoke<ViewedAnswer[]>("get_viewed_pr_files", { workspaceId, prNumber, files }),
    ),
);

export const toggleViewedPrAtom = atom(
  null,
  (
    get,
    set,
    press: { workspaceId: string; prNumber: number; path: string; diffText: string },
  ) => {
    const { workspaceId, prNumber, path, diffText } = press;
    return toggle(get, set, prOwner(workspaceId, prNumber), {
      path,
      text: diffText,
      digest: UNSAVED,
      stateOnScreen: (mark) => prDiffState(mark, diffText),
      save: (text) =>
        invoke<ViewedAnswer>("set_pr_file_viewed", { workspaceId, prNumber, path, diffText: text }),
    });
  },
);
