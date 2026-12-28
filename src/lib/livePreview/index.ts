import { markdown, markdownLanguage } from "@codemirror/lang-markdown";
import type { Extension } from "@codemirror/state";

export { livePreview, type LivePreviewOptions } from "./decorations";
export { frontmatterSource } from "./frontmatter";
export { markdownLinkClicks, type MarkdownLinkOpeners } from "./linkClicks";

export function previewMarkdown(): Extension {
  // Autolink parses a long paragraph of log lines several times slower, and the others are not rendered.
  return markdown({
    base: markdownLanguage,
    extensions: { remove: ["Autolink", "Table", "Subscript", "Superscript", "Emoji"] },
  });
}
