let pressedByMouse: Element | null = null;

if (typeof document !== "undefined") {
  document.addEventListener(
    "mousedown",
    (e) => {
      pressedByMouse = e.target instanceof Element ? e.target.closest("button") : null;
    },
    true,
  );
  document.addEventListener(
    "focusin",
    (e) => {
      if (e.target !== pressedByMouse) pressedByMouse = null;
    },
    true,
  );
}

/// Whether the keyboard put the focus on a button, which then owns Space. WebKitGTK also reports
/// `:focus-visible` on a button that the mouse left focused, once a key is pressed.
export function isButtonByKeyboard(target: Element | null): boolean {
  return !!target?.matches("button:focus-visible") && target !== pressedByMouse;
}
