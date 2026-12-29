function fold(text: string): string {
  return text.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();
}

export function matchesSearch(query: string, identifier: string, title: string): boolean {
  const haystack = fold(`${identifier} ${title}`);
  return fold(query)
    .split(/\s+/)
    .every((word) => haystack.includes(word));
}
