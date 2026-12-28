import { EditorView } from "@codemirror/view";

// Translucent, because an opaque background would cover the selection, which is drawn behind the text.
const codeBackground = "color-mix(in srgb, var(--foreground) 7%, transparent)";

const heading = (fontSize: string, color = "var(--foreground)") => ({
  "&, & *": { color, textDecoration: "none" },
  fontSize,
  fontWeight: "600",
});

export const previewTheme = EditorView.baseTheme({
  ".cm-lp-h1": { ...heading("1.5em"), borderBottom: "1px solid var(--border)" },
  ".cm-lp-h2": heading("1.33em"),
  ".cm-lp-h3": heading("1.17em"),
  ".cm-lp-h4": heading("1em"),
  ".cm-lp-h5": heading("1em"),
  ".cm-lp-h6": heading("1em", "var(--secondary-foreground)"),
  ".cm-lp-strong, .cm-lp-strong *": { fontWeight: "700" },
  ".cm-lp-em, .cm-lp-em *": { fontStyle: "italic" },
  ".cm-lp-strike, .cm-lp-strike *": { textDecoration: "line-through" },
  ".cm-lp-code, .cm-lp-codeblock": { fontFamily: "var(--font-mono)", backgroundColor: codeBackground },
  ".cm-lp-code": { borderRadius: "3px", padding: "0 0.25em" },
  ".cm-lp-quote": { borderLeft: "2px solid var(--accent)", color: "var(--secondary-foreground)" },
  ".cm-line.cm-lp-quote": { paddingLeft: "0.75em" },
  ".cm-lp-link, .cm-lp-link *": { color: "var(--accent)", textDecoration: "underline" },
  ".cm-lp-bullet": { color: "var(--muted-foreground)" },
  ".cm-lp-task": {
    display: "inline-block",
    position: "relative",
    width: "0.85em",
    height: "0.85em",
    verticalAlign: "-0.05em",
    border: "1px solid var(--secondary-foreground)",
    borderRadius: "3px",
  },
  '.cm-lp-task[data-checked="true"]': { backgroundColor: "var(--accent)", borderColor: "var(--accent)" },
  '.cm-lp-task[data-checked="true"]::after': {
    content: '""',
    position: "absolute",
    left: "0.27em",
    top: "0.1em",
    width: "0.2em",
    height: "0.45em",
    border: "solid var(--primary-foreground)",
    borderWidth: "0 2px 2px 0",
    transform: "rotate(45deg)",
  },
  ".cm-lp-hr": {
    display: "inline-block",
    width: "100%",
    verticalAlign: "middle",
    borderTop: "1px solid var(--border)",
  },
});
