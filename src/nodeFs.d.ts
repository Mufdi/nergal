// The project ships no @types/node; vitest source-pinning tests read files through this minimal surface.
declare module "node:fs" {
  export function readFileSync(path: string | URL, encoding: "utf8"): string;
}
