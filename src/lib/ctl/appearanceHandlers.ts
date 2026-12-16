import { invoke } from "@/lib/tauri";
import { THEMES, INTERFACE_FONTS, MARKDOWN_FONTS, TERMINAL_FONTS, forkBuiltinTheme } from "@/lib/themes";
import type { CustomTheme, CustomThemeFonts } from "@/lib/types";
import type { Config } from "@/lib/types";
import { configAtom, configBaselineAtom } from "@/stores/config";
import { appStore } from "@/stores/jotaiStore";
import { refuse } from "./refuse";
import type { CtlHandlers } from "./runRequest";

const HEX_COLOR = /^#[0-9a-fA-F]{6}$/;

const FONT_OPTIONS = {
  interface: INTERFACE_FONTS,
  terminal: TERMINAL_FONTS,
  markdown: MARKDOWN_FONTS,
} as const;

function customs(): CustomTheme[] {
  return appStore.get(configBaselineAtom).custom_themes ?? [];
}

function checkedPrimary(raw: unknown): string | undefined {
  if (raw === undefined) return undefined;
  if (typeof raw !== "string" || !HEX_COLOR.test(raw)) {
    throw refuse("invalid_args", `primary must be a #rrggbb color, got ${JSON.stringify(raw)}`);
  }
  return raw;
}

function checkedFonts(raw: unknown): Partial<CustomThemeFonts> {
  if (raw === undefined) return {};
  if (typeof raw !== "object" || raw === null) throw refuse("invalid_args", "fonts must be an object");
  const resolved: Partial<CustomThemeFonts> = {};
  for (const [slot, id] of Object.entries(raw)) {
    if (!Object.prototype.hasOwnProperty.call(FONT_OPTIONS, slot)) {
      throw refuse("invalid_args", `unknown font slot "${slot}"; use interface, terminal or markdown`);
    }
    const options = FONT_OPTIONS[slot as keyof typeof FONT_OPTIONS];
    const option = options.find((o) => o.id === id);
    if (!option) {
      throw refuse(
        "unknown_font",
        `unknown ${slot} font ${JSON.stringify(id)}; choose one of ${options.map((o) => o.id).join(", ")}`,
      );
    }
    resolved[slot as keyof CustomThemeFonts] = option.stack;
  }
  return resolved;
}

function requireCustom(id: unknown): CustomTheme {
  const found = customs().find((t) => t.id === id);
  if (!found) throw refuse("unknown_theme", `unknown custom theme ${String(id)}`);
  return found;
}

// Built from the saved baseline and applied to the draft per theme, so an unsaved
// Settings edit is neither persisted by an agent nor lost.
async function saveConfig(config: Partial<Config>, patchDraft: (draft: Config) => Partial<Config>): Promise<void> {
  await invoke("save_config", { config });
  appStore.set(configBaselineAtom, (prev) => ({ ...prev, ...config }));
  appStore.set(configAtom, (prev) => ({ ...prev, ...patchDraft(prev) }));
}

const draftThemes = (draft: Config): CustomTheme[] => draft.custom_themes ?? [];

export const appearanceHandlers: CtlHandlers = {
  "theme.custom-create": async (args) => {
    const baseId = String(args.base_id ?? "");
    if (!THEMES.some((t) => t.id === baseId)) {
      throw refuse("unknown_theme", `base_id must be a built-in theme, got "${baseId}"`);
    }
    const primary = checkedPrimary(args.primary);
    const fonts = checkedFonts(args.fonts);
    const existing = customs();
    const forked = forkBuiltinTheme(baseId, existing);
    const created: CustomTheme = {
      ...forked,
      label: typeof args.label === "string" && args.label.trim() !== "" ? args.label.trim() : forked.label,
      primary: primary ?? forked.primary,
      fonts: { ...forked.fonts, ...fonts },
    };
    await saveConfig({ custom_themes: [...existing, created] }, (draft) => ({
      custom_themes: [...draftThemes(draft), created],
    }));
    return created;
  },
  "theme.custom-update": async (args) => {
    const current = requireCustom(args.id);
    const primary = checkedPrimary(args.primary);
    const fonts = checkedFonts(args.fonts);
    const updated: CustomTheme = {
      ...current,
      label: typeof args.label === "string" && args.label.trim() !== "" ? args.label.trim() : current.label,
      primary: primary ?? current.primary,
      fonts: { ...current.fonts, ...fonts },
    };
    const replace = (list: CustomTheme[]) => list.map((t) => (t.id === current.id ? updated : t));
    await saveConfig({ custom_themes: replace(customs()) }, (draft) => ({ custom_themes: replace(draftThemes(draft)) }));
    return updated;
  },
  "theme.custom-delete": async (args) => {
    const target = requireCustom(args.id);
    const next = customs().filter((t) => t.id !== target.id);
    const wasActive = appStore.get(configBaselineAtom).theme_mode === target.id;
    await saveConfig(wasActive ? { custom_themes: next, theme_mode: target.base_id } : { custom_themes: next }, (draft) => ({
      custom_themes: draftThemes(draft).filter((t) => t.id !== target.id),
      ...(draft.theme_mode === target.id ? { theme_mode: target.base_id } : {}),
    }));
    return { deleted: target.id };
  },
};
