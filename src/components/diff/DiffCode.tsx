import { useEffect, useRef, useSyncExternalStore, type ReactNode, type RefObject } from "react";
import { withHiddenMarks } from "@/components/diff/HiddenChars";
import { holdsSelectionEnd, subscribeLook } from "@/components/diff/heldSelection";
import { coloursOf, requestDecorations, type SyntaxSpan } from "@/lib/diffHighlight";
import type { DiffLine, Hunk } from "@/lib/prDiff";
import { marksOf, type TextSpan } from "@/lib/wordDiff";

function syntaxNodes(text: string, spans: SyntaxSpan[], from: number, to: number): ReactNode[] {
  const nodes: ReactNode[] = [];
  let at = from;
  for (const span of spans) {
    const start = Math.max(span.from, from);
    const end = Math.min(span.to, to);
    if (end <= start) continue;
    if (start > at) nodes.push(withHiddenMarks(text.slice(at, start)));
    nodes.push(
      <span key={start} data-syntax={span.token}>
        {withHiddenMarks(text.slice(start, end))}
      </span>,
    );
    at = end;
  }
  if (to > at) nodes.push(withHiddenMarks(text.slice(at, to)));
  return nodes;
}

function decorate(text: string, spans: SyntaxSpan[], marks: TextSpan[]): ReactNode {
  if (spans.length === 0 && marks.length === 0) return withHiddenMarks(text);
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

interface DiffCodeProps {
  chunk: Hunk;
  line: DiffLine;
  /// The element that holds the text.
  holder: RefObject<HTMLElement | null>;
}

/// Marks and colours that arrive after the first paint render only the lines they belong to.
export function DiffCode({ chunk, line, holder }: DiffCodeProps) {
  const shown = useRef<{ content: string; spans: SyntaxSpan[]; marks: TextSpan[] } | null>(null);
  const held = () =>
    shown.current?.content === line.content && holdsSelectionEnd(holder.current) ? shown.current : null;
  const spans = useSyncExternalStore(subscribeLook, () => held()?.spans ?? coloursOf(line));
  const marks = useSyncExternalStore(subscribeLook, () => held()?.marks ?? marksOf(line));
  shown.current = { content: line.content, spans, marks };
  useEffect(() => requestDecorations(chunk, line), [chunk, line]);
  return decorate(line.content, spans, marks);
}
