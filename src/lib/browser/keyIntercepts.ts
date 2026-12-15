import { eventToKeys, parseKeys, type ParsedShortcut } from "@/lib/keymap";

export type InterceptKind = "overlay" | "move" | "action";

export interface InterceptChord {
  ctrl: boolean;
  shift: boolean;
  alt: boolean;
  meta?: boolean;
  code: string;
  kind: InterceptKind;
  key?: string;
}

export interface InterceptSource {
  id: string;
  keys: string;
}

export type BrowserChildKeyAction =
  | "NewTab"
  | "CloseTab"
  | "NextTab"
  | "PrevTab"
  | "Reload"
  | "HardReload"
  | "ToggleMode"
  | "replay";

const BROWSER_CHORDS: Array<{ keys: string; action: Exclude<BrowserChildKeyAction, "replay"> }> = [
  { keys: "ctrl+t", action: "NewTab" },
  { keys: "ctrl+w", action: "CloseTab" },
  { keys: "ctrl+tab", action: "NextTab" },
  { keys: "ctrl+shift+tab", action: "PrevTab" },
  { keys: "f5", action: "Reload" },
  { keys: "ctrl+r", action: "Reload" },
  { keys: "ctrl+shift+r", action: "HardReload" },
  { keys: "ctrl+shift+0", action: "ToggleMode" },
];

const MOVE_IDS = new Set([
  "browser-focus-url",
  "focus-left",
  "focus-right",
  "focus-terminal",
  "focus-panel",
]);

// `parseKeys` cannot express the `}` glyph, so the two shortcuts bound to it map to the
// physical key that types it.
const BRACKET_DEFAULTS: Record<string, ParsedShortcut> = {
  "toggle-quake": { ctrl: true, shift: true, alt: false, code: "BracketRight" },
  "open-shell-pane": { ctrl: false, shift: true, alt: true, code: "BracketRight" },
};

// The xkb latam layout types `}` on the Backslash key WITHOUT Shift, and the Rust key filter
// matches modifiers exactly, so the alias must not carry Shift. It is keyed to the glyph so
// the same physical key keeps typing `\` for pages on the US layout.
const LATAM_BRACKET_ALIASES: Record<string, ParsedShortcut> = {
  "toggle-quake": { ctrl: true, shift: false, alt: false, code: "Backslash" },
  "open-shell-pane": { ctrl: false, shift: false, alt: true, code: "Backslash" },
};
const LATAM_ALIAS_KEY = "}";

function kindFor(id: string, parsed: ParsedShortcut): InterceptKind | null {
  if (id === "leader" || id === "command-palette") return "overlay";
  if (MOVE_IDS.has(id) || id in BRACKET_DEFAULTS) return "move";
  if (/^session-[1-9]$/.test(id) || id === "next-tab" || id === "prev-tab") return "action";
  if (parsed.ctrl && parsed.shift && !parsed.alt) return "overlay";
  return null;
}

export function buildIntercepts(
  registry: InterceptSource[],
  overrides: Record<string, string>,
): InterceptChord[] {
  const chords = new Map<string, InterceptChord>();
  const add = (parsed: ParsedShortcut, kind: InterceptKind, glyph?: string) => {
    const key = `${parsed.ctrl}|${parsed.shift}|${parsed.alt}|${parsed.code}|${glyph ?? ""}`;
    if (chords.has(key)) return;
    chords.set(key, {
      ctrl: parsed.ctrl,
      shift: parsed.shift,
      alt: parsed.alt,
      code: parsed.code,
      kind,
      ...(glyph ? { key: glyph } : {}),
    });
  };

  for (const browser of BROWSER_CHORDS) {
    const parsed = parseKeys(browser.keys);
    if (parsed) add(parsed, "action");
  }

  const seen = new Set<string>();
  for (const entry of registry) {
    seen.add(entry.id);
    const keys = overrides[entry.id] ?? entry.keys;
    const parsed = parseKeys(keys) ?? (overrides[entry.id] ? null : BRACKET_DEFAULTS[entry.id] ?? null);
    if (!parsed) continue;
    const kind = kindFor(entry.id, parsed);
    if (kind) add(parsed, kind);
    const alias = LATAM_BRACKET_ALIASES[entry.id];
    if (alias && !overrides[entry.id]) add(alias, "move", LATAM_ALIAS_KEY);
  }

  for (const [id, parsed] of Object.entries(BRACKET_DEFAULTS)) {
    if (seen.has(id) || overrides[id]) continue;
    add(parsed, "move");
    const alias = LATAM_BRACKET_ALIASES[id];
    if (alias) add(alias, "move", LATAM_ALIAS_KEY);
  }
  return [...chords.values()];
}

const BROWSER_ACTIONS = new Map(BROWSER_CHORDS.map((c) => [c.keys, c.action]));

export function browserChildKeyAction(keys: string): BrowserChildKeyAction {
  return BROWSER_ACTIONS.get(keys.toLowerCase()) ?? "replay";
}

export interface ChildKeyPayload {
  code: string;
  key: string;
  ctrl: boolean;
  shift: boolean;
  alt: boolean;
  meta: boolean;
}

export function chordKeys(payload: ChildKeyPayload): string | null {
  return eventToKeys({
    key: payload.key,
    code: payload.code,
    ctrlKey: payload.ctrl,
    shiftKey: payload.shift,
    altKey: payload.alt,
  } as KeyboardEvent);
}

export function replayTarget(): EventTarget {
  return document.body;
}
