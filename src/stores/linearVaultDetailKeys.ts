export type VaultDetailMode = "view" | "edit";
export type VaultDetailKeyAction = "enter-edit" | "leave-edit" | "close" | "save" | "open-tab" | "open-in-obsidian" | "none";

export interface VaultDetailKeyInput {
  code: string;
  mods: { ctrl: boolean; alt: boolean; meta: boolean; shift: boolean };
  targetInCard: boolean;
  targetInField: boolean;
  targetInNestedPopup?: boolean;
  mode: VaultDetailMode;
  editable: boolean;
  saving: boolean;
  inTab?: boolean;
}

export function resolveVaultDetailKey(input: VaultDetailKeyInput): VaultDetailKeyAction {
  const { code, mods, targetInCard, targetInField, targetInNestedPopup, mode, editable, saving, inTab } = input;
  if (!targetInCard) return "none";
  const bare = !mods.ctrl && !mods.alt && !mods.meta && !mods.shift;
  if (code === "Escape" && !mods.ctrl && !mods.alt && !mods.meta) {
    if (targetInNestedPopup) return "none";
    return mode === "edit" ? "leave-edit" : "close";
  }
  if (code === "KeyS" && (mods.ctrl || mods.meta) && !mods.alt && !mods.shift) {
    return mode === "edit" && !saving ? "save" : "none";
  }
  if (code === "KeyM" && bare && editable && mode === "view" && !targetInField) {
    return "enter-edit";
  }
  if (code === "KeyT" && bare && !inTab && mode === "view" && !targetInField) return "open-tab";
  if (code === "KeyO" && bare && mode === "view" && !targetInField) return "open-in-obsidian";
  return "none";
}

/// Esc must never close the card while editing.
export function vaultDetailOnClose(mode: VaultDetailMode): "leave-edit" | "close" {
  return mode === "edit" ? "leave-edit" : "close";
}

export function vaultSaveErrorMessage(err: unknown): string {
  if (typeof err === "string" && err) return err;
  if (err instanceof Error && err.message) return err.message;
  return "Could not save the note.";
}

export function vaultDetailAfterLinearDetail<T>(current: T | null, linearDetailId: string | null): T | null {
  return linearDetailId !== null ? null : current;
}

/// The global save-file shortcut would write another tab's file while the
/// card's own editor holds unsaved text.
export function vaultDetailOwnsSave(input: { vaultDetailOpen: boolean; mode: VaultDetailMode }): boolean {
  return input.vaultDetailOpen && input.mode === "edit";
}

export function isNestedPopupTarget(target: { closest: (selector: string) => unknown } | null): boolean {
  return !!target?.closest(".cm-panels, [data-floating-popup]");
}

export type VaultNavAction = "open-tab" | "open-in-obsidian" | "enter-edit" | "none";

export function vaultNavAction(
  key: string,
  ctx: { editable: boolean; inTab: boolean },
): VaultNavAction {
  if (key === "open-tab") return ctx.inTab ? "none" : "open-tab";
  if (key === "obsidian") return "open-in-obsidian";
  if (key === "edit") return ctx.editable ? "enter-edit" : "none";
  return "none";
}
