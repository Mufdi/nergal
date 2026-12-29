import { useEffect, useLayoutEffect, useRef, type RefObject } from "react";
import { useAtomValue, useSetAtom } from "jotai";
import type { TranslationPiece } from "@/lib/markdown/translation";
import { focusIfPanelZone } from "@/lib/panelFocus";
import {
  dropTranslationAtom,
  settleTranslationAtom,
  staleTranslationAtom,
  toggleTranslationAtom,
  translationEntriesAtom,
  translationKey,
  translationMemoryAtom,
} from "@/stores/markdownTranslation";

export const TOGGLE_TRANSLATION_EVENT = "nergal:toggle-translation";

interface Options {
  docId: string | null;
  /// Text of the last successful read; null while the view shows no rendered document.
  loaded: { docId: string; text: string } | null;
  /// The texts that `loaded.text` joins, for a document that is shown in parts.
  pieces?: TranslationPiece[];
  sessionId: string | null;
  /// False while another view of the same document answers the shortcut.
  listens?: boolean;
  /// The view's own annotation mode for this document.
  annotating?: boolean;
  /// Takes the focus when the controls go away while holding it.
  fallbackRef: RefObject<HTMLElement | null>;
}

function annotationToolbar(): Element | null {
  return document.querySelector("[data-annotation-toolbar]");
}

export function useTranslation({
  docId,
  loaded,
  pieces,
  sessionId,
  listens = true,
  annotating = false,
  fallbackRef,
}: Options) {
  const entries = useAtomValue(translationEntriesAtom);
  const memory = useAtomValue(translationMemoryAtom);
  const toggle = useSetAtom(toggleTranslationAtom);
  const settle = useSetAtom(settleTranslationAtom);
  const stale = useSetAtom(staleTranslationAtom);
  const drop = useSetAtom(dropTranslationAtom);
  const buttonRef = useRef<HTMLButtonElement>(null);
  const noticeRef = useRef<HTMLDivElement>(null);

  const text = loaded && loaded.docId === docId ? loaded.text : null;
  const doc = docId && sessionId ? { sessionId, docId } : null;
  const entry = doc ? entries[doc.sessionId]?.[doc.docId] : undefined;
  const current = entry && entry.phase !== "changed" && entry.content === text ? entry : undefined;
  const translation =
    current?.phase === "shown" ? memory.get(translationKey(current.language, current.content)) : undefined;

  useLayoutEffect(() => {
    if (!doc || text === null || !entry || entry.phase === "changed") return;
    if (entry.content !== text) stale(doc);
    else if (entry.phase === "shown" && !translation) drop(doc);
  });

  useEffect(() => {
    if (!doc || current?.phase !== "new") return;
    settle(doc, annotating || annotationToolbar() ? "ready" : "shown");
  });

  function press() {
    if (doc && text !== null) toggle(doc, text, pieces);
  }

  useEffect(() => {
    if (!listens || !doc || text === null) return;
    document.addEventListener(TOGGLE_TRANSLATION_EVENT, press);
    return () => document.removeEventListener(TOGGLE_TRANSLATION_EVENT, press);
  });

  // Read during render: the commit can remove the element that holds the focus.
  const focused = document.activeElement;
  const controlsHeld = !!focused && (buttonRef.current === focused || !!noticeRef.current?.contains(focused));
  const toolbarHeld = !!focused && !!annotationToolbar()?.contains(focused);

  useLayoutEffect(() => {
    if (toolbarHeld && translation) buttonRef.current?.focus();
    if (!controlsHeld) return;
    const active = document.activeElement;
    if (active && active !== document.body && active.isConnected) return;
    if (buttonRef.current) buttonRef.current.focus();
    else focusIfPanelZone(fallbackRef.current);
  });

  return {
    available: doc !== null && text !== null,
    entry,
    current,
    translation,
    press,
    cancel: () => doc && drop(doc),
    buttonRef,
    noticeRef,
  };
}

export type TranslationView = ReturnType<typeof useTranslation>;
