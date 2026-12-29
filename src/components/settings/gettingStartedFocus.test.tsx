// @vitest-environment happy-dom
import { waitFor } from "@testing-library/react";
import { beforeEach, expect, it, vi } from "vitest";

vi.mock("@/lib/tauri", () => import("@/test/onboardingTauri"));
vi.mock("@tauri-apps/api/event", () => import("@/test/onboardingTauri"));
vi.mock("@tauri-apps/api/window", () => import("@/test/onboardingTauri"));
vi.mock("@tauri-apps/api/app", () => import("@/test/onboardingTauri"));
vi.mock("@/stores/toast", () => import("@/test/fakeToast"));
vi.mock("@/components/terminal/terminalService", () => import("@/test/onboardingTerminal"));
vi.mock("@/components/terminal/paneRoom", () => ({ measurePaneCapacity: () => 3 }));

import { activeSection, launch, openGettingStarted, resetWorld, tryButton } from "@/test/onboardingHarness";

beforeEach(resetWorld);

it("keeps the keyboard in Settings when Try it changes the section", async () => {
  const world = await launch();
  await openGettingStarted(world);

  await world.user.click(tryButton("Free mode"));

  await waitFor(() => expect(activeSection()).toBe("agent-control"));
  await waitFor(() => expect((document.activeElement as HTMLElement).dataset.sectionId).toBe("agent-control"));
});
