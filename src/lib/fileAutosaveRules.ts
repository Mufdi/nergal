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

export interface FileRecord {
  sessionId: string;
  path: string;
  /// File a save would write when the text was read; `null`: not known.
  target: string | null;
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

export function loadRecord(sessionId: string, path: string, raw: string, target: string | null): FileRecord {
  const text = normalize(raw);
  return {
    sessionId,
    path,
    target,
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

export function isDirty(record: FileRecord): boolean {
  return record.conflict !== null || record.text !== record.base;
}

export function isPending(record: FileRecord): boolean {
  return record.saving || record.error !== null || isDirty(record);
}

export function diskContent(record: FileRecord): string {
  return record.text.split("\n").join(record.eol);
}

export function editRecord(record: FileRecord, text: string): FileRecord {
  const next = { ...record, text };
  // Text back to the disk reference leaves nothing for the failed save to retry.
  if (!next.saving && !isDirty(next)) next.error = null;
  return next;
}

export function nextWrite(record: FileRecord): SaveWrite | null {
  if (record.saving || record.conflict !== null || !isDirty(record)) return null;
  return { content: diskContent(record), expected: record.disk };
}

export function keepMineWrite(record: FileRecord): SaveWrite | null {
  const { conflict } = record;
  if (record.saving || conflict === null) return null;
  return { content: diskContent(record), expected: conflict.kind === "changed" ? conflict.disk : null };
}

export function startSave(record: FileRecord): FileRecord {
  return { ...record, saving: true, loadDiskError: null };
}

export function endSave(record: FileRecord, write: SaveWrite, outcome: SaveOutcome): FileRecord {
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
