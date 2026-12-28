/// WebKit types at its last selection, not at the focused element, and it keeps the selection of an
/// editor when the last click was on something that cannot be selected, such as a button. Keys meant
/// for a dialog or the terminal would then also change the text. CodeMirror puts its selection back
/// when it gets the focus again.
export function installEditorSelectionGuard(): void {
  document.addEventListener("focusin", (event) => {
    const selection = document.getSelection();
    const anchor = selection?.anchorNode;
    const editor = (anchor instanceof Element ? anchor : anchor?.parentElement)?.closest(".cm-content");
    if (editor && !editor.contains(event.target as Node)) selection!.removeAllRanges();
  });
}
