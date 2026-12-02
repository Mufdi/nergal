export function hasOpenDialog(): boolean {
  if (typeof document === "undefined") return false;
  return document.querySelector('[data-slot="dialog-content"], [role="dialog"]') !== null;
}
