import { act, cleanup, fireEvent, render } from "@testing-library/react";
import { Provider } from "jotai";
import { vi } from "vitest";
import { backend } from "./translationBackend";
import { RightPanel } from "@/components/layout/RightPanel";
import { useKeyboardShortcuts } from "@/hooks/useKeyboardShortcuts";
import { annotationModeAtom } from "@/stores/annotations";
import { appStore } from "@/stores/jotaiStore";
import { cancelLeaderPending } from "@/stores/leader";
import { obsidianConfigAtom } from "@/stores/obsidian";
import { defaultPlanState, planDocumentsAtom, planReviewStatusMapAtom, planStateMapAtom } from "@/stores/plan";
import { activeTabIdAtom, openTabAction, setTabSubTabAction, type Tab } from "@/stores/rightPanel";
import { focusZoneAtom } from "@/stores/shortcuts";
import { activeSessionIdAtom, workspacesAtom } from "@/stores/workspace";

vi.mock("@tauri-apps/api/core", async (importOriginal) => {
  const { backend: fake } = await import("./translationBackend");
  return {
    ...(await importOriginal<object>()),
    invoke: (cmd: string, args?: Record<string, unknown>) => fake.invoke(cmd, args),
  };
});
vi.mock("@tauri-apps/api/event", () => ({
  listen: () => Promise.resolve(() => {}),
  emit: () => Promise.resolve(),
}));
vi.mock("@tauri-apps/api/window", () => ({ getCurrentWindow: () => ({ setFullscreen: async () => {} }) }));
vi.mock("@tauri-apps/plugin-shell", () => ({ open: async () => {} }));

// Translations are kept in atoms, so each world needs a store of its own.
vi.mock("@/stores/jotaiStore", async () => {
  const { createStore } = await import("jotai");
  let current = createStore();
  return {
    appStore: {
      get: (...args: Parameters<typeof current.get>) => current.get(...args),
      set: (...args: Parameters<typeof current.set>) => current.set(...args),
      sub: (...args: Parameters<typeof current.sub>) => current.sub(...args),
    },
    resetAppStore: () => {
      current = createStore();
    },
  };
});

const dispatch = Document.prototype.dispatchEvent;

export const SESSION = "A";
export const PLAN_PATH = "/plans/plan.md";

export async function settle() {
  await act(async () => {
    for (let i = 0; i < 5; i += 1) await new Promise((r) => setTimeout(r, 0));
    await new Promise((r) => setTimeout(r, 30));
  });
}

function Shell() {
  useKeyboardShortcuts();
  return (
    <>
      <div data-focus-zone="terminal">
        <textarea aria-label="terminal input" />
      </div>
      <RightPanel collapsed={false} />
    </>
  );
}

function isHidden(el: HTMLElement): boolean {
  return (
    Boolean(el.hidden) ||
    el.classList.contains("hidden") ||
    el.classList.contains("invisible") ||
    el.style.display === "none" ||
    el.style.visibility === "hidden"
  );
}

export function isVisible(element: Element): boolean {
  for (let el = element as HTMLElement | null; el; el = el.parentElement) {
    if (isHidden(el)) return false;
  }
  return true;
}

