export function normalizeUrlInput(raw: string): string {
  const trimmed = raw.trim();
  if (!trimmed) return trimmed;
  if (trimmed === "about:blank") return trimmed;
  if (/^https?:\/\//i.test(trimmed)) return trimmed;
  const portOnly = trimmed.replace(/^:/, "");
  if (/^\d{2,5}$/.test(portOnly)) return `http://localhost:${portOnly}`;
  return `http://${trimmed}`;
}
