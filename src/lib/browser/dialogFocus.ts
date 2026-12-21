export interface DialogFocusDeps {
  activeWebviewTab: () => string | null;
  hold: (tabId: string) => Promise<boolean>;
  restore: (tabId: string) => unknown;
}

/// A dialog an agent raises comes with no key press, so nothing moved GTK focus off the page:
/// open takes it for the dialog, and close hands it back only when the page really had it.
export function createDialogFocus(deps: DialogFocusDeps): { open(): void; close(): void } {
  let held: Promise<string | null> | null = null;
  // The hold and the hand-back run on blocking threads that do not keep call order.
  let handingBack: Promise<unknown> = Promise.resolve();
  return {
    open() {
      if (held) return;
      const tab = deps.activeWebviewTab();
      held = tab
        ? handingBack.then(() => deps.hold(tab)).then(
            (hadFocus) => (hadFocus ? tab : null),
            () => null,
          )
        : Promise.resolve(null);
    },
    close() {
      const pending = held;
      held = null;
      if (!pending) return;
      handingBack = pending
        .then((tab) => (tab ? deps.restore(tab) : undefined))
        .catch(() => {});
    },
  };
}
