export const PREVIEW_LIMIT = 262_144;
// micromark's autolink pass is quadratic in the length of a paragraph, so size alone does not bound
// the render: one pasted log with an open `[` took 36 s at 256 KB. At this budget (one run of 50,000
// characters) the worst log and URL shapes render in 0.9 to 1.9 s with production React in node.
export const PREVIEW_COST_BUDGET = 2_500_000_000;

/// The sum of the squared lengths of the runs of lines without a blank line, fenced code left out.
/// A run counts from its first `[`: without one the autolink pass stays linear.
function renderCost(text: string): number {
  let cost = 0;
  let run = 0;
  let fence: string | null = null;
  const close = () => {
    cost += run * run;
    run = 0;
  };
  for (const line of text.split("\n")) {
    const marker = /^ {0,3}(`{3,}|~{3,})(.*)$/.exec(line.trimEnd());
    if (fence) {
      if (marker && marker[1].startsWith(fence) && marker[2] === "") fence = null;
    } else if (marker && !(marker[1].startsWith("`") && marker[2].includes("`"))) {
      close();
      fence = marker[1];
    } else if (line.trim() === "") {
      close();
    } else if (run > 0) {
      run += line.length + 1;
    } else if (line.includes("[")) {
      run = line.length - line.indexOf("[") + 1;
    }
  }
  close();
  return cost;
}

export function previewRefusal(text: string): string | null {
  if (text.length > PREVIEW_LIMIT) return "This file is too large to preview (over 256 KB).";
  if (renderCost(text) > PREVIEW_COST_BUDGET) return "This file would take too long to preview.";
  return null;
}
