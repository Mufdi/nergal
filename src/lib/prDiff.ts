export type LineType = "add" | "remove" | "context" | "header" | "file";

export interface DiffLine {
  type: LineType;
  content: string;
  oldNum: number | null;
  newNum: number | null;
  hunkIndex: number;
  filePath?: string;
}

export interface Hunk {
  index: number;
  filePath: string;
  /// The file that the chunk's own `diff --git` line names. `filePath` differs from it when git
  /// quotes the name, which leaves the previous file as owner.
  ownFile: string;
  label: string;
  heading: string;
  startLine: number;
  body: DiffLine[];
}

export interface ParsedDiff {
  lines: DiffLine[];
  hunks: Hunk[];
  /// Files that change without a chunk, by own name.
  bareFiles: string[];
}

/// Parse a multi-file unified diff (the format `gh pr diff` returns) into a
/// flat line list and a hunk index. File boundaries are emitted as `file`
/// rows so the renderer can show "── path/to/file.ts ──" separators.
export function parsePrDiff(text: string): ParsedDiff {
  const lines: DiffLine[] = [];
  const hunks: Hunk[] = [];
  const bareFiles: string[] = [];
  let oldNum = 0;
  let newNum = 0;
  let hunkIndex = -1;
  let currentFile = "";
  let ownFile = "";
  // Header prefixes such as `--- ` are also valid changed lines once a chunk has started.
  let inHunk = false;
  let fileHasHunk = true;

  function push(line: DiffLine) {
    lines.push(line);
    if (inHunk) hunks[hunkIndex].body.push(line);
  }

  for (const raw of text.split("\n")) {
    if (raw.startsWith("diff --git ")) {
      if (!fileHasHunk) bareFiles.push(ownFile);
      inHunk = false;
      fileHasHunk = false;
      const match = raw.match(/diff --git a\/(.+?) b\/(.+)/);
      ownFile = match ? match[2] : raw.slice("diff --git ".length);
      if (match) {
        currentFile = match[2];
        lines.push({
          type: "file",
          content: currentFile,
          oldNum: null,
          newNum: null,
          hunkIndex: -1,
          filePath: currentFile,
        });
      }
      continue;
    }
    if (
      !inHunk &&
      (raw.startsWith("index ") ||
        raw.startsWith("--- ") ||
        raw.startsWith("+++ ") ||
        raw.startsWith("new file") ||
        raw.startsWith("deleted file") ||
        raw.startsWith("old mode") ||
        raw.startsWith("new mode") ||
        raw.startsWith("similarity index") ||
        raw.startsWith("rename from") ||
        raw.startsWith("rename to") ||
        raw.startsWith("Binary files"))
    ) {
      continue;
    }

    if (raw.startsWith("@@")) {
      hunkIndex++;
      const match = raw.match(/@@ -(\d+)(?:,\d+)? \+(\d+)(?:,\d+)? @@(.*)/);
      if (match) {
        oldNum = parseInt(match[1], 10);
        newNum = parseInt(match[2], 10);
      }
      const label = match?.[3]?.trim() ?? "";
      const heading = label ? `@@ ${label}` : `@@ Line ${oldNum}`;
      hunks.push({
        index: hunkIndex,
        filePath: currentFile,
        ownFile,
        label,
        heading,
        startLine: lines.length,
        body: [],
      });
      lines.push({ type: "header", content: heading, oldNum: null, newNum: null, hunkIndex, filePath: currentFile });
      inHunk = true;
      fileHasHunk = true;
    } else if (raw.startsWith("+")) {
      push({ type: "add", content: raw.slice(1), oldNum: null, newNum, hunkIndex, filePath: currentFile });
      newNum++;
    } else if (raw.startsWith("-")) {
      push({ type: "remove", content: raw.slice(1), oldNum, newNum: null, hunkIndex, filePath: currentFile });
      oldNum++;
    } else {
      const content = raw.startsWith(" ") ? raw.slice(1) : raw;
      if (oldNum > 0 || newNum > 0) {
        push({ type: "context", content, oldNum, newNum, hunkIndex, filePath: currentFile });
        oldNum++;
        newNum++;
      }
    }
  }
  if (!fileHasHunk) bareFiles.push(ownFile);

  return { lines, hunks, bareFiles };
}

export function diffFiles(hunks: Hunk[]): string[] {
  return [...new Set(hunks.map((h) => h.filePath))];
}

export function fileLineCounts(lines: DiffLine[]): Record<string, { adds: number; removes: number }> {
  const stats: Record<string, { adds: number; removes: number }> = {};
  for (const line of lines) {
    const fp = line.filePath;
    if (!fp || (line.type !== "add" && line.type !== "remove")) continue;
    if (!stats[fp]) stats[fp] = { adds: 0, removes: 0 };
    if (line.type === "add") stats[fp].adds += 1;
    else stats[fp].removes += 1;
  }
  return stats;
}
