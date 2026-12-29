// @vitest-environment happy-dom
import { act, fireEvent, render, screen } from "@testing-library/react";
import { createStore, Provider } from "jotai";
import { beforeEach, expect, it, vi } from "vitest";
import { configAtom, configBaselineAtom } from "@/stores/config";
import { SummarySection } from "./SummarySection";

const save = vi.hoisted(() => ({ sent: [] as unknown[], fails: false }));

vi.mock("@/lib/tauri", () => ({
  invoke: async (cmd: string, args: unknown) => {
    if (cmd === "summary_get_settings") return { backend: "agent_cli", disabled_projects: [], has_api_key: false };
    if (cmd !== "save_config") return null;
    save.sent.push(args);
    if (save.fails) throw "disk full";
    return null;
  },
  listen: async () => () => {},
  generateId: () => "id",
}));
vi.mock("@/stores/toast", () => import("@/test/fakeToast"));

beforeEach(() => {
  save.sent = [];
  save.fails = false;
});

it.each([
  ["is saved at once", false, false],
  ["goes back when it cannot be saved", true, true],
])("Turning the automatic guide off %s", async (_case, fails, after) => {
  save.fails = fails;
  const store = createStore();
  render(
    <Provider store={store}>
      <SummarySection />
    </Provider>,
  );
  await act(async () => {});

  await act(async () => void fireEvent.click(screen.getByRole("switch", { name: "Write the guide when I open it" })));

  expect(save.sent).toEqual([{ config: { pr_guide_auto: false } }]);
  expect(store.get(configAtom).pr_guide_auto).toBe(after);
  expect(store.get(configBaselineAtom).pr_guide_auto).toBe(after);
});
