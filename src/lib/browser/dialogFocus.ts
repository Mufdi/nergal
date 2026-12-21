export interface DialogFocusDeps {
  activeWebviewTab: () => string | null;
  hold: (tabId: string) => Promise<boolean>;
  restore: (tabId: string) => void;
}

/// A dialog an agent raises comes with no key press, so nothing moved GTK focus off the page:
/// open takes it for the dialog, and close hands it back only when the page really had it.
export function createDialogFocus(deps: DialogFocusDeps): { open(): void; close(): void } {
  let held: Promise<string | null> | null = null;
  return {
    open() {
      if (held) return;
      const tab = deps.activeWebviewTab();
      held = tab
        ? deps.hold(tab).then(
            (hadFocus) => (hadFocus ? tab : null),
            () => null,
          )
        : Promise.resolve(null);
    },
    close() {
      const pending = held;
      held = null;
      void pending?.then((tab) => {
        if (tab) deps.restore(tab);
      });
    },
  };
}
