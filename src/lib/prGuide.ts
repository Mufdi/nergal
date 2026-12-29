import { parsePrDiff, type Hunk } from "@/lib/prDiff";

export const GUIDE_PAGE_SIZE = 100;
const EXPANDED_LINES_MAX = 1_500;

export interface GuideSection {
  title: string;
  explanation: string;
  chunks: number[];
}

export interface GuideResult {
  head: string;
  diff: string;
  sections: GuideSection[];
  partly_read: number[];
  not_read: number[];
  description_cut?: boolean;
}

export interface ShownSection extends GuideSection {
  files: string[];
  adds: number;
  removes: number;
}

/// Chunk numbers count the `@@` lines of the diff from 1; `hunks[n - 1]` is chunk `n`.
export interface Guide {
  head: string;
  hunks: Hunk[];
  sections: ShownSection[];
  order: number[];
  partlyRead: Set<number>;
  notRead: Set<number>;
  descriptionCut: boolean;
  arrivedAt: number;
}

function shownSection(section: GuideSection, hunks: Hunk[], bareFiles: string[] = []): ShownSection {
  const files = new Set<string>();
  let adds = 0;
  let removes = 0;
  for (const n of section.chunks) {
    files.add(hunks[n - 1].ownFile);
    for (const line of hunks[n - 1].body) {
      if (line.type === "add") adds++;
      else if (line.type === "remove") removes++;
    }
  }
  for (const file of bareFiles) files.add(file);
  return { ...section, files: [...files], adds, removes };
}

export function buildGuide(result: GuideResult, arrivedAt: number): Guide {
  // The text after the last line break would read as one more context line.
  const { hunks, bareFiles } = parsePrDiff(result.diff.replace(/\n$/, ""));
  const notRead = new Set(result.not_read);
  const used = new Set<number>();
  const sections: ShownSection[] = [];
  for (const section of result.sections) {
    const chunks = section.chunks.filter((n) => {
      if (!Number.isInteger(n) || n < 1 || n > hunks.length || notRead.has(n) || used.has(n)) return false;
      used.add(n);
      return true;
    });
    if (chunks.length > 0) sections.push(shownSection({ ...section, chunks }, hunks));
  }
  const other = hunks.map((h) => h.index + 1).filter((n) => !used.has(n));
  if (other.length > 0 || bareFiles.length > 0) {
    sections.push(shownSection({ title: "Other changes", explanation: "", chunks: other }, hunks, bareFiles));
  }
  return {
    head: result.head,
    hunks,
    sections,
    order: sections.flatMap((s) => s.chunks),
    partlyRead: new Set(result.partly_read),
    notRead,
    descriptionCut: result.description_cut === true,
    arrivedAt,
  };
}

export function readInFull(guide: Guide): number {
  return guide.order.filter((n) => !guide.partlyRead.has(n) && !guide.notRead.has(n)).length;
}

export function sectionIndexOf(guide: Guide, chunk: number): number {
  return guide.sections.findIndex((s) => s.chunks.includes(chunk));
}

export function pageOf(section: ShownSection, chunk: number): { start: number; chunks: number[] } {
  const at = Math.max(0, section.chunks.indexOf(chunk));
  const start = at - (at % GUIDE_PAGE_SIZE);
  return { start, chunks: section.chunks.slice(start, start + GUIDE_PAGE_SIZE) };
}

export function startsCollapsed(guide: Guide, pageChunks: number[]): Set<number> {
  const collapsed = new Set<number>();
  let lines = 0;
  for (const n of pageChunks) {
    lines += guide.hunks[n - 1].body.length;
    if (lines > EXPANDED_LINES_MAX) collapsed.add(n);
  }
  return collapsed;
}

/// A list that arrived before the guide can still name the head that the guide replaced.
export function isEarlierGuide(guide: Guide, listedHead: string | undefined, listedAt: number): boolean {
  return !!listedHead && listedHead !== guide.head && listedAt > guide.arrivedAt;
}

function typedLines(hunk: Hunk): string {
  const lines = [...hunk.body];
  // The parser gives the last chunk of a diff one empty context line more than the others.
  while (lines.length > 0 && lines[lines.length - 1].type === "context" && lines[lines.length - 1].content === "") {
    lines.pop();
  }
  // Only the Diff view strips the CR of a CRLF line.
  return lines.map((l) => `${l.type}:${l.content.replace(/\r$/, "")}`).join("\n");
}

/// Finds a guide chunk in another diff of the same pull request, by file and typed lines. A chunk
/// that is gone resolves to the first one of its file, and a file that is not listed to null.
export function locateChunk(guideHunks: Hunk[], chunk: number, viewHunks: Hunk[]): Hunk | null {
  const wanted = guideHunks[chunk - 1];
  if (!wanted) return null;
  const inFile = viewHunks.filter((h) => h.filePath === wanted.ownFile);
  if (inFile.length === 0) return null;
  const text = typedLines(wanted);
  const same = inFile.filter((h) => typedLines(h) === text);
  if (same.length === 0) return inFile[0];
  const position = guideHunks
    .filter((h) => h.ownFile === wanted.ownFile && typedLines(h) === text)
    .indexOf(wanted);
  return same[position] ?? same[same.length - 1];
}
