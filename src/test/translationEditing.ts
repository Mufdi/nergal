import { EditorView } from "@codemirror/view";
import { act, fireEvent } from "@testing-library/react";
import { backend } from "./translationBackend";
import { settle, type World } from "./translationWorld";

const invoke = backend.invoke;

/// The translation backend has no write commands, which the editor needs.
export function acceptWrites(write: (cmd: string, content: string, args: Record<string, unknown>) => void): void {
  backend.invoke = async (cmd, args = {}) => {
    if (cmd !== "save_vault_note" && cmd !== "write_openspec_artifact") return invoke(cmd, args);
    write(cmd, args.content as string, args);
    return { status: "written" };
  };
}

/// Waits for the autosave first: text left unsaved is held, and the next test would get it.
export async function restoreBackend(): Promise<void> {
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 400));
  });
  backend.invoke = invoke;
}

export function editorOf(world: World) {
  const editButton = () => world.visible<HTMLButtonElement>("button[aria-label='Edit']")[0] ?? null;
  const view = () => {
    const element = world.visible(".cm-editor")[0];
    return element ? EditorView.findFromDOM(element) : null;
  };
  return {
    toggle: () => world.run(() => void fireEvent.click(editButton()!)),
    shown: () => view() !== null,
    async type(insert: string) {
      const target = view()!;
      await world.run(() =>
        target.dispatch({ changes: { from: target.state.doc.length, insert }, userEvent: "input.type" }),
      );
    },
  };
}

/// Longer than one poll of the open file.
export async function nextPoll(): Promise<void> {
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 2100));
  });
  await settle();
}
