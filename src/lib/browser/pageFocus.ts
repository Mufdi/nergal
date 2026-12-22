export type PageFocusTiming = "now" | "pending";

/// A page that is already shown never produces a later state push, so the focus request has
/// to go out immediately; any other page gets it after its next show or open.
export function pageFocusTiming(
  record: { lastKey: string; busy: boolean } | undefined,
): PageFocusTiming {
  if (!record || record.busy) return "pending";
  return record.lastKey.startsWith("true|") ? "now" : "pending";
}
