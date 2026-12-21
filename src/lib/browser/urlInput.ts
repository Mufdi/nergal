const PRIVATE_V4 = [
  /^127\./,
  /^10\./,
  /^192\.168\./,
  /^172\.(1[6-9]|2\d|3[01])\./,
];

function hostOf(input: string): string {
  const authority = input.split(/[/?#]/, 1)[0];
  if (authority.startsWith("[")) {
    const end = authority.indexOf("]");
    return end === -1 ? authority : authority.slice(0, end + 1);
  }
  return authority.replace(/:\d*$/, "");
}

function isLocalHost(host: string): boolean {
  const h = host.toLowerCase();
  return (
    h === "localhost" ||
    h.endsWith(".localhost") ||
    h === "[::1]" ||
    PRIVATE_V4.some((re) => re.test(h))
  );
}

export function normalizeUrlInput(raw: string): string {
  const trimmed = raw.trim();
  if (!trimmed) return trimmed;
  if (trimmed === "about:blank") return trimmed;
  if (/^https?:\/\//i.test(trimmed)) return trimmed;
  const portOnly = trimmed.replace(/^:/, "");
  if (/^\d{2,5}$/.test(portOnly)) return `http://localhost:${portOnly}`;
  return `${isLocalHost(hostOf(trimmed)) ? "http" : "https"}://${trimmed}`;
}
