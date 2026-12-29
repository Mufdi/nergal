import type { Nodes, Parent, Root, RootContent } from "mdast";
import remarkGfm from "remark-gfm";
import remarkParse from "remark-parse";
import { unified } from "unified";
import { FRONTMATTER_PATTERN } from "./frontmatter";
import { WIKILINK_PATTERN } from "./remarkObsidianLinks";

export const MAX_DOCUMENT_CHARS = 96_000;
export const MAX_PASSAGE_CHARS = 12_000;
// A model call takes about 3 s per 1,000 characters, so small requests in parallel end sooner.
const MAX_REQUEST_CHARS = 2_500;
const MAX_REQUEST_PASSAGES = 80;

const PAIR_TYPES = new Set(["link", "linkReference", "emphasis", "strong", "delete"]);
const LITERAL = new RegExp(`${WIKILINK_PATTERN}|[⟦⟧]`, "g");
const MARK = /⟦(\/?)(\d+)⟧/g;
// Frontmatter starts on the line after its opening rule; a blank one makes it a plain rule.
const RULE_THEN_BLANK = /^\uFEFF?---[ \t]*\r?\n[ \t]*\r?\n/;

interface Passage {
  text: string;
  marks: Map<number, RootContent>;
  pairs: Set<number>;
}

type Piece = string | { mark: number; children: Piece[] | null };

function plainText(node: Nodes): string {
  if ("value" in node) return node.value;
  return "children" in node ? (node.children as Nodes[]).map(plainText).join("") : "";
}

function linkTargets(tree: Root): Map<string, string> {
  const targets = new Map<string, string>();
  const walk = (node: Nodes) => {
    if (node.type === "definition") targets.set(node.identifier, node.url);
    if ("children" in node) (node.children as Nodes[]).forEach(walk);
  };
  walk(tree);
  return targets;
}

function isPair(node: RootContent, targets: Map<string, string>): boolean {
  if (!PAIR_TYPES.has(node.type)) return false;
  // With nothing inside, no answer could leave the pair filled.
  if (!(node as Parent).children.some((child) => child.type !== "text" || child.value.trim())) return false;
  if (node.type !== "link" && node.type !== "linkReference") return true;
  const url = node.type === "link" ? node.url : (targets.get(node.identifier) ?? "");
  const text = plainText(node);
  return !url.startsWith("obsidian:") && ![text, `http://${text}`, `mailto:${text}`].includes(url);
}

function serialize(children: RootContent[], targets: Map<string, string>): Passage {
  const marks = new Map<number, RootContent>();
  const pairs = new Set<number>();
  let count = 0;
  const leaf = (node: RootContent) => {
    marks.set(++count, node);
    return `⟦${count}⟧`;
  };
  const visit = (node: RootContent): string => {
    if (node.type === "text") {
      const value = node.value.replace(/\r\n?|\n/g, " ");
      let out = "";
      let from = 0;
      for (const match of value.matchAll(LITERAL)) {
        out += value.slice(from, match.index) + leaf({ type: "text", value: match[0] });
        from = match.index + match[0].length;
      }
      return out + value.slice(from);
    }
    if (!isPair(node, targets)) return leaf(node);
    const mark = ++count;
    marks.set(mark, node);
    pairs.add(mark);
    const inner = (node as Parent).children.map(visit).join("");
    return `⟦${mark}⟧${inner}⟦/${mark}⟧`;
  };
  const text = children.map(visit).join("");
  return { text, marks, pairs };
}

function forEachPassage(tree: Root, source: string, use: (node: Parent, passage: Passage) => void): void {
  const frontmatterEnd = RULE_THEN_BLANK.test(source) ? 0 : (FRONTMATTER_PATTERN.exec(source)?.[0].length ?? 0);
  const targets = linkTargets(tree);
  const walk = (node: Nodes) => {
    if (frontmatterEnd && node.type !== "root" && (node.position?.start.offset ?? frontmatterEnd) < frontmatterEnd) return;
    if (node.type === "paragraph" || node.type === "heading" || node.type === "tableCell") {
      const passage = serialize(node.children, targets);
      if (/\p{L}/u.test(passage.text.replace(MARK, ""))) use(node, passage);
      return;
    }
    if ("children" in node) (node.children as Nodes[]).forEach(walk);
  };
  walk(tree);
}

/// The different passages of a document, in document order.
export function collectPassages(content: string): string[] {
  const tree = unified().use(remarkParse).use(remarkGfm).parse(content);
  const passages = new Set<string>();
  forEachPassage(tree, content, (_, passage) => passages.add(passage.text));
  return [...passages];
}

