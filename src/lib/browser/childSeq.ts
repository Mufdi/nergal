const counters = new Map<string, number>();

export function nextChildSeq(tabId: string): number {
  const next = (counters.get(tabId) ?? 0) + 1;
  counters.set(tabId, next);
  return next;
}

export function resetChildSeq(): void {
  counters.clear();
}
