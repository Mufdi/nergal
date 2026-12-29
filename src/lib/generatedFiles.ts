const LOCK_FILES = new Set([
  ".terraform.lock.hcl",
  "Cargo.lock",
  "Gemfile.lock",
  "Package.resolved",
  "Pipfile.lock",
  "Podfile.lock",
  "bun.lock",
  "bun.lockb",
  "composer.lock",
  "deno.lock",
  "flake.lock",
  "go.sum",
  "go.work.sum",
  "gradle.lockfile",
  "mix.lock",
  "npm-shrinkwrap.json",
  "package-lock.json",
  "packages.lock.json",
  "pdm.lock",
  "pnpm-lock.yaml",
  "poetry.lock",
  "pubspec.lock",
  "uv.lock",
  "yarn.lock",
]);

const GENERATED_NAME = /\.min\.(?:js|css)$|\.(?:map|snap)$|\.generated\.[^.]|\.pb\.go$|_pb2\.py$|\.g\.dart$/;

const GENERATED_FOLDERS = new Set([
  "__generated__",
  "__snapshots__",
  "dist",
  "generated",
  "node_modules",
  "vendor",
]);

export function isGeneratedFile(path: string): boolean {
  const folders = path.split("/");
  const name = folders.pop() ?? "";
  return LOCK_FILES.has(name) || GENERATED_NAME.test(name) || folders.some((folder) => GENERATED_FOLDERS.has(folder));
}