/// One of several texts that are shown apart and translated with one press.
export interface TranslationPiece {
  text: string;
  /// Shown as plain text, so it is one passage and never read as markdown.
  plain?: boolean;
}

/// Each piece is parsed alone, so nothing in one, such as an open code fence, changes another.
export function collectPiecePassages(pieces: TranslationPiece[]): string[] {
  const passages = new Set<string>();
  let failure: unknown;
  for (const { text, plain } of pieces) {
    if (plain) {
      // A literal mark could never come back as an accepted answer.
      if (/\p{L}/u.test(text) && !/[⟦⟧]/.test(text)) passages.add(text);
      continue;
    }
    try {
      for (const passage of collectPassages(text)) passages.add(passage);
    } catch (error) {
      failure ??= error;
    }
  }
  if (passages.size === 0 && failure) throw failure;
  return [...passages];
}

/// `parents` maps every mark to the mark around it, 0 at the top. Null when a mark repeats, does not
/// nest, or a link or emphasis is left empty.
function parseMarks(text: string, pairs: Set<number>): { tree: Piece[]; parents: Map<number, number> } | null {
  const root: Piece[] = [];
  const stack: { mark: number; children: Piece[] }[] = [{ mark: 0, children: root }];
  const parents = new Map<number, number>();
  let from = 0;
  const addText = (value: string) => {
    if (/[⟦⟧]/.test(value)) return false;
    if (value) stack[stack.length - 1].children.push(value);
    return true;
  };
  for (const match of text.matchAll(MARK)) {
    if (!addText(text.slice(from, match.index))) return null;
    from = match.index + match[0].length;
    const mark = Number(match[2]);
    const top = stack[stack.length - 1];
    if (match[1]) {
      if (top.mark !== mark || !top.children.some((piece) => typeof piece !== "string" || piece.trim())) return null;
      stack.pop();
      continue;
    }
    if (parents.has(mark)) return null;
    parents.set(mark, top.mark);
    const children: Piece[] | null = pairs.has(mark) ? [] : null;
    top.children.push({ mark, children });
    if (children) stack.push({ mark, children });
  }
  if (!addText(text.slice(from)) || stack.length !== 1) return null;
  return { tree: root, parents };
}

function parseAnswer(passage: string, answer: string): Piece[] | null {
  if (!/\p{L}/u.test(answer.replace(MARK, "")) || answer.length > passage.length * 4 + 200) return null;
  const pairs = new Set<number>();
  for (const match of passage.matchAll(MARK)) if (match[1]) pairs.add(Number(match[2]));
  const sent = parseMarks(passage, pairs);
  const got = parseMarks(answer, pairs);
  if (!sent || !got || sent.parents.size !== got.parents.size) return null;
  for (const [mark, parent] of sent.parents) if (got.parents.get(mark) !== parent) return null;
  return got.tree;
}

export function acceptAnswer(passage: string, answer: string): boolean {
  return parseAnswer(passage, answer) !== null;
}

// An answer only ever becomes text nodes, so it is never read as markdown or HTML.
function rebuild(pieces: Piece[], marks: Map<number, RootContent>): RootContent[] {
  return pieces.flatMap((piece): RootContent[] => {
    if (typeof piece === "string") return [{ type: "text", value: piece }];
    const node = marks.get(piece.mark);
    if (!node) return [];
    return [piece.children ? ({ ...node, children: rebuild(piece.children, marks) } as RootContent) : node];
  });
}

/// Must run after every other remark plugin, so it sees the nodes that will render.
export function remarkTranslation(answers: ReadonlyMap<string, string>) {
  return (tree: Root, file: { toString(): string }) => {
    forEachPassage(tree, String(file), (node, passage) => {
      const answer = answers.get(passage.text);
      const pieces = answer === undefined ? null : parseAnswer(passage.text, answer);
      if (pieces) node.children = rebuild(pieces, passage.marks) as Parent["children"];
    });
  };
}

export function isTooLong(passages: string[]): boolean {
  return (
    passages.some((p) => p.length > MAX_PASSAGE_CHARS) ||
    passages.reduce((total, p) => total + p.length, 0) > MAX_DOCUMENT_CHARS
  );
}

/// One entry per request. A passage longer than the limit of a request goes alone.
export function planRequests(passages: string[]): string[][] {
  const requests: string[][] = [];
  let size = 0;
  for (const passage of passages) {
    const current = requests[requests.length - 1];
    if (current && current.length < MAX_REQUEST_PASSAGES && size + passage.length <= MAX_REQUEST_CHARS) {
      current.push(passage);
      size += passage.length;
    } else {
      requests.push([passage]);
      size = passage.length;
    }
  }
  return requests;
}
