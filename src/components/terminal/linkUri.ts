export type AllowedUri =
  | { kind: "web"; uri: string }
  | { kind: "file"; path: string }
  | { kind: "blocked"; scheme: string };

export function parseAllowedUri(_uri: string): AllowedUri {
  return { kind: "blocked", scheme: "" };
}
