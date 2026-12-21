export interface DialogFocusDeps {
  activeWebviewTab: () => string | null;
  hold: (tabId: string) => Promise<boolean>;
  restore: (tabId: string) => void;
}

export function createDialogFocus(_deps: DialogFocusDeps): { open(): void; close(): void } {
  return {
    open() {},
    close() {},
  };
}
