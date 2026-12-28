import { WIKILINK_PATTERN } from "@/lib/markdown/remarkObsidianLinks";

export interface Wikilink {
  from: number;
  to: number;
  labelFrom: number;
  note: string;
  heading?: string;
  block?: string;
  alias?: string;
}

export function wikilinksIn(text: string, offset: number): Wikilink[] {
  return Array.from(text.matchAll(new RegExp(WIKILINK_PATTERN, "g")), (match) => {
    const [full, note, heading, block, alias] = match;
    const from = offset + match.index;
    const to = from + full.length;
    const labelFrom = alias === undefined ? from + 2 : to - 2 - alias.length;
    return { from, to, labelFrom, note, heading, block, alias };
  });
}

const count = (text: string, char: string) => text.split(char).length - 1;

export function bareUrlsIn(text: string, offset: number) {
  return Array.from(text.matchAll(/\bhttps?:\/\/[^\s<>"'`]+/gi), (match) => {
    let url = match[0];
    // Punctuation that ends the sentence or closes a bracket around the address is not part of it.
    for (;;) {
      const last = url[url.length - 1];
      const unopened =
        (last === ")" && count(url, ")") > count(url, "(")) || (last === "]" && count(url, "]") > count(url, "["));
      if (!unopened && !/[.,;:!?*_~]/.test(last)) break;
      url = url.slice(0, -1);
    }
    return { from: offset + match.index, to: offset + match.index + url.length, url };
  });
}
