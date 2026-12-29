import { useEffect, useSyncExternalStore, type ReactNode } from "react";
import { coloursOf, requestDecorations, subscribeDecorations, type SyntaxSpan } from "@/lib/diffHighlight";
import type { DiffLine, Hunk } from "@/lib/prDiff";
import { marksOf, type TextSpan } from "@/lib/wordDiff";

function syntaxNodes(text: string, spans: SyntaxSpan[], from: number, to: number): ReactNode[] {
  const nodes: ReactNode[] = [];
  let at = from;
  for (const span of spans) {
    const start = Math.max(span.from, from);
    const end = Math.min(span.to, to);
    if (end <= start) continue;
    if (start > at) nodes.push(text.slice(at, start));
    nodes.push(
      <span key={start} data-syntax={span.token}>
        {text.slice(start, end)}
      </span>,
    );
    at = end;
  }
  if (to > at) nodes.push(text.slice(at, to));
  return nodes;
}

function decorate(text: string, spans: SyntaxSpan[], marks: TextSpan[]): ReactNode {
  if (spans.length === 0 && marks.length === 0) return text;
  const nodes: ReactNode[] = [];
  let at = 0;
  for (const mark of marks) {
    nodes.push(...syntaxNodes(text, spans, at, mark.from));
    nodes.push(
      <span key={`word:${mark.from}`} data-diff-word>
        {syntaxNodes(text, spans, mark.from, mark.to)}
      </span>,
    );
    at = mark.to;
  }
  nodes.push(...syntaxNodes(text, spans, at, text.length));
  return nodes;
}

/// Marks and colours arrive after the first paint and render only the lines they belong to.
export function DiffCode({ chunk, line }: { chunk: Hunk; line: DiffLine }) {
  const spans = useSyncExternalStore(subscribeDecorations, () => coloursOf(line));
  const marks = useSyncExternalStore(subscribeDecorations, () => marksOf(line));
  useEffect(() => requestDecorations(chunk, line), [chunk, line]);
  return decorate(line.content, spans, marks);
}
