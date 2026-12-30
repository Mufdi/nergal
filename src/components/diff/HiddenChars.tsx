import type { ReactNode } from "react";

// A selector that picks the look of an emoji, or of the digit in a keycap, belongs to a visible character.
const HIDDEN =
  /([\0-\x08\x0A-\x1F\x7F-\x9F\u00AD\u034F\u061C\u115F\u1160\u17B4\u17B5\u180E\u200B-\u200F\u2028-\u202E\u2060-\u2064\u2066-\u206F\u2800\u3164\uFE00-\uFE0D\uFEFF\uFFA0\uFFF9-\uFFFB\u{E0000}-\u{E007F}\u{E0100}-\u{E01EF}]|(?<!\p{Extended_Pictographic})[\uFE0E\uFE0F](?!\u20E3))/u;

/// Shows the characters that reorder or hide text as marks. The character stays inside its mark, so
/// a selection still counts and copies it, and the box is one column wide, never wider than `columnsOf` counts.
/// Its height is fixed because U+2028 breaks the line. The box is also what stops a direction override from reaching the text around it.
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
        className="inline-block h-[1lh] w-[1ch] overflow-hidden rounded-[1px] bg-warning/70 align-top"
      >
        {part}
      </span>
    );
  });
}
