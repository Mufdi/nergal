import type { Pane } from "./paneLayout";

export function paneLabelText(pane: Pane, sessionName: string | null): string | null {
  if (pane.shellId) return "Shell";
  return sessionName;
}

const TITLE_CAP = 200;
const HIDDEN_CHARS = /[\u0000-\u001F\u007F-\u009F\u061C\u200E\u200F\u202A-\u202E\u2066-\u2069]/g;

export function programTitle(raw: string | null | undefined, sessionName: string | null): string | null {
  if (!raw) return null;
  const cleaned = raw.replace(HIDDEN_CHARS, "").trim();
  if (!cleaned) return null;
  const capped = Array.from(cleaned).slice(0, TITLE_CAP).join("").trim();
  if (!capped || capped === sessionName?.trim()) return null;
  return capped;
}

export function programNotificationTitle(sessionName: string | null | undefined, rawTitle: string | null | undefined): string {
  const name = sessionName?.trim() || "Terminal";
  const title = programTitle(rawTitle, name);
  return title ? `${name} · ${title}` : name;
}

export function paneLabelParts(
  pane: Pane,
  sessionName: string | null,
  rawTitle: string | null | undefined,
): { name: string | null; title: string | null } {
  const name = paneLabelText(pane, sessionName);
  if (pane.shellId) return { name, title: null };
  return { name, title: programTitle(rawTitle, sessionName) };
}
