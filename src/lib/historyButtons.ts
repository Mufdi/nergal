/// A crash reload leaves a history entry, so the mouse Back button would load the interface
/// again and drop its state.
export function blockHistoryButtons(): void {
  window.addEventListener(
    "mouseup",
    (e) => {
      if (e.button === 3 || e.button === 4) e.preventDefault();
    },
    true,
  );
}
