import { atom } from "jotai";
import { appStore } from "./jotaiStore";
import { settingsFocusOnOpenAtom, settingsOpenAtom, settingsSectionRequestAtom } from "./config";
import { FEATURE_ITEMS } from "@/lib/onboarding/items";

// localStorage, not the config file: saving the config from here would also write the unsaved
// drafts of an open Settings dialog.
const STORAGE_KEY = "nergal:onboarding";

interface OnboardingProgress {
  done: string[];
  offered: boolean;
}

function load(): OnboardingProgress {
  try {
    const stored = JSON.parse(localStorage.getItem(STORAGE_KEY) ?? "{}") as Partial<OnboardingProgress> | null;
    const done = Array.isArray(stored?.done) ? stored.done : [];
    return {
      done: FEATURE_ITEMS.map((i) => i.id).filter((id) => done.includes(id)),
      offered: stored?.offered === true,
    };
  } catch {
    return { done: [], offered: false };
  }
}

export const onboardingProgressAtom = atom<OnboardingProgress>(load());

function update(patch: Partial<OnboardingProgress>): void {
  const next = { ...appStore.get(onboardingProgressAtom), ...patch };
  appStore.set(onboardingProgressAtom, next);
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(next));
  } catch (err) {
    console.warn("[onboarding] progress not saved", err);
  }
}

export function setFeatureDone(id: string, done: boolean): void {
  const current = appStore.get(onboardingProgressAtom).done;
  if (current.includes(id) === done) return;
  update({ done: done ? [...current, id] : current.filter((d) => d !== id) });
}

/// Call it only for a gesture of the user that reached the feature, never for an agent's action.
export function markFeatureUsed(use: string): void {
  for (const item of FEATURE_ITEMS) {
    if (item.uses.includes(use)) setFeatureDone(item.id, true);
  }
}

export function openGettingStarted(focus: boolean): void {
  appStore.set(settingsSectionRequestAtom, "getting-started");
  appStore.set(settingsFocusOnOpenAtom, focus);
  appStore.set(settingsOpenAtom, true);
}

export function offerOnboarding(): void {
  if (appStore.get(onboardingProgressAtom).offered) return;
  update({ offered: true });
  openGettingStarted(true);
}
