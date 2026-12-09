import { LINEAR_VERBS } from "@/lib/linearVerbs";
import type { SidebarRowHint } from "@/lib/sidebarHints";

export function linearHints(opts?: { showVault?: boolean }): SidebarRowHint[] {
  const hints: SidebarRowHint[] = [
    { keys: ["arrowup", "arrowdown"], label: "move" },
    { keys: ["enter"], label: "open" },
    ...LINEAR_VERBS.filter((v) => !v.vaultOnly).map((v) => ({ keys: [v.key], label: v.label })),
    { keys: ["v"], label: "vault" },
  ];
  if (opts?.showVault) {
    const vaultVerb = LINEAR_VERBS.find((v) => v.vaultOnly);
    if (vaultVerb) hints.push({ keys: [vaultVerb.key], label: vaultVerb.label });
  }
  return hints;
}
