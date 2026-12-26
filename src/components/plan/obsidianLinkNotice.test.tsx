// @vitest-environment happy-dom
import "@/test/markdownPreviewHarness";
import { act, render, screen } from "@testing-library/react";
import { Provider } from "jotai";
import { beforeEach, describe, expect, it } from "vitest";
import { MarkdownView } from "@/components/plan/MarkdownView";
import { appStore } from "@/stores/jotaiStore";
import { obsidianConfigAtom } from "@/stores/obsidian";
import { fake } from "@/test/fakeFileBackend";
import { fakeToast } from "@/test/fakeToast";

beforeEach(() => {
  fake.reset();
  appStore.set(obsidianConfigAtom, { vault_root: "/work/V", vault_name: "V", render_wikilinks: true } as never);
});

async function clickLink(markdown: string, text: string) {
  render(
    <Provider store={appStore}>
      <MarkdownView content={markdown} />
    </Provider>,
  );
  await act(async () => screen.getByRole("link", { name: text }).click());
}

describe("Obsidian links in a markdown view", () => {
  it("Wikilinks still open from a markdown view", async () => {
    await clickLink("[[ProjectNotes#Architecture]]", "ProjectNotes");

    expect(fake.called("obsidian_open_uri").map((call) => call.args.uri)).toEqual([
      "obsidian://open?vault=V&file=ProjectNotes#Architecture",
    ]);
  });

  it("A refused link in a file shows a notice", async () => {
    fake.handlers.set("obsidian_open_uri", () => {
      throw "refusing to open this address";
    });

    await clickLink("[docs](obsidian://new?vault=v&file=x)", "docs");

    expect(fakeToast.raised.map(({ type, message }) => ({ type, message }))).toEqual([
      { type: "error", message: "Link not opened" },
    ]);
  });
});
