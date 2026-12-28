import type { Atom } from "jotai";
import { appStore } from "@/stores/jotaiStore";
import { leaderPendingAtom } from "@/stores/leader";
import { commandPaletteOpenAtom, keymapCaptureActiveAtom } from "@/stores/shortcuts";
import { portsPopoverOpenAtom } from "@/stores/browser";
import { notificationHistoryOpenAtom } from "@/stores/notifications";
import { providerStatusOpenAtom } from "@/stores/statusFeed";

const BLOCK = "[data-markdown-view]";
const STOPS = 'a[href], a[role="link"], button[data-markdown-placeholder]';
const TEXT_FIELD = 'input, textarea, [contenteditable="true"], .cm-editor';

// These own their keys from a later listener while the focus stays on the link.
const outsidePopupAtoms: Atom<unknown>[] = [
  notificationHistoryOpenAtom,
  portsPopoverOpenAtom,
  providerStatusOpenAtom,
  commandPaletteOpenAtom,
];

let handledPress = false;

const isStop = (element: Element) => element.matches(STOPS) && element.closest(BLOCK) !== null;

// A focus fallback is focusable only to catch a lost focus, so it is not the view.
const homeOf = (block: Element) =>
  block.parentElement?.closest<HTMLElement>("[tabindex]:not([data-focus-fallback])") ?? null;

function stopsOf(blocks: Iterable<Element>): HTMLElement[] {
  return Array.from(blocks).flatMap((block) => Array.from(block.querySelectorAll<HTMLElement>(STOPS)));
}

function hasOpenPopup(target: Element): boolean {
  if (target.closest("[data-floating-popup]")) return true;
  let outer: Element | null = null;
  for (let el = target.closest("[tabindex]"); el; el = el.parentElement?.closest("[tabindex]") ?? null) outer = el;
  return !!outer?.querySelector("[data-floating-popup]");
}

function belongsElsewhere(event: KeyboardEvent, target: Element): boolean {
  return (
    event.ctrlKey ||
    event.altKey ||
    event.metaKey ||
    appStore.get(leaderPendingAtom) !== null ||
    appStore.get(keymapCaptureActiveAtom) ||
    !!target.closest(TEXT_FIELD) ||
    outsidePopupAtoms.some((popup) => !!appStore.get(popup)) ||
    document.querySelector('[data-slot="dialog-content"]') !== null ||
    hasOpenPopup(target)
  );
}

function claim(event: KeyboardEvent): void {
  event.preventDefault();
  event.stopImmediatePropagation();
}

function nextStops(target: Element, backwards: boolean): HTMLElement[] {
  const block = target.closest(BLOCK);
  if (block) {
    const home = homeOf(block);
    if (!home) return [];
    const stops = stopsOf(Array.from(home.querySelectorAll(BLOCK)).filter((other) => homeOf(other) === home));
    const side = backwards ? Node.DOCUMENT_POSITION_PRECEDING : Node.DOCUMENT_POSITION_FOLLOWING;
    const ahead = stops.filter((stop) => target.compareDocumentPosition(stop) & side);
    return backwards ? ahead.reverse() : ahead;
  }
  if (backwards || !target.hasAttribute("tabindex") || !target.closest("[data-focus-zone]")) return [];
  return stopsOf(target.querySelectorAll(BLOCK));
}

function moveFocus(event: KeyboardEvent, target: Element): void {
  for (const stop of nextStops(target, event.shiftKey)) {
    stop.focus();
    // A hidden element refuses the focus; claiming the key then would trap the user before it.
    if (document.activeElement !== stop) continue;
    claim(event);
    return;
  }
}

function activate(event: KeyboardEvent, stop: HTMLElement): void {
  handledPress = true;
  claim(event);
  stop.click();
  // Some views move the focus to their container on any click.
  const active = document.activeElement;
  if (active && active !== stop && active.contains(stop)) stop.focus({ preventScroll: true });
}

function returnToView(event: KeyboardEvent, target: Element): void {
  const block = target.closest(BLOCK);
  const home = block && homeOf(block);
  if (!home) return;
  claim(event);
  home.focus({ preventScroll: true });
}

function onKeyDown(event: KeyboardEvent): void {
  const target = event.target;
  if (!(target instanceof HTMLElement)) return;
  const enter = event.code === "Enter" || event.code === "NumpadEnter";
  if (enter) {
    // The first press may have moved the focus, so its repeats would reach whatever holds it now.
    if (event.repeat) {
      if (handledPress || isStop(target)) claim(event);
      return;
    }
    handledPress = false;
  } else if (event.code !== "Tab" && event.code !== "Escape") {
    return;
  }
  if (belongsElsewhere(event, target)) return;
  if (event.code === "Tab") moveFocus(event, target);
  else if (event.shiftKey) return;
  else if (!enter) returnToView(event, target);
  else if (isStop(target)) activate(event, target);
}

/// Install before React renders, so this listener runs before every view and dispatcher listener.
export function installMarkdownLinkKeys(): () => void {
  window.addEventListener("keydown", onKeyDown, true);
  return () => {
    window.removeEventListener("keydown", onKeyDown, true);
    handledPress = false;
  };
}
