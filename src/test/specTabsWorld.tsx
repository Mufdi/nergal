import { act, render, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { createStore, Provider } from "jotai";
import { RightPanel } from "@/components/layout/RightPanel";
import { SpecListView } from "@/components/panel/SpecListView";
import { bodyOf, setBackend, type SpecBackend, type SpecChange } from "@/test/specTabsBackend";
import { closeTabAction, reopenTabAction, specSubTabMapAtom } from "@/stores/rightPanel";
import { activeSessionIdAtom } from "@/stores/workspace";

export function deferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (reason: unknown) => void;
  const promise = new Promise<T>((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}

export function change(name: string, tabs: string[], specs: string[] = []): SpecChange {
  const artifacts = tabs.filter((t) => t !== "specs");
  // The backend keeps `artifacts` in the default order, whatever order `tabs` has.
  const order = ["proposal", "design", "implementation", "tasks"];
  const rank = (a: string) => (order.includes(a) ? order.indexOf(a) : order.length);
  artifacts.sort((a, b) => rank(a) - rank(b) || a.localeCompare(b));
  return {
    name,
    status: "active",
    created: "",
    artifacts,
    tabs,
    specs: specs.map((s) => ({ name: s, path: `specs/${s}/spec.md` })),
  };
}

export async function settle() {
  await act(async () => {
    for (let i = 0; i < 5; i += 1) await new Promise((r) => setTimeout(r, 0));
  });
}

export function createWorld(backend: Partial<SpecBackend> & Pick<SpecBackend, "list">) {
  setBackend({ read: bodyOf, ...backend });
  const store = createStore();
  store.set(activeSessionIdAtom, "A");
  const user = userEvent.setup();
  const view = render(
    <Provider store={store}>
      <RightPanel collapsed={false} />
      <div data-testid="changes">
        <SpecListView />
      </div>
    </Provider>,
  );

  const panelElement = () => view.container.querySelector<HTMLElement>("[data-focus-zone='panel']")!;
  const panel = () => within(panelElement());
  const list = () => within(view.getByTestId("changes"));

  async function press(element: Element) {
    await user.click(element);
    await settle();
  }

  async function openChange(name: string) {
    await settle();
    await press(list().getByText(name));
  }

  async function openSpec(changeName: string, spec: string) {
    await settle();
    if (!list().queryByText(spec)) {
      const row = list().getByText(changeName).closest("button")!;
      await press(row.querySelector("[data-nav-chevron]")!);
    }
    await press(list().getByText(spec));
  }

  const tab = (label: string) => panel().getByRole("button", { name: new RegExp(`^${label}`) });
  const queryTab = (label: string) => panel().queryByRole("button", { name: new RegExp(`^${label}`) });
  const isActive = (label: string) => tab(label).classList.contains("bg-secondary");
  const tabBar = () => Array.from(tab("Proposal").parentElement!.children, (el) => el.textContent);

  async function choose(label: string) {
    await press(tab(label));
  }

  async function keys(sequence: string) {
    await user.keyboard(sequence);
    await settle();
  }

  async function close(tabId: string) {
    act(() => store.set(closeTabAction, tabId));
    await settle();
  }

  async function reopen() {
    act(() => void store.set(reopenTabAction));
    await settle();
  }

  async function switchSession(id: string) {
    act(() => store.set(activeSessionIdAtom, id));
    await settle();
  }

  function remember(changeName: string, key: string) {
    act(() => store.set(specSubTabMapAtom, (prev) => ({ ...prev, [changeName]: key })));
  }

  const text = (changeName: string, artifactPath: string, sessionId = "A") =>
    panel().queryByText(bodyOf({ sessionId, changeName, artifactPath }));

  return {
    view,
    panel,
    openChange,
    openSpec,
    queryTab,
    isActive,
    tabBar,
    choose,
    keys,
    close,
    reopen,
    switchSession,
    remember,
    text,
  };
}
