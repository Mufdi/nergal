export type NavDirection = "down" | "up";

export function nextNavKey(keys: string[], current: string | null, direction: NavDirection): string | null {
  if (keys.length === 0) return null;
  const idx = current ? keys.indexOf(current) : -1;
  if (idx === -1) return keys[0];
  return direction === "down" ? keys[Math.min(idx + 1, keys.length - 1)] : keys[Math.max(idx - 1, 0)];
}

const TEXT_STEP_PX = 48;

/// Scrolls the text of a detail while there is some left before the next action, so the arrows
/// read it instead of jumping over it. Returns false when the cursor should move.
export function scrollTextFirst(
  scroller: HTMLElement | null,
  next: HTMLElement | null,
  direction: NavDirection,
): boolean {
  if (!scroller) return false;
  const inText = next !== null && scroller.contains(next);
  if (direction === "down") {
    if (scroller.scrollTop + scroller.clientHeight >= scroller.scrollHeight - 1) return false;
    if (next && !(inText && next.getBoundingClientRect().top >= scroller.getBoundingClientRect().bottom)) return false;
  } else {
    if (scroller.scrollTop <= 0) return false;
    if (inText && next.getBoundingClientRect().bottom > scroller.getBoundingClientRect().top) return false;
  }
  scroller.scrollBy(0, direction === "down" ? TEXT_STEP_PX : -TEXT_STEP_PX);
  return true;
}
