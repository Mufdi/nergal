// The value of one wheel notch in `wheelDelta*`. A touchpad sends smaller, uneven steps.
const NOTCH = 120;

/// In a list of blocks with their own horizontal bars, a bar that passes under the pointer would stop the page:
/// a wheel over it scrolls sideways.
export function keepWheelVertical(block: HTMLElement | null) {
  if (!block) return;
  const onWheel = (e: WheelEvent) => {
    if (e.shiftKey || e.ctrlKey) return;
    // WebKitGTK swaps the axes over a horizontal bar: a vertical notch arrives as `deltaX`.
    const swapped = e.deltaY === 0 && (e as WheelEvent & { wheelDeltaX?: number }).wheelDeltaX! % NOTCH === 0;
    const delta = swapped ? e.deltaX : e.deltaY;
    if (delta === 0) return;
    const barTop = block.getBoundingClientRect().top + block.clientTop + block.clientHeight;
    if (e.clientY < barTop) return;
    const page = block.closest<HTMLElement>("[data-scrollable]");
    if (!page) return;
    e.preventDefault();
    page.scrollTop += delta;
  };
  // React registers its wheel handlers as passive, and those cannot cancel the scroll.
  block.addEventListener("wheel", onWheel, { passive: false });
  return () => block.removeEventListener("wheel", onWheel);
}
