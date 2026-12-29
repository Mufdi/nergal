import { atom, type Getter, type Setter } from "jotai";
import {
  acceptAnswer,
  collectPassages,
  collectPiecePassages,
  isTooLong,
  planRequests,
  type TranslationPiece,
} from "@/lib/markdown/translation";
import { generateId, invoke } from "@/lib/tauri";
import { sessionScopedMapAtom } from "./sessionScope";

const MEMORY_LIMIT = 20;
const CONCURRENT_REQUESTS = 4;

export interface TranslationError {
  code: string;
  message?: string;
  rejected?: number;
  total?: number;
}

interface Job {
  requestIds: Set<string>;
  cancelled: boolean;
}

/// Set by "Change language" so the settings open at the language field.
export const translationLanguageRequestAtom = atom(false);

/// Absent means the original shows.
export type TranslationEntry =
  | { phase: "running"; content: string; done: number; total: number; job: Job }
  /// `new` waits for the mounted view to decide between `shown` and `ready`.
  | { phase: "new" | "shown" | "ready"; content: string; language: string }
  | { phase: "failed"; content: string; error: TranslationError }
  | { phase: "changed" };

export interface TranslationDoc {
  sessionId: string;
  docId: string;
}

type Answers = ReadonlyMap<string, string>;

/// Keyed by language plus full content, oldest use first.
export const translationMemoryAtom = atom<ReadonlyMap<string, Answers>>(new Map());

export const translationEntriesAtom = sessionScopedMapAtom<Record<string, TranslationEntry>>({}, (entries) => {
  for (const entry of Object.values(entries)) cancelJob(entry);
});

export function translationKey(language: string, content: string): string {
  return `${language}\u0000${content}`;
}

function cancelJob(entry: TranslationEntry | undefined): void {
  if (entry?.phase !== "running") return;
  entry.job.cancelled = true;
  for (const requestId of entry.job.requestIds) {
    invoke("cancel_translation", { requestId }).catch(() => {});
  }
}

function entryOf(get: Getter, { sessionId, docId }: TranslationDoc): TranslationEntry | undefined {
  return get(translationEntriesAtom)[sessionId]?.[docId];
}

function write(set: Setter, { sessionId, docId }: TranslationDoc, entry: TranslationEntry | null): void {
  set(translationEntriesAtom, (prev) => {
    const { [docId]: _previous, ...rest } = prev[sessionId] ?? {};
    return { ...prev, [sessionId]: entry ? { ...rest, [docId]: entry } : rest };
  });
}

function remember(set: Setter, key: string, accepted: [string, string][]): void {
  set(translationMemoryAtom, (prev) => {
    const next = new Map(prev);
    const answers = new Map([...(prev.get(key) ?? []), ...accepted]);
    next.delete(key);
    next.set(key, answers);
    while (next.size > MEMORY_LIMIT) next.delete(next.keys().next().value!);
    return next;
  });
}

export const dropTranslationAtom = atom(null, (get, set, doc: TranslationDoc) => {
  cancelJob(entryOf(get, doc));
  write(set, doc, null);
});

export const settleTranslationAtom = atom(null, (get, set, doc: TranslationDoc, phase: "shown" | "ready") => {
  const entry = entryOf(get, doc);
  if (entry?.phase === "new") write(set, doc, { ...entry, phase });
});

/// The content of the document is no longer the one the entry was made from.
export const staleTranslationAtom = atom(null, (get, set, doc: TranslationDoc) => {
  const entry = entryOf(get, doc);
  if (!entry || entry.phase === "changed") return;
  cancelJob(entry);
  write(set, doc, entry.phase === "failed" ? null : { phase: "changed" });
});

/// `pieces` are the texts that `content` joins, for a document that is shown in parts.
export const toggleTranslationAtom = atom(null, (get, set, doc: TranslationDoc, content: string, pieces?: TranslationPiece[]) => {
  const entry = entryOf(get, doc);
  const current = entry && entry.phase !== "changed" && entry.content === content ? entry : undefined;
  if (current?.phase === "ready") write(set, doc, { ...current, phase: "shown" });
  else if (current && current.phase !== "failed") set(dropTranslationAtom, doc);
  else void run(get, set, doc, content, pieces);
});

async function run(
  get: Getter,
  set: Setter,
  doc: TranslationDoc,
  content: string,
  pieces: TranslationPiece[] | undefined,
): Promise<void> {
  cancelJob(entryOf(get, doc));
  const fail = (error: TranslationError) => write(set, doc, { phase: "failed", content, error });
  let passages: string[];
  try {
    passages = pieces ? collectPiecePassages(pieces) : collectPassages(content);
  } catch {
    // The parser overflows on very deep nesting; its message could quote the document.
    return fail({ code: "unreadable" });
  }
  if (passages.length === 0) return fail({ code: "nothing" });
  if (isTooLong(passages)) return fail({ code: "too_long" });

  const job: Job = { requestIds: new Set(), cancelled: false };
  // Set before the first await, so a second press cancels instead of starting a twin.
  write(set, doc, { phase: "running", content, done: 0, total: 0, job });
  const progress = (done: number, total: number) => write(set, doc, { phase: "running", content, done, total, job });

  let language: string;
  try {
    language = await invoke<string>("translation_language");
  } catch (error) {
    if (!job.cancelled) fail(toError(error));
    return;
  }
  if (job.cancelled) return;

  const key = translationKey(language, content);
  const known = get(translationMemoryAtom).get(key);
  const missing = passages.filter((passage) => !known?.has(passage));
  if (known) remember(set, key, []);
  if (missing.length === 0) return write(set, doc, { phase: "shown", content, language });

  const requests = planRequests(missing);
  progress(0, requests.length);
  let next = 0;
  let done = 0;
  let failure: TranslationError | undefined;
  const worker = async () => {
    while (!failure && !job.cancelled && next < requests.length) {
      const chunk = requests[next++];
      const requestId = generateId("translation");
      job.requestIds.add(requestId);
      try {
        const answers = await invoke<(string | null)[]>("translate_passages", {
          requestId,
          sessionId: doc.sessionId,
          language,
          passages: chunk,
        });
        if (job.cancelled) return;
        const accepted = chunk.flatMap((passage, i): [string, string][] => {
          const answer = answers[i];
          return typeof answer === "string" && acceptAnswer(passage, answer) ? [[passage, answer]] : [];
        });
        if (accepted.length > 0) remember(set, key, accepted);
        progress(++done, requests.length);
      } catch (error) {
        if (job.cancelled) return;
        failure ??= toError(error);
      } finally {
        job.requestIds.delete(requestId);
      }
    }
  };
  await Promise.all(Array.from({ length: Math.min(CONCURRENT_REQUESTS, requests.length) }, worker));
  if (job.cancelled) return;
  if (failure) return fail(failure);
  const answers = get(translationMemoryAtom).get(key);
  const rejected = passages.filter((passage) => !answers?.has(passage)).length;
  if (rejected > 0) return fail({ code: "rejected", rejected, total: passages.length });
  write(set, doc, { phase: "new", content, language });
}

function toError(error: unknown): TranslationError {
  if (typeof error === "object" && error && "code" in error) return error as TranslationError;
  return { code: "failed", message: String(error).slice(0, 200) };
}
