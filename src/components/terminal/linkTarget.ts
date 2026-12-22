import type { LinkMatch } from "./linkDetect";
import { parseAllowedUri } from "./linkUri";

// A detected `file://` text is only a link once the backend confirms the file, so it is handled
// as a path candidate; free shells have no session base to confirm against, so they detect URLs only.
export function normalizeDetected(match: LinkMatch, isFreeShell: boolean): LinkMatch | null {
  if (isFreeShell) return match.kind === "url" ? match : null;
  if (match.kind !== "fileuri") return match;
  const parsed = parseAllowedUri(match.text);
  return parsed.kind === "file" ? { ...match, kind: "path", text: parsed.path } : null;
}
