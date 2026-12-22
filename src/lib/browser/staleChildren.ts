export interface StaleChildren {
  close: string[];
  drop: string[];
}

/// A tab that still exists but no longer qualifies for a page view (it navigated to a blank
/// URL) must have its backend view closed, or the orphan stays painted over the homepage.
export function staleChildren(
  recordIds: Iterable<string>,
  known: ReadonlySet<string>,
  existingTabIds: ReadonlySet<string>,
): StaleChildren {
  const out: StaleChildren = { close: [], drop: [] };
  for (const id of recordIds) {
    if (known.has(id)) continue;
    (existingTabIds.has(id) ? out.close : out.drop).push(id);
  }
  return out;
}
