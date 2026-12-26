// @vitest-environment happy-dom
import "@/test/markdownPreviewHarness";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { Provider } from "jotai";
import { beforeEach, describe, expect, it } from "vitest";
import { MarkdownView } from "@/components/plan/MarkdownView";
import { appStore } from "@/stores/jotaiStore";
import { obsidianConfigAtom } from "@/stores/obsidian";
import { fake } from "@/test/fakeFileBackend";
import { fakeToast, resetFakeToast } from "@/test/fakeToast";

const notices = () => fakeToast.raised.map(({ type, message }) => ({ type, message }));
const NOT_OPENED = { type: "error", message: "Link not opened" };
const uris = () => fake.called("obsidian_open_uri").map((call) => call.args.uri);

beforeEach(() => {
  fake.reset();
  resetFakeToast();
  appStore.set(obsidianConfigAtom, { vault_root: "/work/V", vault_name: "V", render_wikilinks: true } as never);
});

function show(markdown: string) {
  render(
    <Provider store={appStore}>
      <MarkdownView content={markdown} gateRemoteImages />
    </Provider>,
  );
}

async function clickLink(markdown: string) {
  show(markdown);
  await act(async () => screen.getByText("docs", { selector: "a" }).click());
}

describe("Refused links", () => {
  it.each(["nergal://session/new?prompt=hi", "NERGAL://x", "irc://example.com/a"])(
    "A refused custom link shows a notice: %s",
    async (href) => {
      await clickLink(`[docs](${href})`);

      expect(notices()).toEqual([NOT_OPENED]);
      expect(uris()).toEqual([]);
      expect(fake.opened).toEqual([]);
    },
  );

  it("An uppercase Obsidian link is checked like a lowercase one", async () => {
    await clickLink("[docs](OBSIDIAN://open?vault=V&file=a)");

    expect(uris()).toEqual(["OBSIDIAN://open?vault=V&file=a"]);
    expect(notices()).toEqual([]);
  });

  it("A refused uppercase Obsidian link shows a notice", async () => {
    fake.handlers.set("obsidian_open_uri", () => {
      throw "refusing to open this address";
    });

    await clickLink("[docs](Obsidian://new?vault=v)");

    expect(notices()).toEqual([NOT_OPENED]);
  });

  it.each(["javascript:alert(1)", "data:text/html,x", "file:///etc/hosts", "./other.md", "#top"])(
    "Stripped and relative links stay silent: %s",
    async (href) => {
      await clickLink(`[docs](${href})`);

      expect(notices()).toEqual([]);
      expect(uris()).toEqual([]);
      expect(fake.opened).toEqual([]);
    },
  );

  it.each(["https://example.com", "./other.md", "nergal://x", "obsidian://open?vault=V"])(
    "A middle click on a link does nothing: %s",
    (href) => {
      show(`[docs](${href})`);
      const link = screen.getByText("docs", { selector: "a" });

      const proceeded = fireEvent(link, new MouseEvent("auxclick", { bubbles: true, cancelable: true, button: 1 }));

      expect(proceeded).toBe(false);
      expect(fake.opened).toEqual([]);
      expect(uris()).toEqual([]);
    },
  );
});

describe("Image placeholder inside a link", () => {
  it.each(["https://example.com/x", "obsidian://open?vault=V"])(
    "Loading an image does not open its link: %s",
    async (href) => {
      show(`[![CI](https://img.example/b.png)](${href})`);

      await act(async () => screen.getByRole("button", { name: "[image: CI — click to load]" }).click());

      expect(screen.getByRole("img", { name: "CI" })).toBeTruthy();
      expect(fake.opened).toEqual([]);
      expect(uris()).toEqual([]);
    },
  );
});
