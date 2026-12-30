import { buildDiffModel, type DiffChunk, type DiffModel, type ModelSection } from "@/lib/diffModel";
import { isGeneratedFile } from "@/lib/generatedFiles";
import type { TranslationPiece } from "@/lib/markdown/translation";
import type { Hunk } from "@/lib/prDiff";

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

export type SectionKind = "model" | "other" | "changes" | "generated";

export interface ShownSection extends GuideSection {
  /// Only the text of a `model` section comes from the model.
  kind: SectionKind;
  files: string[];
  adds: number;
  removes: number;
}

/// Chunk numbers count the `@@` lines of the diff from 1; `hunks[n - 1]` is chunk `n`.
export interface Guide {
  head: string;
  hunks: DiffChunk[];
  /// The raw parts of this diff, one per file. The Diff view can already hold newer ones.
  parts: ModelSection[];
  sections: ShownSection[];
  order: number[];
  partlyRead: Set<number>;
  notRead: Set<number>;
  descriptionCut: boolean;
  /// 0 for the changes of the Diff view, which no model wrote.
  arrivedAt: number;
}

/// The lines of a part above its first chunk, without those that change when only the text does.
/// A file without a chunk keeps all of them: its `index` line is the only trace of its content.
function headerOf(part: ModelSection): string {
  const lines = part.text.split("\n");
  const first = lines.findIndex((line) => line.startsWith("@@"));
  if (first < 0) return part.text;
  return lines.slice(0, first).filter((line) => !/^(?:(?:dis)?similarity )?index /.test(line)).join("\n");
}

/// What a part changes besides its lines, in words.
export function fileStates(part: ModelSection): string[] {
  const header = headerOf(part);
  const value = (name: string) => new RegExp(`^${name} (.*)$`, "m").exec(header)?.[1];
  const states: string[] = [];
  const add = (from: string | undefined, words: (value: string) => string) => {
    if (from !== undefined) states.push(words(from));
  };
  add(value("rename from"), (from) => `renamed from ${from}`);
  add(value("copy from"), (from) => `copied from ${from}`);
  add(value("new file mode"), (mode) => (mode === "100644" ? "new" : `new, mode ${mode}`));
  add(value("deleted file mode"), () => "deleted");
  add(value("old mode"), (old) => `mode ${old} → ${value("new mode")}`);
  if (/^(?:Binary files |GIT binary patch)/m.test(header)) states.push("binary");
  return states;
}

export interface PrGuideEntry {
  guide: Guide;
  active: number;
  /// Chunks the user expanded or collapsed; the others keep the start state of their page.
  collapsed: Record<number, boolean>;
  /// Indexes of `guide.sections`.
  reviewed: ReadonlySet<number>;
}

/// The place of the reader in the changes of the Diff view, by content, because each viewer can
/// hold another diff.
export interface ChangesPlace {
  active: string | null;
  toggled: Record<string, boolean>;
}

