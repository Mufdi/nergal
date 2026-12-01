export type VaultDetailMode = "view" | "edit";
export type VaultDetailKeyAction = "enter-edit" | "leave-edit" | "close" | "save" | "none";

export interface VaultDetailKeyInput {
  code: string;
  mods: { ctrl: boolean; alt: boolean; meta: boolean; shift: boolean };
  targetInCard: boolean;
  targetInField: boolean;
  mode: VaultDetailMode;
  editable: boolean;
  saving: boolean;
}

export function resolveVaultDetailKey(input: VaultDetailKeyInput): VaultDetailKeyAction {
  const { code, mods, targetInCard, targetInField, mode, editable, saving } = input;
  if (!targetInCard) return "none";
  const bare = !mods.ctrl && !mods.alt && !mods.meta && !mods.shift;
  if (code === "Escape" && !mods.ctrl && !mods.alt && !mods.meta) {
    return mode === "edit" ? "leave-edit" : "close";
  }
  if (code === "KeyS" && (mods.ctrl || mods.meta) && !mods.alt && !mods.shift) {
    return mode === "edit" && !saving ? "save" : "none";
  }
  if (code === "KeyM" && bare && editable && mode === "view" && !targetInField) {
    return "enter-edit";
  }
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
