import { KEY_TO_CODE, chordContinuation, formatKeyParts, isChord } from "@/lib/keymap";
import type { PanelButtonType } from "@/components/layout/topBarPanels";

export const FEATURE_GROUPS = ["Basics", "Panels", "Shipping", "Agents"] as const;
export type FeatureGroup = (typeof FEATURE_GROUPS)[number];

export type SetupSection = "mcp" | "agent-control" | "obsidian" | "clickup" | "linear";

export type TryTarget =
  | { kind: "palette" | "leader" | "shell-pane" | "quake" | "scratchpad" }
  | { kind: "settings"; section: SetupSection }
  /// `setup` is shown instead while the panel is hidden for lack of configuration.
  | { kind: "panel"; panel: PanelButtonType; setup?: SetupSection };

export interface FeatureItem {
  id: string;
  group: FeatureGroup;
  title: string;
  purpose: string;
  use?: string;
  shortcutId?: string;
  /// Gestures that reach the feature: shortcut ids, and `panel:<type>` for a top bar button.
  uses: string[];
  try: TryTarget;
}

function panelItem(
  item: Omit<FeatureItem, "uses" | "try" | "group"> & { shortcutId: string },
  panel: PanelButtonType,
  setup?: SetupSection,
): FeatureItem {
  return { ...item, group: "Panels", uses: [item.shortcutId, `panel:${panel}`], try: { kind: "panel", panel, setup } };
}

export const FREE_MODE_TEXT =
  "Free mode lets agents run commands that normally ask you first. Examples: write files, delete branches, merge pull requests, approve plans and change settings. Turning on agent control or free mode itself still asks.";

export const FEATURE_ITEMS: FeatureItem[] = [
  { id: "command-palette", group: "Basics", title: "Command palette", purpose: "Find and run any action.", use: "Open it and type part of a name.", shortcutId: "command-palette", uses: ["command-palette"], try: { kind: "palette" } },
  { id: "leader", group: "Basics", title: "Leader key", purpose: "Reach many features in two presses.", use: "Press it, wait to see the menu, then press the key of the action.", shortcutId: "leader", uses: ["leader"], try: { kind: "leader" } },
  { id: "worktree-sessions", group: "Basics", title: "Worktree sessions", purpose: "Run an agent on its own branch and folder.", use: "In Settings, MCP, expose the session directory and turn on agent-spawned worktree sessions. Then ask your agent for one, and approve the request if Nergal asks. You can also start one from a Linear issue.", uses: [], try: { kind: "settings", section: "mcp" } },
  { id: "split-panes", group: "Basics", title: "Split panes", purpose: "See sessions and shells side by side.", use: "Open the next tab in a new pane, or add a shell pane from the top bar.", shortcutId: "open-tab-in-pane", uses: ["open-tab-in-pane", "open-shell-pane"], try: { kind: "shell-pane" } },
  { id: "quake", group: "Basics", title: "Quake terminal", purpose: "A drop-down shell for quick commands.", use: "Show it, and press the shortcut again while it has the keyboard to hide it.", shortcutId: "toggle-quake", uses: ["toggle-quake"], try: { kind: "quake" } },
  { id: "scratchpad", group: "Basics", title: "Scratchpad", purpose: "Keep notes that are not part of the repository.", use: "Open it and type. Notes are saved as you write.", shortcutId: "toggle-scratchpad", uses: ["toggle-scratchpad"], try: { kind: "scratchpad" } },
  panelItem({ id: "plans", title: "Plans", purpose: "Read, annotate and approve the agent's plans.", use: "Open the panel and pick a plan.", shortcutId: "open-plan" }, "plan"),
  panelItem({ id: "files", title: "Files", purpose: "Browse and open the files of the session's project.", use: "Open the panel and type to search.", shortcutId: "open-files" }, "file"),
  panelItem({ id: "diff", title: "Diff", purpose: "Review the session's changes line by line.", use: "Open the panel and pick a modified file.", shortcutId: "open-diff" }, "diff"),
  panelItem({ id: "spec", title: "Spec", purpose: "Read OpenSpec changes and specs.", use: "Open the panel and pick one.", shortcutId: "open-spec" }, "spec"),
  panelItem({ id: "git", title: "Git", purpose: "Stage, commit, push and resolve conflicts.", use: "Open the panel and work through its tabs.", shortcutId: "open-git" }, "git"),
  panelItem({ id: "browser", title: "Browser", purpose: "Preview your app inside Nergal.", use: "Open a local address. An agent may drive the page when you allow it.", shortcutId: "open-browser" }, "browser"),
  { id: "artifacts", group: "Panels", title: "Artifacts", purpose: "Find the pages Claude published in this conversation.", use: "In a Claude Code session, open the panel, preview a page or open it in your browser.", uses: ["open-artifacts", "panel:artifacts"], try: { kind: "panel", panel: "artifacts" } },
  { ...panelItem({ id: "obsidian", title: "Obsidian", purpose: "Bring vault notes into a session, capture and search.", use: "Set the vault in Settings, Obsidian, then open the panel.", shortcutId: "open-obsidian-finder" }, "obsidiannote", "obsidian"), uses: ["open-obsidian-finder", "obsidian-quick-capture", "obsidian-vault-search", "panel:obsidiannote"] },
  panelItem({ id: "clickup", title: "ClickUp", purpose: "Work on ClickUp tasks from a session.", use: "Add your token in Settings, ClickUp, then open the panel.", shortcutId: "open-clickup" }, "clickup", "clickup"),
  panelItem({ id: "linear", title: "Linear", purpose: "Work on Linear issues from a session.", use: "Add your API key in Settings, Linear, then open the panel.", shortcutId: "open-linear" }, "linear", "linear"),
  panelItem({ id: "cross-session", title: "Cross-session", purpose: "Read the messages between your agents' sessions.", use: "In Settings, MCP, expose the session directory and turn on cross-session messaging. Then open the panel.", shortcutId: "open-crosssession" }, "crosssession", "mcp"),
  panelItem({ id: "agent-activity", title: "Agent activity", purpose: "See the commands agents ran through agent control.", use: "Open the panel; the newest call is first.", shortcutId: "open-agent-activity" }, "agentactivity", "agent-control"),
  { id: "ship", group: "Shipping", title: "Ship", purpose: "Commit, push and open a pull request in one step.", use: "Press the shortcut, or use the Ship button of the Git panel.", shortcutId: "ship-session", uses: ["ship-session"], try: { kind: "panel", panel: "git" } },
  { id: "agent-control", group: "Agents", title: "Agent control", purpose: "Let agents change Nergal: sessions, layout and settings.", use: "Turn it on in Settings, Agent control. Destructive calls ask you unless free mode is on.", uses: [], try: { kind: "settings", section: "agent-control" } },
  { id: "free-mode", group: "Agents", title: "Free mode", purpose: FREE_MODE_TEXT, use: "Turn it on in Settings, Agent control.", uses: [], try: { kind: "settings", section: "agent-control" } },
];

