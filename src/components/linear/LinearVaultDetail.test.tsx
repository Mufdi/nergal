// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { Provider, createStore } from "jotai";
import { EditorView } from "@codemirror/view";

const invoke = vi.hoisted(() => vi.fn());
vi.mock("@/lib/tauri", () => ({ invoke, listen: vi.fn(), subscribe: vi.fn(() => () => {}) }));

import { linearDetailIssueIdAtom, linearVaultDetailAtom } from "@/stores/linear";
import { LinearVaultDetail } from "./LinearVaultDetail";
import { FRI_469_NOTE, installDomShims } from "./vaultTestSupport";

const OPEN = { workspaceId: "w1", projectDir: "Nergal", id: "FRI-469" };
const CHANGED = "The note changed on disk. Reopen it to edit.";

let note = { ...FRI_469_NOTE };

function setupInvoke(write: () => Promise<unknown> = () => Promise.resolve(undefined)) {
  invoke.mockImplementation((cmd: string) => {
    if (cmd === "linear_vault_read_note") return Promise.resolve(note);
    if (cmd === "linear_vault_write_body") return write();
    if (cmd === "linear_vault_list_issues")
      return Promise.resolve({ vaultConfigured: true, workspaceId: "w1", issues: [] });
    return Promise.resolve(null);
  });
}

function callsOf(cmd: string) {
  return invoke.mock.calls.filter((c) => c[0] === cmd);
}

async function mountOpen() {
  const store = createStore();
  store.set(linearVaultDetailAtom, OPEN);
  render(
    <Provider store={store}>
      <LinearVaultDetail />
    </Provider>,
  );
  await screen.findByText("Skills browser integrado");
  return store;
}

function card(): HTMLElement {
  const wrapper = document.querySelector<HTMLElement>("[data-floating-panel-id]");
  if (!wrapper) throw new Error("vault detail card is not mounted");
  return wrapper.firstElementChild as HTMLElement;
}

const editor = () => document.querySelector<HTMLElement>(".cm-editor");
const pressM = (el: Element) => fireEvent.keyDown(el, { key: "m", code: "KeyM" });

async function enterEditMode() {
  pressM(card());
  await waitFor(() => expect(editor()).not.toBeNull());
  const view = EditorView.findFromDOM(editor() as HTMLElement);
  if (!view) throw new Error("no editor view");
  view.focus();
  return view;
}

function ctrlS(target: Element) {
  fireEvent.keyDown(target, { key: "s", code: "KeyS", ctrlKey: true });
}

