import type { HeldArtifact } from "@/stores/savedDocs";

interface Change {
  name: string;
  status: string;
  created: string;
  tabs?: string[];
  specs: { name: string; path: string }[];
}

const TAB_ORDER = ["proposal", "design", "plan", "specs", "tasks"];

const specName = (path: string) => path.split("/")[1] ?? path;

/// A listed change plus the artifacts that hold unsaved text, which stay reachable whatever the
/// list says. A change that the list lost counts as archived.
export function withHeld<T extends Change>(listed: T | null, name: string, paths: string[]): T | Change | null {
  if (paths.length === 0) return listed;
  const base: Change = listed ?? { name, status: "archived", created: "", tabs: [], specs: [] };
  const tabs = new Set(base.tabs);
  const specs = [...base.specs];
  for (const path of paths) {
    const isSpec = path.startsWith("specs/");
    tabs.add(isSpec ? "specs" : path.replace(/\.md$/, ""));
    if (isSpec && !specs.some((spec) => spec.path === path)) specs.push({ name: specName(path), path });
  }
  if (listed && tabs.size === (listed.tabs?.length ?? 0) && specs.length === listed.specs.length) return listed;
  const rank = (tab: string) => TAB_ORDER.indexOf(tab);
  return { ...base, tabs: [...tabs].sort((a, b) => rank(a) - rank(b)), specs };
}

export function heldPaths(held: HeldArtifact[], sessionId: string, changeName: string): string[] {
  return held.filter((h) => h.sessionId === sessionId && h.changeName === changeName).map((h) => h.artifactPath);
}
