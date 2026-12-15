export function elementOf(target: unknown): Element | null {
  if (typeof target !== "object" || target === null) return null;
  return (target as { nodeType?: number }).nodeType === 1 ? (target as Element) : null;
}
