import { ViewPlugin } from "@codemirror/view";
import { appStore } from "@/stores/jotaiStore";
import { panelTextScaleAtom } from "@/stores/textSizeAtoms";
// Subscribes first, so the variable is written before the measure below is requested.
import "@/stores/textScaleVariable";

/// The font size comes from a CSS variable, so CodeMirror cannot tell that its line heights moved.
export const remeasureOnTextScale = ViewPlugin.define((view) => {
  const unsubscribe = appStore.sub(panelTextScaleAtom, () => view.requestMeasure());
  return { destroy: unsubscribe };
});
