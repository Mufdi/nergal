import type { DiffLine, LineType } from "@/lib/prDiff";

const LINE_BG: Record<LineType, string> = {
  add: "bg-green-500/10",
  remove: "bg-red-500/10",
  context: "",
  header: "",
  file: "",
};

const LINE_TEXT: Record<LineType, string> = {
  add: "text-green-400",
  remove: "text-red-400",
  context: "text-foreground/70",
  header: "text-muted-foreground",
  file: "text-foreground/90",
};

export function PrDiffRow({ line }: { line: DiffLine }) {
  const numColor = line.type === "add"
    ? "text-green-400/50"
    : line.type === "remove"
      ? "text-red-400/50"
      : "text-muted-foreground/30";

  return (
    <div className={`flex ${LINE_BG[line.type]}`}>
      <span className={`inline-block w-10 shrink-0 select-none pr-1 text-right ${numColor}`}>
        {line.oldNum ?? ""}
      </span>
      <span className={`inline-block w-10 shrink-0 select-none pr-1 text-right ${numColor}`}>
        {line.newNum ?? ""}
      </span>
      <span className={`inline-block w-4 shrink-0 select-none text-center ${LINE_TEXT[line.type]}`}>
        {line.type === "add" ? "+" : line.type === "remove" ? "-" : " "}
      </span>
      <span className={`flex-1 whitespace-pre ${LINE_TEXT[line.type]}`}>
        {line.content}
      </span>
    </div>
  );
}
