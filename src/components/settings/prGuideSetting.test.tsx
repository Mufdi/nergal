// @vitest-environment happy-dom
import { act, render, screen } from "@testing-library/react";
import { createStore, Provider } from "jotai";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { configAtom } from "@/stores/config";
import { next, resetNext } from "@/test/prGuideNextTauri";
import { SummarySection } from "./SummarySection";

vi.mock("@/lib/tauri", () => import("@/test/prGuideNextTauri"));
vi.mock("@/stores/toast", () => import("@/test/fakeToast"));

beforeEach(resetNext);

async function renderSection(backend: "off" | "agent_cli") {
  next.summary = {
    backend,
    agent_command: "claude",
    api_base_url: null,
    api_model: null,
    has_api_key: false,
    disabled_projects: [],
    translation_language: null,
  };
  const store = createStore();
  render(
    <Provider store={store}>
      <SummarySection />
    </Provider>,
  );
  await act(async () => {});
  return store;
}

const setting = () => screen.getByRole("switch", { name: /Write the guide when I open it/ });
const disabled = (el: HTMLElement) =>
  el.hasAttribute("disabled") || el.getAttribute("aria-disabled") === "true" || el.hasAttribute("data-disabled");

describe("The setting of the automatic guide", () => {
  it.each([
    ["agent_cli" as const, false],
    ["off" as const, true],
  ])("shows on by default and names what is sent, with summaries %s", async (backend, locked) => {
    const store = await renderSection(backend);

    expect((store.get(configAtom) as unknown as { pr_guide_auto?: boolean }).pr_guide_auto).toBe(true);
    expect(setting().getAttribute("aria-checked")).toBe("true");
    expect(disabled(setting())).toBe(locked);
    expect(document.body.textContent).toMatch(/title,( the)? description and( the)? diff/i);
    expect(document.body.textContent).not.toContain("guides, only when you ask");
  });
});
