// @vitest-environment happy-dom
import { createWorld, settle } from "@/test/translationWorld";
import { backend } from "@/test/translationBackend";
import { SummarySection } from "./SummarySection";
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { getDefaultStore } from "jotai";
import { translationLanguageRequestAtom } from "@/stores/markdownTranslation";

async function section() {
  await createWorld();
  cleanup();
  backend.calls.length = 0;
  backend.summarySettings = {
    backend: "agent_cli",
    agent_command: "claude",
    api_base_url: null,
    api_model: null,
    has_api_key: false,
    disabled_projects: [],
    translation_language: null,
  };
  render(<SummarySection />);
  await settle();
}

const languageField = () => screen.getByRole<HTMLInputElement>("textbox", { name: /translation language/i });

const type = (field: HTMLElement, value: string) =>
  act(async () => void fireEvent.change(field, { target: { value } }));

/// The Save button closest to the field.
function saveOf(field: HTMLElement): HTMLButtonElement {
  for (let el = field.parentElement; el; el = el.parentElement) {
    const save = Array.from(el.querySelectorAll("button")).find((b) => /save/i.test(b.textContent ?? ""));
    if (save) return save;
  }
  throw new Error("no Save button near the field");
}

describe("translation language setting", () => {
  it("Change language opens the settings at the field", async () => {
    getDefaultStore().set(translationLanguageRequestAtom, true);
    await section();

    expect(document.activeElement).toBe(languageField());
    expect(getDefaultStore().get(translationLanguageRequestAtom)).toBe(false);
  });

  it("The saved language is used", async () => {
    await section();
    await type(screen.getByRole("textbox", { name: "Override summary binary" }), "unsaved-binary");
    await type(languageField(), "French");

    await act(async () => void fireEvent.click(saveOf(languageField())));
    await settle();

    expect(backend.called("summary_set_translation_language").map((c) => c.args)).toEqual([{ language: "French" }]);
    expect(backend.called("summary_set_settings")).toEqual([]);
  });

  it("An invalid language never blocks turning summaries off", async () => {
    await section();
    await type(languageField(), "French!");

    await act(async () => void fireEvent.click(screen.getByRole("switch", { name: "Summarize via agent CLI" })));
    await settle();

    expect(backend.called("summary_set_settings").map((c) => c.args)).toEqual([
      { backend: "off", agentCommand: "claude", apiBaseUrl: null, apiModel: null },
    ]);
    expect(backend.called("summary_set_translation_language")).toEqual([]);
    // The field stays for every backend state.
    expect(languageField().value).toBe("French!");
  });
});
