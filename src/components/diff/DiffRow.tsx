import { memo, useRef } from "react";
import { DiffCode } from "@/components/diff/DiffCode";
import type { DiffRowData } from "@/lib/diffLayout";
import type { DiffLine, Hunk } from "@/lib/prDiff";

function LineNumber({ side, line, split }: { side: "old" | "new"; line: DiffLine; split?: boolean }) {
  const number = side === "old" ? line.oldNum : line.newNum;
  const width = split ? "w-[var(--diff-number-width)]" : "w-10";
  const shared = `inline-block ${width} shrink-0 select-none pr-1 text-right`;
  return side === "old" ? (
    <span data-diff-gutter data-old={number ?? undefined} className={`${shared} before:content-[attr(data-old)]`} />
  ) : (
    <span data-diff-gutter data-new={number ?? undefined} className={`${shared} before:content-[attr(data-new)]`} />
  );
}

function Code({ side, chunk, line }: { side: "unified" | "old" | "new"; chunk: Hunk; line: DiffLine }) {
  const wrap = side === "unified" ? "whitespace-pre" : "min-w-0 whitespace-pre-wrap break-all";
  const holder = useRef<HTMLSpanElement>(null);
  return (
    <>
      <span
        data-diff-sign
        className={`inline-block ${side === "unified" ? "w-4" : "w-[2ch]"} shrink-0 select-none text-center`}
      >
        {line.type === "add" ? "+" : line.type === "remove" ? "-" : " "}
      </span>
      <span
        ref={holder}
        data-diff-code={side}
        data-no-newline={line.noNewline ? "" : undefined}
        className={`flex-1 ${wrap} data-[no-newline]:after:select-none data-[no-newline]:after:pl-2 data-[no-newline]:after:text-muted-foreground data-[no-newline]:after:content-['No_newline_at_end_of_file']`}
      >
        <DiffCode chunk={chunk} line={line} holder={holder} />
      </span>
    </>
  );
}

function Cell({ side, chunk, line }: { side: "old" | "new"; chunk: Hunk; line: DiffLine | null }) {
  const edge = side === "old" ? "border-r border-border/20" : "";
  if (!line) return <div data-diff-cell={side} data-diff-empty className={`w-1/2 min-w-0 px-1 ${edge}`} />;
  return (
    <div data-diff-cell={side} className={`flex w-1/2 min-w-0 px-1 ${edge}`}>
      <div data-diff-line={line.type} className="flex min-w-0 flex-1">
        <LineNumber side={side} line={line} split />
        <Code side={side} chunk={chunk} line={line} />
      </div>
    </div>
  );
}

interface DiffRowProps {
  chunk: Hunk;
  row: Exclude<DiffRowData, { kind: "separator" }>;
}

export const DiffRow = memo(function DiffRow({ chunk, row }: DiffRowProps) {
  if (row.kind === "pair") {
    return (
      <div data-diff-row="line" className="flex">
        <Cell side="old" chunk={chunk} line={row.left} />
        <Cell side="new" chunk={chunk} line={row.right} />
      </div>
    );
  }
  return (
    <div data-diff-row="line" data-diff-line={row.line.type} className="flex">
      <LineNumber side="old" line={row.line} />
      <LineNumber side="new" line={row.line} />
      <Code side="unified" chunk={chunk} line={row.line} />
    </div>
  );
});
