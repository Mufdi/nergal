import { atom } from "jotai";
import type { Config } from "@/lib/types";
import { DEFAULT_THEME_ID } from "@/lib/themes";

export const settingsOpenAtom = atom(false);

/// An agent opens Settings without the initial focus: the dialog holds the free-mode switch, so
/// a keystroke of the user typed meanwhile must not land on its controls.
export const settingsFocusOnOpenAtom = atom(true);

/// When set, the SettingsPanel jumps to this section on its next open and
/// clears the atom. Lets callers deep-link into a section (e.g. the update
/// toast's "Open About" button) instead of landing on the default.
export const settingsSectionRequestAtom = atom<string | null>(null);

export const consumeSettingsSectionRequestAtom = atom(null, (get, set): string | null => {
  const requested = get(settingsSectionRequestAtom);
  if (requested !== null) set(settingsSectionRequestAtom, null);
  return requested;
});

const DEFAULT_CONFIG: Config = {
  claude_binary: "claude",
  transcripts_directory: "",
  hook_socket_path: "",
  default_shell: "/bin/bash",
  theme_mode: DEFAULT_THEME_ID,
  preferred_editor: "",
  sidebar_dot_grid: false,
  panel_focus_pulse: false,
  panel_glow: false,
  toast_accent_border: true,
  pr_guide_auto: true,
  claude_keep_sessions_in_terminal: true,
  scratchpad_path: null,
  default_agent: null,
  agent_overrides: {},
  custom_themes: [],
  keymap_overrides: {},
  mcp_server_enabled: false,
  keyboard_ownership: "nergal",
  linear_hidden_states: [],
  linear_collapsed_groups: [],
  linear_show_completed: true,
  linear_show_vault: false,
  reading_mode_terminal: false,
  reading_mode_markdown: false,
  reading_mode_full_width_tables: true,
  terminal_font_size: 13,
  panel_text_scale: 100,
};

export const configAtom = atom<Config>(DEFAULT_CONFIG);

export const configBaselineAtom = atom<Config>(DEFAULT_CONFIG);
export const configRevAtom = atom<number | null>(null);

export const configLoadedAtom = atom(false);