export async function createWorld() {
  cancelLeaderPending();
  cleanup();
  const store = (await import("@/stores/jotaiStore")) as unknown as { resetAppStore: () => void };
  store.resetAppStore();
  backend.reset();
  // happy-dom fires `selectionchange` inside the call that moved the selection, which re-enters
  // CodeMirror mid-update.
  document.dispatchEvent = (event: Event) =>
    event.type === "selectionchange" ? true : dispatch.call(document, event);

  appStore.set(focusZoneAtom, "panel");
  appStore.set(workspacesAtom, [
    {
      id: "w1",
      name: "proj",
      repo_path: "/work/proj",
      sessions: [
        {
          id: SESSION,
          name: SESSION,
          workspace_id: "w1",
          worktree_path: null,
          worktree_branch: null,
          merge_target: null,
          status: "idle",
          created_at: 0,
          updated_at: 0,
        },
      ],
      created_at: 0,
      is_git: true,
    },
  ]);
  appStore.set(activeSessionIdAtom, SESSION);

  const { container } = render(
    <Provider store={appStore}>
      <Shell />
    </Provider>,
  );

  const panel = () => container.querySelector<HTMLElement>("[data-focus-zone='panel']")!;

  async function run(effect: () => void) {
    await act(async () => effect());
    await settle();
  }

  const openTab = (tab: Pick<Tab, "id" | "type" | "label" | "data">) => run(() => appStore.set(openTabAction, { tab }));

  const planState = (content: string, review: boolean) => ({
    ...defaultPlanState,
    content,
    original: content,
    path: PLAN_PATH,
    claudeSessionId: review ? "claude-1" : "",
    decisionPath: review ? "/decisions/1" : "",
  });

  async function openPlan(content: string, { review = false } = {}) {
    await run(() => {
      appStore.set(planDocumentsAtom, { [PLAN_PATH]: planState(content, review) });
      appStore.set(planStateMapAtom, { [SESSION]: planState(content, review) });
      if (review) appStore.set(planReviewStatusMapAtom, { [SESSION]: "pending_review" });
    });
    await openTab({ id: "plan-tab", type: "plan", label: "plan", data: { path: PLAN_PATH } });
  }

  const setPlan = (content: string) =>
    run(() =>
      appStore.set(planDocumentsAtom, (prev) => ({
        ...prev,
        [PLAN_PATH]: { ...prev[PLAN_PATH], content, original: content },
      })),
    );

  async function openSpec(change: string) {
    if (!backend.changes.includes(change)) backend.changes.push(change);
    await openTab({ id: `spec-${change}`, type: "spec", label: change, data: { changeName: change } });
  }

  async function openNote(path: string) {
    await openTab({ id: `note-${path}`, type: "obsidiannote", label: path, data: { path } });
  }

  async function openFile(path: string, text: string, mode: "source" | "preview") {
    backend.files.set(path, text);
    await openTab({ id: `file:${path}`, type: "file", label: path, data: { path, sessionId: SESSION } });
    await run(() => appStore.set(setTabSubTabAction, { tabId: `file:${path}`, subTab: mode }));
  }

  const activate = (tabId: string) => run(() => appStore.set(activeTabIdAtom, tabId));

  const enableWikilinks = () =>
    run(() =>
      appStore.set(obsidianConfigAtom, {
        vault_root: "/vault",
        vault_name: "vault",
        render_wikilinks: true,
      } as never),
    );

  /// Text of the rendered document blocks the user can see.
  const blocks = () =>
    Array.from(panel().querySelectorAll("p, h1, h2, h3, h4, h5, h6, li"))
      .filter(isVisible)
      .map((el) => el.textContent?.trim() ?? "");

  const visible = <T extends Element = HTMLElement>(selector: string) =>
    Array.from(panel().querySelectorAll<T>(selector)).filter(isVisible);

  const iconButton = (icon: string) =>
    visible<HTMLButtonElement>("button").find(
      (b) => b.querySelector(`svg.lucide-${icon}`) !== null && b.querySelector("button") === null,
    ) ?? null;

  const textButton = (name: string) =>
    visible<HTMLButtonElement>("button").find(
      (b) => b.textContent?.trim() === name && b.querySelector("button") === null,
    ) ?? null;

  const notices = () =>
    visible('[role="status"]')
      .map((el) => el.textContent?.trim() ?? "")
      .filter(Boolean)
      .join(" | ");

  async function click(element: HTMLElement | null, what: string) {
    if (!element) throw new Error(`not on screen: ${what}`);
    await run(() => void fireEvent.click(element));
  }

  const translateButton = () => iconButton("languages");
  const translate = () => click(translateButton(), "translate button");

  const keyDown = (init: KeyboardEventInit) =>
    run(() => void fireEvent.keyDown(document.activeElement ?? document.body, init));

  async function leaderJ() {
    await keyDown({ key: " ", code: "Space", ctrlKey: true });
    await keyDown({ key: "j", code: "KeyJ" });
  }

  const ctrlShiftH = () => keyDown({ key: "H", code: "KeyH", ctrlKey: true, shiftKey: true });

  const sent = (index: number) => {
    const request = backend.requests[index];
    if (!request) throw new Error(`no translation request ${index}; got ${backend.requests.length}`);
    return request;
  };

  /// Answers one request, mapping each sent passage through `answers`.
  const answer = (index: number, answers: Record<string, string> | ((passage: string) => string)) => {
    const request = sent(index);
    const map = typeof answers === "function" ? answers : (passage: string) => answers[passage] ?? null;
    return run(() => request.resolve(request.args.passages.map(map)));
  };

  const fail = (index: number, code: string, message = code) => {
    const request = sent(index);
    return run(() => request.reject({ code, message }));
  };

  const toolbar = () => document.querySelector<HTMLElement>("[data-annotation-toolbar]");

  /// Selects the first visible paragraph in annotation mode and types a comment in the toolbar.
  async function typeNote(text: string) {
    const node = visible("p")[0]?.firstChild;
    if (!node) throw new Error("no paragraph to annotate");
    await run(() => {
      const range = document.createRange();
      range.setStart(node, 0);
      range.setEnd(node, 3);
      window.getSelection()?.removeAllRanges();
      window.getSelection()?.addRange(range);
      fireEvent.mouseUp(node.parentElement as HTMLElement);
    });
    const actions = toolbar()?.querySelector<HTMLElement>("[tabindex='-1']");
    if (!actions) throw new Error("annotation toolbar did not open");
    await run(() => void fireEvent.keyDown(actions, { key: "1", code: "Digit1" }));
    const input = toolbar()!.querySelector<HTMLInputElement>("input, textarea")!;
    await run(() => {
      input.focus();
      fireEvent.change(input, { target: { value: text } });
    });
    return input;
  }

  return {
    panel,
    run,
    openPlan,
    setPlan,
    openSpec,
    openNote,
    openFile,
    activate,
    enableWikilinks,
    blocks,
    visible,
    iconButton,
    textButton,
    translateButton,
    translate,
    click,
    notices,
    keyDown,
    leaderJ,
    ctrlShiftH,
    sent,
    answer,
    fail,
    toolbar,
    typeNote,
    annotating: () => appStore.get(annotationModeAtom),
  };
}

export type World = Awaited<ReturnType<typeof createWorld>>;
