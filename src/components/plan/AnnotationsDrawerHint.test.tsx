// @vitest-environment happy-dom
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { createStore, Provider } from "jotai";
import { describe, expect, it, vi } from "vitest";

vi.mock("@/lib/tauri", () => ({
  invoke: vi.fn(async () => undefined),
  listen: () => Promise.resolve(() => {}),
  generateId: (prefix = "id") => `${prefix}-test`,
}));

import { AnnotationsDrawer } from "@/components/plan/AnnotationsDrawer";
import { annotationScopeAtom, specAnnotationMapAtom, type Annotation } from "@/stores/annotations";
import { configAtom } from "@/stores/config";

describe("AnnotationsDrawer hint", () => {
  it("names the rebound leader and the rebound action", async () => {
    const store = createStore();
    store.set(annotationScopeAtom, { kind: "spec", specPath: "spec.md" });
    store.set(specAnnotationMapAtom, { "spec.md": [{ id: "a1", type: "comment" } as unknown as Annotation] });
    store.set(configAtom, (prev) => ({
      ...prev,
      keymap_overrides: { leader: "ctrl+.", "toggle-annotations": "leader y" },
    }));
    render(
      <Provider store={store}>
        <AnnotationsDrawer open={false} onToggle={() => {}} />
      </Provider>,
    );

    await userEvent.setup().hover(screen.getByRole("button", { name: /1 annotation/ }));

    const tooltip = await screen.findByText(/^Show annotations/, {}, { timeout: 3000 });
    expect(tooltip.textContent).toBe("Show annotations (Ctrl+. Y)");
  });
});
