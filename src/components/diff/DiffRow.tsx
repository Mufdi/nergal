import { memo } from "react";
import type { DiffRowData } from "@/lib/diffLayout";
import type { DiffLine, LineType } from "@/lib/prDiff";

const LINE_BG: Partial<Record<LineType, string>> = {
  add: "bg-green-500/10",
  remove: "bg-red-500/10",
};

const LINE_TEXT: Partial<Record<LineType, string>> = {
  add: "text-green-400",
  remove: "text-red-400",
  context: "text-foreground/70",
};

const NUMBER_TEXT: Partial<Record<LineType, string>> = {
  add: "text-green-400/50",
  remove: "text-red-400/50",
  context: "text-muted-foreground/30",
};

function LineNumber({ side, line, split }: { side: "old" | "new"; line: DiffLine; split?: boolean }) {
  const number = side === "old" ? line.oldNum : line.newNum;
  const width = split ? "w-[var(--diff-number-width)]" : "w-10";
  const shared = `inline-block ${width} shrink-0 select-none pr-1 text-right ${NUMBER_TEXT[line.type]}`;
  return side === "old" ? (
    <span data-old={number ?? undefined} className={`${shared} before:content-[attr(data-old)]`} />
  ) : (
    <span data-new={number ?? undefined} className={`${shared} before:content-[attr(data-new)]`} />
  );
}

function Code({ side, line }: { side: "unified" | "old" | "new"; line: DiffLine }) {
  const wrap = side === "unified" ? "whitespace-pre" : "min-w-0 whitespace-pre-wrap break-all";
  return (
    <>
      <span
        className={`inline-block ${side === "unified" ? "w-4" : "w-[2ch]"} shrink-0 select-none text-center ${LINE_TEXT[line.type]}`}
      >
        {line.type === "add" ? "+" : line.type === "remove" ? "-" : " "}
      </span>
      <span
        data-diff-code={side}
        data-no-newline={line.noNewline ? "" : undefined}
        className={`flex-1 ${wrap} ${LINE_TEXT[line.type]} data-[no-newline]:after:select-none data-[no-newline]:after:pl-2 data-[no-newline]:after:text-muted-foreground data-[no-newline]:after:content-['No_newline_at_end_of_file']`}
      >
        {line.content}
      </span>
    </>
  );
}

function Cell({ side, line }: { side: "old" | "new"; line: DiffLine | null }) {
  const edge = side === "old" ? "border-r border-border/20" : "";
  if (!line) return <div data-diff-cell={side} className={`w-1/2 min-w-0 bg-secondary/10 px-1 ${edge}`} />;
  return (
    <div data-diff-cell={side} className={`flex w-1/2 min-w-0 px-1 ${edge}`}>
      <div className={`flex min-w-0 flex-1 ${LINE_BG[line.type] ?? ""}`}>
        <LineNumber side={side} line={line} split />
        <Code side={side} line={line} />
      </div>
    </div>
  );
}

export const DiffRow = memo(function DiffRow({ row }: { row: Exclude<DiffRowData, { kind: "separator" }> }) {
  if (row.kind === "pair") {
    return (
      <div data-diff-row="line" className="flex">
        <Cell side="old" line={row.left} />
        <Cell side="new" line={row.right} />
      </div>
    );
  }
  return (
    <div data-diff-row="line" className={`flex ${LINE_BG[row.line.type] ?? ""}`}>
      <LineNumber side="old" line={row.line} />
      <LineNumber side="new" line={row.line} />
      <Code side="unified" line={row.line} />
    </div>
  );
});
