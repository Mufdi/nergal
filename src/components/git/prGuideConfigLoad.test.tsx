// @vitest-environment happy-dom
// The world goes first: loading a store before the app components leaves a shortcut without keys.
import { generated, open, press, writeButton } from "@/test/prGuideWorld";
import { act } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { configLoadedAtom } from "@/stores/config";
import { appStore } from "@/stores/jotaiStore";
import { resetNextWorld, setAuto } from "@/test/prGuideNextWorld";

vi.mock("@/lib/tauri", () => import("@/test/prGuideNextTauri"));
vi.mock("@tauri-apps/plugin-shell", () => ({ open: async () => {} }));
vi.mock("@/stores/toast", () => import("@/test/fakeToast"));

it("A switch before the saved config is known starts no run, and the config that arrives starts none", async () => {
  resetNextWorld();
  setAuto(true);
  appStore.set(configLoadedAtom, false);
  await open();

  await press("KeyG");
  await act(async () => appStore.set(configLoadedAtom, true));

  expect(generated()).toEqual([]);
  expect(writeButton()).toBeTruthy();
  await press("KeyG");
  await press("KeyG");
  expect(generated()).toHaveLength(1);
});
