export function isZenCovering(
  zenState: { open: boolean },
  conflictsZenOpen: boolean,
  prZen: unknown,
): boolean {
  return zenState.open || conflictsZenOpen || prZen !== null;
}
