export interface PanelVerb {
  code: string;
  key: string;
  label: string;
  vaultOnly?: true;
}

const BASE_VERBS: readonly PanelVerb[] = [
  { code: "KeyT", key: "t", label: "tab" },
  { code: "KeyS", key: "s", label: "send" },
  { code: "KeyW", key: "w", label: "worktree" },
  { code: "KeyP", key: "p", label: "pin" },
  { code: "KeyB", key: "b", label: "bind" },
  { code: "KeyR", key: "r", label: "re-inject" },
  { code: "KeyC", key: "c", label: "close out" },
  { code: "KeyO", key: "o", label: "open in browser" },
];

export function panelVerbs(overrides: Record<string, Partial<PanelVerb>> = {}): readonly PanelVerb[] {
  return BASE_VERBS.map((verb) => ({ ...verb, ...overrides[verb.code] }));
}
