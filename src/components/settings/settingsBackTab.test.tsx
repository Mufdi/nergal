// @vitest-environment happy-dom
import { act, fireEvent } from "@testing-library/react";
import { expect, it, vi } from "vitest";

vi.mock("@/lib/tauri", () => import("@/test/onboardingTauri"));
vi.mock("@tauri-apps/api/event", () => import("@/test/onboardingTauri"));
vi.mock("@tauri-apps/api/window", () => import("@/test/onboardingTauri"));
vi.mock("@tauri-apps/api/app", () => import("@/test/onboardingTauri"));
vi.mock("@/stores/toast", () => import("@/test/fakeToast"));
vi.mock("@/components/terminal/terminalService", () => import("@/test/onboardingTerminal"));
vi.mock("@/components/terminal/paneRoom", () => ({ measurePaneCapacity: () => 3 }));

import { doneBox, launch, openGettingStarted, resetWorld, tryButton } from "@/test/onboardingHarness";

it("Shift+Tab moves back from a button when WebKitGTK does not name the key", async () => {
  resetWorld();
  const world = await launch();
  await openGettingStarted(world);
  const from = tryButton("Leader key");
  act(() => from.focus());

  fireEvent.keyDown(from, { code: "Tab", key: "Unidentified", shiftKey: true });

  expect(document.activeElement).toBe(doneBox("Command palette"));
});