function shownSection(
  section: GuideSection & { kind: SectionKind },
  hunks: Hunk[],
  bareFiles: string[] = [],
): ShownSection {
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

/// Every chunk of `model` lands in exactly one section, whatever `wanted` names.
function arrange(
  model: DiffModel,
  wanted: GuideSection[],
  notRead: ReadonlySet<number>,
  rest: { kind: SectionKind; title: string },
): Pick<Guide, "hunks" | "parts" | "sections" | "order"> {
  // The gap counts from the previous chunk of the file, which a section can show elsewhere.
  const hunks = model.chunks.map((chunk) => ({ ...chunk, gap: 0 }));
  const numbers = hunks.map((_, i) => i + 1);
  // By both names, or a rename into `vendor/` would move the code of the project out of sight.
  const byTool = new Set(
    model.sections
      .filter(({ ownFile, renamedFrom }) => isGeneratedFile(ownFile) && (!renamedFrom || isGeneratedFile(renamedFrom)))
      .map(({ ownFile }) => ownFile),
  );
  const generated = numbers.filter((n) => byTool.has(hunks[n - 1].ownFile));
  const apart = generated.length < hunks.length ? generated : [];
  const used = new Set(apart);
  const sections: ShownSection[] = [];
  for (const { title, explanation, chunks: named } of wanted) {
    const chunks = named.filter((n) => {
      if (!Number.isInteger(n) || n < 1 || n > hunks.length || notRead.has(n) || used.has(n)) return false;
      used.add(n);
      return true;
    });
    if (chunks.length > 0) sections.push(shownSection({ kind: "model", title, explanation, chunks }, hunks));
  }
  const withChunks = new Set(hunks.map((h) => h.ownFile));
  const bareFiles = model.sections.map((s) => s.ownFile).filter((file) => !withChunks.has(file));
  const left = numbers.filter((n) => !used.has(n));
  if (left.length > 0 || bareFiles.length > 0) {
    sections.push(shownSection({ ...rest, explanation: "", chunks: left }, hunks, bareFiles));
  }
  if (apart.length > 0) {
    sections.push(
      shownSection(
        {
          kind: "generated",
          title: "Generated and lock files",
          explanation: "Grouped by file name only. Check them too.",
          chunks: apart,
        },
        hunks,
      ),
    );
  }
  return { hunks, parts: model.sections, sections, order: sections.flatMap((s) => s.chunks) };
}

export function buildGuide(result: GuideResult, arrivedAt: number): Guide {
  const notRead = new Set(result.not_read);
  return {
    ...arrange(buildDiffModel(result.diff), result.sections, notRead, { kind: "other", title: "Other changes" }),
    head: result.head,
    partlyRead: new Set(result.partly_read),
    notRead,
    descriptionCut: result.description_cut === true,
    arrivedAt,
  };
}

export function buildAllChanges(model: DiffModel): Guide {
  return {
    ...arrange(model, [], new Set(), { kind: "changes", title: "All changes" }),
    head: "",
    partlyRead: new Set(),
    notRead: new Set(),
    descriptionCut: false,
    arrivedAt: 0,
  };
}

const keysOfHunks = new WeakMap<Hunk[], string[]>();

/// One key per chunk: its file, its exact lines and its position among equal chunks of that file.
/// Line numbers are left out, so code that only moved keeps its key.
export function contentKeys(hunks: Hunk[]): string[] {
  const known = keysOfHunks.get(hunks);
  if (known) return known;
  const seen = new Map<string, number>();
  const keys = hunks.map((hunk) => {
    const text = JSON.stringify([hunk.ownFile, hunk.body.map((l) => [l.type, l.content, l.noNewline === true, l.cr === true])]);
    const position = seen.get(text) ?? 0;
    seen.set(text, position + 1);
    return `${position}:${text}`;
  });
  keysOfHunks.set(hunks, keys);
  return keys;
}

export function entryAt(guide: Guide, place: ChangesPlace | undefined): PrGuideEntry {
  const entry: PrGuideEntry = { guide, active: guide.order[0] ?? 0, collapsed: {}, reviewed: new Set() };
  if (!place) return entry;
  contentKeys(guide.hunks).forEach((key, i) => {
    if (key === place.active) entry.active = i + 1;
    if (key in place.toggled) entry.collapsed[i + 1] = place.toggled[key];
  });
  return entry;
}

/// Per file, all of its headers, and whether it changes without a chunk.
function fileHeaders(guide: Guide): Map<string, { header: string; bare: boolean }> {
  const chunked = new Set(guide.hunks.map((hunk) => hunk.ownFile));
  const headers = new Map<string, { header: string; bare: boolean }>();
  for (const part of guide.parts) {
    const header = (headers.get(part.ownFile)?.header ?? "") + headerOf(part);
    headers.set(part.ownFile, { header, bare: !chunked.has(part.ownFile) });
  }
  return headers;
}

/// Sections of `next` that hold nothing new: every chunk was in a reviewed section with exactly the
/// same content, with the same files without chunks beside them, and no file changed its header.
export function carryReviewed(previous: PrGuideEntry | undefined, next: Guide): Set<number> {
  if (!previous || previous.reviewed.size === 0) return new Set();
  const before = contentKeys(previous.guide.hunks);
  const done = new Set(
    [...previous.reviewed].flatMap((i) => previous.guide.sections[i].chunks.map((n) => before[n - 1])),
  );
  const after = contentKeys(next.hunks);
  const headersBefore = fileHeaders(previous.guide);
  const headersAfter = fileHeaders(next);
  const sources = [...previous.reviewed].map((i) => {
    const { chunks, files } = previous.guide.sections[i];
    return { keys: new Set(chunks.map((n) => before[n - 1])), bare: files.filter((f) => headersBefore.get(f)?.bare) };
  });
  const sameFiles = ({ chunks, files }: ShownSection) => {
    const keys = chunks.map((n) => after[n - 1]);
    const seen = new Set(sources.filter((s) => keys.some((key) => s.keys.has(key))).flatMap((s) => s.bare));
    const bare = files.filter((file) => headersAfter.get(file)?.bare);
    return (
      bare.length === seen.size &&
      bare.every((file) => seen.has(file)) &&
      files.every((file) => headersAfter.get(file)?.header === headersBefore.get(file)?.header)
    );
  };
  return new Set(
    next.sections.flatMap((section, i) =>
      section.chunks.length > 0 && section.chunks.every((n) => done.has(after[n - 1])) && sameFiles(section) ? [i] : [],
    ),
  );
}

/// Indexes of the sections that hold a chunk. A section that only names files is no stop.
export function sectionStops(guide: Guide): number[] {
  return guide.sections.flatMap((section, i) => (section.chunks.length > 0 ? [i] : []));
}

export function chunkBeside(guide: Guide, chunk: number, step: -1 | 1): number {
  return guide.order[guide.order.indexOf(chunk) + step] ?? chunk;
}

export function sectionStartBeside(guide: Guide, chunk: number, step: -1 | 1): number {
  const stops = sectionStops(guide);
  const next = stops[stops.indexOf(sectionIndexOf(guide, chunk)) + step];
  return next === undefined ? chunk : guide.sections[next].chunks[0];
}

export function isChunkCollapsed({ guide, collapsed }: PrGuideEntry, chunk: number): boolean {
  const section = guide.sections[sectionIndexOf(guide, chunk)];
  if (!section) return false;
  return collapsed[chunk] ?? startsCollapsed(guide, pageOf(section, chunk).chunks).has(chunk);
}

/// The texts one press translates: never a text of Nergal, so that two viewers with other diffs
/// hold the same document, and never a description that the view refuses to show.
export function translatablePieces(
  guide: Guide | undefined,
  description: { body: string; refused: boolean } | null,
): TranslationPiece[] {
  const pieces: TranslationPiece[] = [];
  if (description && !description.refused) pieces.push({ text: description.body });
  for (const section of guide?.sections ?? []) {
    if (section.kind === "model") pieces.push({ text: section.title, plain: true }, { text: section.explanation });
  }
  return pieces.filter((piece) => piece.text.trim() !== "");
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
