export const FALLBACK_NOTICE = "Browser engine unavailable for this tab, using the basic view";
export const DOWNLOAD_NOTICE = "Downloads are not supported in the browser panel";
export const POLICY_DENIED_PREFIX = "policy_denied: ";

export function isPolicyDenied(err: unknown): boolean {
  return String(err instanceof Error ? err.message : err).startsWith(POLICY_DENIED_PREFIX);
}

export function policyDeniedNotice(err: unknown): string {
  const text = String(err instanceof Error ? err.message : err);
  const reason = text.startsWith(POLICY_DENIED_PREFIX) ? text.slice(POLICY_DENIED_PREFIX.length) : text;
  return `This address cannot be opened in the browser panel: ${reason}`;
}

export function interceptRejectionNotice(err: unknown): string {
  const text = String(err instanceof Error ? err.message : err);
  const at = text.lastIndexOf(": ");
  const codes = at >= 0 ? text.slice(at + 2) : text;
  return `Some shortcuts will not work while a page has focus: ${codes}`;
}

export function tabTooltip(tab: { title?: string; url: string }): string {
  const title = tab.title?.trim();
  return title ? title : tab.url;
}
