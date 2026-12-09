import { CLICKUP_VERBS } from "@/lib/clickupVerbs";
import type { SidebarRowHint } from "@/lib/sidebarHints";

export function clickupHints(): SidebarRowHint[] {
  return [
    { keys: ["arrowup", "arrowdown"], label: "move" },
    { keys: ["enter"], label: "open" },
    ...CLICKUP_VERBS.map((v) => ({ keys: [v.key], label: v.label })),
  ];
}
