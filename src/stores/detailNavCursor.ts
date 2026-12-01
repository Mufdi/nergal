export type NavDirection = "down" | "up";

export function nextNavKey(keys: string[], current: string | null, direction: NavDirection): string | null {
  if (keys.length === 0) return null;
  const idx = current ? keys.indexOf(current) : -1;
  if (idx === -1) return keys[0];
  return direction === "down" ? keys[Math.min(idx + 1, keys.length - 1)] : keys[Math.max(idx - 1, 0)];
}
