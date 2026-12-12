export type AllowedUri =
  | { kind: "web"; uri: string }
  | { kind: "file"; path: string }
  | { kind: "blocked"; scheme: string };

const WEB_PROTOCOLS = new Set(["http:", "https:", "mailto:"]);

export function parseAllowedUri(uri: string): AllowedUri {
  let url: URL;
  try {
    url = new URL(uri);
  } catch {
    return { kind: "blocked", scheme: "" };
  }
  const scheme = url.protocol.slice(0, -1).toLowerCase();
  if (WEB_PROTOCOLS.has(url.protocol)) return { kind: "web", uri: url.href };
  if (url.protocol === "file:") {
    if (url.hostname !== "" && url.hostname !== "localhost") return { kind: "blocked", scheme };
    try {
      return { kind: "file", path: decodeURIComponent(url.pathname) };
    } catch {
      return { kind: "blocked", scheme };
    }
  }
  return { kind: "blocked", scheme };
}