export interface Binding {
  keys: string;
  fallback: string;
}

const MODIFIERS = new Set(["ctrl", "shift", "alt"]);

function knownCombo(combo: string): boolean {
  const parts = combo.split("+");
  const key = parts.pop() ?? "";
  return Object.prototype.hasOwnProperty.call(KEY_TO_CODE, key) && parts.every((p) => MODIFIERS.has(p));
}

// An allowlist, because these keys end up in a terminal prompt and the app's key parser ignores
// unknown tokens: config text would otherwise travel along with a key that looks valid.
function plainCombo({ keys, fallback }: Binding): string | null {
  const combo = keys.toLowerCase();
  return combo === fallback.toLowerCase() || knownCombo(combo) ? combo : null;
}

/// The combos to press in order (two for a leader chord), or null when the binding is unbound.
export function shortcutCombos(binding: Binding, leader: Binding): string[] | null {
  const keys = binding.keys.toLowerCase();
  if (!isChord(keys)) {
    const combo = plainCombo(binding);
    return combo === null ? null : [combo];
  }
  const continuation = chordContinuation(keys) ?? "";
  const first = plainCombo(leader);
  if (first === null) return null;
  return keys === binding.fallback.toLowerCase() || knownCombo(continuation) ? [first, continuation] : null;
}

export function comboText(combos: string[]): string {
  return combos.map((c) => formatKeyParts(c).join("+")).join(" ");
}

export function teachingLine(path: string, shortcuts: string[], done: string[]): string {
  const line = `Read ${path} and follow it to teach me Nergal. My shortcuts: ${shortcuts.join("; ")}. Already done: ${done.join(", ") || "none"}.`;
  // A newline would be typed as Enter in a prompt without bracketed paste.
  // eslint-disable-next-line no-control-regex
  return line.replace(/[\u0000-\u001f\u007f-\u009f\u2028\u2029]/g, "");
}
