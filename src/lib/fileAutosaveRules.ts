export type FileConflict = { kind: "changed"; disk: string } | { kind: "deleted" };

export type SaveOutcome =
  | { status: "written" }
  | { status: "changed"; disk: string }
  | { status: "missing" }
  | { status: "failed"; error: string };

export interface SaveWrite {
  content: string;
  /// `null`: the file must not exist.
  expected: string | null;
}

export interface TextRecord {
  /// Editor text, always with "\n" endings.
  text: string;
  /// Disk reference as read or written, because the backend compares it byte for byte.
  disk: string;
  /// `disk` with "\n" endings, to compare with `text`.
  base: string;
  eol: string;
  saving: boolean;
  conflict: FileConflict | null;
  error: string | null;
  loadDiskError: string | null;
}

export interface FileRecord extends TextRecord {
  sessionId: string;
  path: string;
  /// File a save would write when the text was read; `null`: not known.
  target: string | null;
}

const LINE_ENDING = /\r\n?|\n/;

function normalize(raw: string): string {
  return raw.split(LINE_ENDING).join("\n");
}

function dominantEnding(raw: string): string {
  const crlf = raw.match(/\r\n/g)?.length ?? 0;
  const lf = (raw.match(/\n/g)?.length ?? 0) - crlf;
  const cr = (raw.match(/\r/g)?.length ?? 0) - crlf;
  if (crlf > lf && crlf >= cr) return "\r\n";
  return cr > lf && cr > crlf ? "\r" : "\n";
}

export function loadText(raw: string): TextRecord {
  const text = normalize(raw);
  return {
    text,
    disk: raw,
    base: text,
    eol: dominantEnding(raw),
    saving: false,
    conflict: null,
    error: null,
    loadDiskError: null,
  };
}

export function loadRecord(sessionId: string, path: string, raw: string, target: string | null): FileRecord {
  return { sessionId, path, target, ...loadText(raw) };
}

export function isDirty(record: TextRecord): boolean {
  return record.conflict !== null || record.text !== record.base;
}

export function isPending(record: TextRecord): boolean {
  return record.saving || record.error !== null || isDirty(record);
}

export function diskContent(record: TextRecord): string {
  return record.text.split("\n").join(record.eol);
}

export function editRecord<R extends TextRecord>(record: R, text: string): R {
  const next = { ...record, text };
  // Text back to the disk reference leaves nothing for the failed save to retry.
  if (!next.saving && !isDirty(next)) next.error = null;
  return next;
}

export function nextWrite(record: TextRecord): SaveWrite | null {
  if (record.saving || record.conflict !== null || !isDirty(record)) return null;
  return { content: diskContent(record), expected: record.disk };
}

export function keepMineWrite(record: TextRecord): SaveWrite | null {
  const { conflict } = record;
  if (record.saving || conflict === null) return null;
  return { content: diskContent(record), expected: conflict.kind === "changed" ? conflict.disk : null };
}

export function startSave<R extends TextRecord>(record: R): R {
  return { ...record, saving: true, loadDiskError: null };
}

export function endSave<R extends TextRecord>(record: R, write: SaveWrite, outcome: SaveOutcome): R {
  const next = { ...record, saving: false, error: null };
  switch (outcome.status) {
    case "written":
      return { ...next, disk: write.content, base: normalize(write.content), conflict: null };
    case "changed":
      return { ...next, conflict: { kind: "changed", disk: outcome.disk } };
    case "missing":
      return { ...next, conflict: { kind: "deleted" } };
    case "failed":
      return { ...next, error: isDirty(next) ? outcome.error : null };
  }
}

/// Judges a text found on disk (`null`: no file) against the record. Answers `null` when the file
/// is gone and nothing is unsaved.
export function judgeDisk<R extends TextRecord>(record: R, disk: string | null): R | null {
  if (disk === record.disk) return record.conflict === null ? record : { ...record, conflict: null };
  if (disk === null) return isDirty(record) ? { ...record, conflict: { kind: "deleted" }, error: null } : null;
  const text = normalize(disk);
  if (text !== record.text && isDirty(record)) return { ...record, conflict: { kind: "changed", disk }, error: null };
  return { ...record, text, disk, base: text, eol: dominantEnding(disk), conflict: null, error: null };
}
