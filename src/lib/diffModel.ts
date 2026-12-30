import { parsePrDiff, type DiffLine, type DiffSection, type Hunk } from "@/lib/prDiff";

export interface DiffChunk extends Hunk {
  /// Unchanged old lines between the previous chunk of the same file and this one.
  gap: number;
}

export interface ModelSection extends DiffSection {
  /// The section as received, line endings included.
  text: string;
}

export interface DiffModel {
  chunks: DiffChunk[];
  sections: ModelSection[];
}

export interface LinePair {
  left: DiffLine | null;
  right: DiffLine | null;
}

// An empty range `-n,0` sits after line n, so it covers no line and the next one is n + 1.
function gapBefore(chunk: Hunk, previous: Hunk | undefined): number {
  const first = chunk.oldCount === 0 ? chunk.oldStart + 1 : chunk.oldStart;
  let end = 0;
  if (previous?.ownFile === chunk.ownFile) {
    end = previous.oldCount === 0 ? previous.oldStart : previous.oldStart + previous.oldCount - 1;
  }
  return Math.max(0, first - end - 1);
}

const SECTION_START = "\ndiff --git ";

export function buildDiffModel(text: string): DiffModel {
  const { hunks, sections } = parsePrDiff(text.replace(/\n$/, ""));
  for (const hunk of hunks) {
    for (const line of hunk.body) {
      if (!line.content.endsWith("\r")) continue;
      line.content = line.content.slice(0, -1);
      line.cr = true;
    }
  }
  // Not a multiline regex: its `^` also matches after a CR or U+2028 inside a changed line.
  const raw = `\n${text}`
    .split(SECTION_START)
    .slice(1)
    .map((part, i, all) => `diff --git ${part}${i < all.length - 1 ? "\n" : ""}`);
  return {
    chunks: hunks.map((hunk, i) => ({ ...hunk, gap: gapBefore(hunk, hunks[i - 1]) })),
    sections: sections.map((section, i) => ({ ...section, text: raw[i] })),
  };
}

/// The chunk as a patch that `git apply` takes: the header of its file and its own lines.
export function chunkPatch(chunk: DiffChunk, chunks: DiffChunk[], sections: ModelSection[]): string | null {
  const at = chunks.filter((c) => c.ownFile === chunk.ownFile).indexOf(chunk);
  // Every body line starts with a sign or a space, so only a chunk header starts with `@@`.
  const patches = sections
    .filter((section) => section.ownFile === chunk.ownFile)
    .flatMap((section) => {
      const [header, ...hunks] = section.text.split(/\n(?=@@ )/);
      return hunks.map((hunk) => `${header}\n${hunk}${hunk.endsWith("\n") ? "" : "\n"}`);
    });
  return patches[at] ?? null;
}

export function pairLines(lines: DiffLine[]): LinePair[] {
  const pairs: LinePair[] = [];
  let i = 0;
  while (i < lines.length) {
    if (lines[i].type === "context") {
      pairs.push({ left: lines[i], right: lines[i] });
      i++;
      continue;
    }
    const removed: DiffLine[] = [];
    const added: DiffLine[] = [];
    while (lines[i]?.type === "remove") removed.push(lines[i++]);
    while (lines[i]?.type === "add") added.push(lines[i++]);
    for (let j = 0; j < Math.max(removed.length, added.length); j++) {
      pairs.push({ left: removed[j] ?? null, right: added[j] ?? null });
    }
  }
  return pairs;
}

// Only the old side is compared: it stays put while the new side is being edited.
function continues(next: DiffChunk, old: DiffChunk): boolean {
  const end = (chunk: DiffChunk) => chunk.oldStart + Math.max(chunk.oldCount, 1) - 1;
  return next.ownFile === old.ownFile && next.oldStart <= end(old) && old.oldStart <= end(next);
}

export function mapChunks(
  previous: DiffChunk[],
  next: DiffChunk[],
  active: number,
  collapsed: ReadonlySet<number>,
): { active: number; collapsed: Set<number> } {
  const hidden = next.filter((chunk) => {
    const sources = previous.filter((old) => continues(chunk, old));
    return sources.length > 0 && sources.every((old) => collapsed.has(old.index));
  });
  const old = previous.find((chunk) => chunk.index === active);
  const files = [...new Set(previous.map((chunk) => chunk.ownFile))];
  const target =
    old &&
    (next.find((chunk) => continues(chunk, old)) ??
      next.find((chunk) =>
        chunk.ownFile === old.ownFile
          ? chunk.oldStart > old.oldStart
          : files.indexOf(chunk.ownFile) > files.indexOf(old.ownFile),
      ) ??
      next[next.length - 1]);
  return {
    active: (target ?? next[0])?.index ?? 0,
    collapsed: new Set(hidden.map((chunk) => chunk.index)),
  };
}
