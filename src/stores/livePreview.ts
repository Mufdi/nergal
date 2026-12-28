import { atom } from "jotai";
import { appStore } from "./jotaiStore";

// localStorage, not the config file: saving the config from here would also write the unsaved
// drafts of an open Settings dialog.
const STORAGE_KEY = "nergal:live-preview";

function load(): boolean {
  try {
    return localStorage.getItem(STORAGE_KEY) !== "off";
  } catch {
    return true;
  }
}

const stored = atom(load());

export const livePreviewAtom = atom(
  (get) => get(stored),
  (_get, set, live: boolean) => {
    set(stored, live);
    try {
      localStorage.setItem(STORAGE_KEY, live ? "on" : "off");
    } catch (err) {
      console.warn("[live-preview] mode not saved", err);
    }
  },
);

export function toggleLivePreview(): void {
  appStore.set(livePreviewAtom, !appStore.get(livePreviewAtom));
}
