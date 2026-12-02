import type { PrZenTarget } from "@/stores/zenMode";

export function isZenCovering(
  zenState: { open: boolean },
  conflictsZenOpen: boolean,
  prZen: PrZenTarget | null,
): boolean {
  return zenState.open || conflictsZenOpen || prZen !== null;
}