describe("LinearVaultDetail", () => {
  beforeEach(() => {
    installDomShims();
    invoke.mockReset();
    note = { ...FRI_469_NOTE };
    setupInvoke();
  });
  afterEach(() => cleanup());

  it("reads the note from disk when it opens and shows its properties", async () => {
    await mountOpen();
    expect(callsOf("linear_vault_read_note")[0][1]).toEqual({
      workspaceId: "w1",
      projectDir: "Nergal",
      id: "FRI-469",
    });
    expect(screen.getByText("Original body.")).toBeTruthy();
    expect(screen.getByText("Backlog")).toBeTruthy();
    expect(screen.getByText("Feature")).toBeTruthy();
  });

  it("M enters edit mode for an editable note and focuses the editor", async () => {
    await mountOpen();
    await enterEditMode();
    expect(editor()?.contains(document.activeElement)).toBe(true);
  });

  it.each([
    ["a closed note", { linearStatus: "Shipped", linearStatusType: "completed", editable: false }],
    ["a promoted note", { promotedTo: "[[FRI-640]]", editable: false }],
  ])("M does nothing for %s", async (_label, over) => {
    note = { ...FRI_469_NOTE, ...over };
    await mountOpen();
    pressM(card());
    expect(editor()).toBeNull();
  });

  it("S and T do nothing in the vault detail", async () => {
    await mountOpen();
    const before = invoke.mock.calls.length;
    fireEvent.keyDown(card(), { key: "s", code: "KeyS" });
    fireEvent.keyDown(card(), { key: "t", code: "KeyT" });
    expect(invoke.mock.calls.length).toBe(before);
  });

  it("Esc with focus in the editor leaves edit mode and keeps the detail open", async () => {
    const store = await mountOpen();
    const view = await enterEditMode();
    view.dispatch({ changes: { from: 0, to: view.state.doc.length, insert: "unsaved text" } });
    fireEvent.keyDown(view.contentDOM, { key: "Escape", code: "Escape" });
    await waitFor(() => expect(editor()).toBeNull());
    expect(store.get(linearVaultDetailAtom)).toEqual(OPEN);
    expect(screen.getByText("Original body.")).toBeTruthy();
    expect(callsOf("linear_vault_write_body")).toHaveLength(0);
  });

  it("Esc with focus on the card header leaves edit mode and keeps the detail open", async () => {
    const store = await mountOpen();
    await enterEditMode();
    card().focus();
    expect(editor()?.contains(document.activeElement)).toBe(false);
    fireEvent.keyDown(card(), { key: "Escape", code: "Escape" });
    await waitFor(() => expect(editor()).toBeNull());
    expect(store.get(linearVaultDetailAtom)).toEqual(OPEN);
    expect(document.querySelector("[data-floating-panel-id]")).not.toBeNull();
  });

  it("Esc and M with focus outside the card are not consumed", async () => {
    const store = await mountOpen();
    const terminal = document.createElement("div");
    terminal.tabIndex = 0;
    document.body.appendChild(terminal);
    terminal.focus();

    await enterEditMode();
    terminal.focus();
    const escNotPrevented = fireEvent.keyDown(terminal, { key: "Escape", code: "Escape" });
    expect(escNotPrevented).toBe(true);
    expect(editor()).not.toBeNull();
    expect(store.get(linearVaultDetailAtom)).toEqual(OPEN);

    fireEvent.keyDown(editor() as HTMLElement, { key: "Escape", code: "Escape" });
    await waitFor(() => expect(editor()).toBeNull());
    const mNotPrevented = pressM(terminal);
    expect(mNotPrevented).toBe(true);
    expect(editor()).toBeNull();
    terminal.remove();
  });

  it("saves through linear_vault_write_body with the loaded hash, then reloads the note", async () => {
    await mountOpen();
    const view = await enterEditMode();
    view.dispatch({ changes: { from: 0, to: view.state.doc.length, insert: "New scope" } });
    const readsBefore = callsOf("linear_vault_read_note").length;
    ctrlS(view.contentDOM);
    await waitFor(() => expect(callsOf("linear_vault_write_body")).toHaveLength(1));
    expect(callsOf("linear_vault_write_body")[0][1]).toEqual({
      workspaceId: "w1",
      projectDir: "Nergal",
      id: "FRI-469",
      body: "New scope",
      expectedHash: "hash-1",
    });
    await waitFor(() =>
      expect(callsOf("linear_vault_read_note").length).toBeGreaterThan(readsBefore),
    );
    await waitFor(() => expect(callsOf("linear_vault_list_issues").length).toBeGreaterThan(0));
  });

  it("a second Ctrl+S during a pending save does nothing", async () => {
    let release!: () => void;
    setupInvoke(() => new Promise((resolve) => (release = () => resolve(undefined))));
    await mountOpen();
    const view = await enterEditMode();
    ctrlS(view.contentDOM);
    await waitFor(() => expect(callsOf("linear_vault_write_body")).toHaveLength(1));
    ctrlS(view.contentDOM);
    ctrlS(view.contentDOM);
    expect(callsOf("linear_vault_write_body")).toHaveLength(1);
    await act(async () => release());
  });

  it("a refused save shows the changed-on-disk notice", async () => {
    setupInvoke(() => Promise.reject(CHANGED));
    await mountOpen();
    const view = await enterEditMode();
    ctrlS(view.contentDOM);
    expect(await screen.findByText(CHANGED)).toBeTruthy();
  });

  it("setting the Linear detail atom closes the vault detail", async () => {
    const store = await mountOpen();
    act(() => store.set(linearDetailIssueIdAtom, "2cec522a-f486-4f16-83ac-88697a064270"));
    await waitFor(() => expect(store.get(linearVaultDetailAtom)).toBeNull());
  });
});
