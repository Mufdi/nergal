import { carryColours } from "@/lib/diffHighlight";
import type { DiffChunk, DiffModel } from "@/lib/diffModel";
import { carryMarks } from "@/lib/wordDiff";

const bodyKey = (chunk: DiffChunk) =>
  JSON.stringify([chunk.ownFile, chunk.body.map((line) => [line.type, line.content, line.noNewline])]);

const FRAME = ["index", "filePath", "label", "gap", "startLine", "oldStart", "newStart"] as const;

/// The next read of a diff, with what the previous one already made for the chunks that did not
/// change. A chunk that only moved keeps its own lines, which carry the new line numbers.
export function keepUnchanged(previous: DiffModel, next: DiffModel): DiffModel {
  const sources = new Map<string, DiffChunk[]>();
  for (const chunk of previous.chunks) {
    const key = bodyKey(chunk);
    sources.set(key, [...(sources.get(key) ?? []), chunk]);
  }
  const chunks = next.chunks.map((chunk) => {
    const source = sources.get(bodyKey(chunk))?.shift();
    if (!source) return chunk;
    if (FRAME.every((field) => source[field] === chunk[field])) return source;
    chunk.body.forEach((line, i) => {
      carryColours(source.body[i], line);
      carryMarks(source.body[i], line);
    });
    return chunk;
  });
  return { ...next, chunks };
}
