/// WebKit turns a vertical wheel over a horizontal scrollbar into a sideways scroll. In a list of blocks with their
/// own bars, a bar that passes under the pointer would stop the page.
export function keepWheelVertical(block: HTMLElement | null) {
  if (!block) return;
  const onWheel = (e: WheelEvent) => {
    if (e.deltaY === 0 || Math.abs(e.deltaX) > Math.abs(e.deltaY) || e.shiftKey || e.ctrlKey) return;
    const barTop = block.getBoundingClientRect().top + block.clientTop + block.clientHeight;
    if (e.clientY < barTop) return;
    const page = block.closest<HTMLElement>("[data-scrollable]");
    if (!page) return;
    e.preventDefault();
    page.scrollTop += e.deltaY;
  };
  // React registers its wheel handlers as passive, and those cannot cancel the scroll.
  block.addEventListener("wheel", onWheel, { passive: false });
  return () => block.removeEventListener("wheel", onWheel);
}
