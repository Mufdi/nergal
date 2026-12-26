// Written from the atom, not from a React effect: CodeMirror measures from the same
// notification, ahead of any render.
import { appStore } from "@/stores/jotaiStore";
import { panelTextScaleAtom } from "@/stores/textSizeAtoms";

function write() {
  document.documentElement.style.setProperty("--panel-text-scale", String(appStore.get(panelTextScaleAtom) / 100));
}

if (typeof document !== "undefined") {
  write();
  appStore.sub(panelTextScaleAtom, write);
}
