import type { ReactNode } from "react";

const HIDDEN = /([\u00AD\u061C\u180E\u200B-\u200F\u202A-\u202E\u2060-\u2064\u2066-\u206F\uFEFF\uFFF9-\uFFFB]|[\u{E0000}-\u{E007F}])/u;

/// Shows the characters that reorder or hide text as marks. The character stays inside its mark, so
/// a selection still counts and copies it, and the box is one column wide, as `columnsOf` counts it.
/// The box is also what stops a direction override from reaching the text around it.
export function withHiddenMarks(text: string): ReactNode {
  if (!HIDDEN.test(text)) return text;
  return text.split(HIDDEN).map((part, i) => {
    if (i % 2 === 0) return part;
    const code = `U+${part.codePointAt(0)?.toString(16).toUpperCase().padStart(4, "0")}`;
    return (
      <span
        key={i}
        data-hidden-char={code}
        title={`Hidden character ${code}`}
        className="inline-block w-[1ch] overflow-hidden rounded-[1px] bg-warning/70 align-top"
      >
        {part}
      </span>
    );
  });
}
