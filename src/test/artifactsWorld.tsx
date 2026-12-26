import { act, fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { Provider } from "jotai";
import { ArtifactsPanel } from "@/components/artifacts/ArtifactsPanel";
import { appStore } from "@/stores/jotaiStore";
import { focusZoneAtom } from "@/stores/shortcuts";
import { activeSessionIdAtom, workspacesAtom, type Session } from "@/stores/workspace";
import { deferred, emitHook, sent, setArtifactsBackend, type ArtifactsBackend, type Entry } from "@/test/artifactsBackend";
import { settle } from "@/test/specTabsWorld";

export { deferred, sent, settle };

export function artifact(id: string, over: Partial<Entry> = {}): Entry {
  return {
    id,
    title: `Title ${id}`,
    version: "v1",
    published_at: "2026-12-01T10:00:00.000Z",
    url: `https://claude.ai/code/artifact/${id}`,
    has_page: true,
    ...over,
  };
}

export function session(id: string, agent_id: string): Session {
  return {
    id,
    name: id,
    workspace_id: "ws1",
    worktree_path: null,
    worktree_branch: null,
    merge_target: null,
    status: "idle",
    created_at: 0,
    updated_at: 0,
    agent_id,
  };
}

export function seedSession(id: string, agent_id = "claude-code") {
  appStore.set(workspacesAtom, [
    { id: "ws1", name: "ws", repo_path: "/repo", sessions: [session(id, agent_id)], created_at: 0, is_git: true },
  ]);
  appStore.set(activeSessionIdAtom, id);
}

export async function createArtifactsWorld(backend: ArtifactsBackend, agentId = "claude-code") {
  setArtifactsBackend(backend);
  seedSession("s1", agentId);
  appStore.set(focusZoneAtom, "panel");
  const user = userEvent.setup();
  const view = render(
    <Provider store={appStore}>
      <div data-focus-zone="panel" tabIndex={-1}>
        <ArtifactsPanel />
      </div>
    </Provider>,
  );
  await settle();

  const zone = view.container.querySelector<HTMLElement>("[data-focus-zone='panel']")!;
  const frame = () => view.container.querySelector("iframe");
  const selected = () => view.container.querySelector("[data-nav-selected='true']")?.textContent ?? "";
  const row = (title: string) => screen.getByText(title).closest<HTMLElement>("[data-nav-item]")!;

  async function keys(sequence: string) {
    if (!zone.contains(document.activeElement)) act(() => zone.focus());
    await user.keyboard(sequence);
    await settle();
  }

  async function hook(event_type: string, sessionId = "s1") {
    act(() => emitHook({ event_type, nergal_session_id: sessionId, session_id: "cc" }));
    await settle();
  }

  async function click(element: Element) {
    await user.click(element);
    await settle();
  }

  async function mouseLeaveFocusedFrame() {
    const element = frame()!;
    await user.hover(element);
    act(() => element.focus());
    fireEvent.focus(element);
    const held = document.activeElement === element;
    await user.unhover(element);
    await settle();
    return held;
  }

  return { view, zone, frame, selected, row, keys, hook, click, mouseLeaveFocusedFrame };
}
