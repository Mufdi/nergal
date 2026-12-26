// @vitest-environment happy-dom
import { act, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

vi.mock("@tauri-apps/api/core", async (importOriginal) =>
  (await import("@/test/artifactsBackend")).mockCore(await importOriginal<object>()),
);
vi.mock("@tauri-apps/api/event", async () => (await import("@/test/artifactsBackend")).mockEvent());
vi.mock("@tauri-apps/plugin-shell", async () => (await import("@/test/artifactsBackend")).mockShell());

import { pageOf, type Listing } from "@/test/artifactsBackend";
import { artifact, createArtifactsWorld, deferred, sent, settle } from "@/test/artifactsWorld";

const EMPTY = "No artifacts published in this conversation.";
const CODEX = "Artifacts come from Claude Code sessions.";
const PAGE_ERROR = "Could not read this page.";
const LIST_ERROR = "Could not read the artifacts.";

const listing = (conversation: string, ...entries: ReturnType<typeof artifact>[]): Listing => ({
  conversation,
  entries,
});
const two = () => listing("c1", artifact("A"), artifact("B"));

afterEach(() => {
  document.head.innerHTML = "";
});

describe("list states", () => {
  it("A conversation without publishes", async () => {
    const first = deferred<Listing>();
    await createArtifactsWorld({ list: () => first.promise });
    expect(screen.queryByText("Loading…")).not.toBeNull();
    expect(screen.queryByText(EMPTY)).toBeNull();

    first.resolve(listing("c1"));
    await settle();

    expect(screen.queryByText(EMPTY)).not.toBeNull();
  });

  it("A Codex session", async () => {
    await createArtifactsWorld({ list: () => ({ conversation: null, entries: [] }) }, "codex");

    expect(screen.queryByText(CODEX)).not.toBeNull();
    expect(screen.queryByText(EMPTY)).toBeNull();
    expect(sent.reads).toEqual([]);
  });

  it("A failed read shows a message", async () => {
    const world = await createArtifactsWorld({
      list: () => listing("c1", artifact("A")),
      read: () => Promise.reject("failed to read"),
    });

    await world.keys("{Enter}");
    expect(screen.queryByText(PAGE_ERROR)).not.toBeNull();
    expect(screen.queryByText(EMPTY)).toBeNull();

    await world.keys("{Escape}");
    expect(screen.queryByText(PAGE_ERROR)).toBeNull();
    expect(screen.queryByText("Title A")).not.toBeNull();

    world.view.unmount();
    await createArtifactsWorld({ list: () => Promise.reject("failed to read") });
    expect(screen.queryByText(LIST_ERROR)).not.toBeNull();
    expect(screen.queryByText(EMPTY)).toBeNull();
  });
});

describe("reload", () => {
  it.each(["stop", "subagent_stop"])("The list reloads when a turn ends (%s)", async (event) => {
    let entries: ReturnType<typeof artifact>[] = [];
    const world = await createArtifactsWorld({ list: () => listing("c1", ...entries) });
    expect(screen.queryByText(EMPTY)).not.toBeNull();
    entries = [artifact("A")];

    await world.hook(event, "s2");
    expect(sent.lists).toEqual(["s1"]);

    await world.hook(event);
    expect(screen.queryByText("Title A")).not.toBeNull();
    expect(sent.lists).toEqual(["s1", "s1"]);
  });

  it("A new conversation replaces the list", async () => {
    const old = deferred<Listing>();
    const replies: (Listing | Promise<Listing>)[] = [listing("c1", artifact("A")), old.promise, listing("c2")];
    const world = await createArtifactsWorld({ list: () => replies.shift()! });
    await world.keys("{Enter}");
    expect(world.frame()).not.toBeNull();

    await world.hook("stop");
    await world.hook("session_start");
    old.resolve(listing("c1", artifact("A")));
    await settle();

    expect(world.frame()).toBeNull();
    expect(screen.queryByText(EMPTY)).not.toBeNull();
    expect(screen.queryByText("Title A")).toBeNull();
  });

  it("A session start of the same conversation keeps the preview", async () => {
    const world = await createArtifactsWorld({ list: () => listing("c1", artifact("A")) });
    await world.keys("{Enter}");
    const shown = world.frame();
    const document_ = shown?.getAttribute("srcdoc");

    await world.hook("session_start");

    expect(sent.lists).toEqual(["s1", "s1"]);
    expect(shown).not.toBeNull();
    expect(world.frame()).toBe(shown);
    expect(world.frame()?.getAttribute("srcdoc")).toBe(document_);
  });

  it("A reload keeps the selected entry", async () => {
    let entries = [artifact("A"), artifact("B")];
    const world = await createArtifactsWorld({ list: () => listing("c1", ...entries) });
    await world.keys("{ArrowDown}");
    expect(world.selected()).toContain("Title B");
    entries = [artifact("C"), ...entries];

    await world.hook("stop");
    expect(screen.queryByText("Title C")).not.toBeNull();
    await world.keys("o");

    expect(world.selected()).toContain("Title B");
    expect(sent.opened).toEqual(["https://claude.ai/code/artifact/B"]);
  });

  it.each(["arrives", "fails"])("A preview reply after Escape is ignored (the page %s)", async (outcome) => {
    const page = deferred<string>();
    const world = await createArtifactsWorld({
      list: () => listing("c1", artifact("A")),
      read: () => page.promise,
    });
    await world.keys("{Enter}");
    expect(sent.reads).toEqual(["A"]);
    await world.keys("{Escape}");

    if (outcome === "arrives") page.resolve(pageOf("A"));
    else page.reject("failed to read");
    await settle();

    expect(world.frame()).toBeNull();
    expect(screen.queryByText("Title A")).not.toBeNull();
    expect(screen.queryByText(PAGE_ERROR)).toBeNull();
  });
});

describe("open and keyboard", () => {
  it("Open sends the link to the external browser", async () => {
    const world = await createArtifactsWorld({
      list: () => listing("c1", artifact("A", { url: "https://claude.ai/code/artifact/x1" }), artifact("B", { url: null })),
    });
    const buttons = screen.getAllByRole("button", { name: /^Open Title/ });
    expect(buttons).toHaveLength(1);
    expect(world.row("Title A").parentElement!.contains(buttons[0])).toBe(true);

    await world.click(buttons[0]);

    expect(sent.opened).toEqual(["https://claude.ai/code/artifact/x1"]);
  });

  it("Enter previews after the mouse opened a link", async () => {
    const world = await createArtifactsWorld({ list: two });
    const button = screen.getAllByRole("button", { name: /^Open Title/ })[0];
    button.focus();
    await world.click(button);

    await act(async () => {
      for (const key of ["ArrowDown", "Enter"]) {
        document.activeElement!.dispatchEvent(new KeyboardEvent("keydown", { key, code: key, bubbles: true }));
      }
    });
    await settle();

    expect(sent.opened).toEqual(["https://claude.ai/code/artifact/A"]);
    expect(document.activeElement).not.toBe(button);
    expect(sent.reads).toEqual(["B"]);
  });

  it("Keyboard moves, previews and opens", async () => {
    const world = await createArtifactsWorld({ list: two });
    expect(world.selected()).toContain("Title A");

    await world.keys("{ArrowDown}");
    await world.keys("{Enter}");
    expect(sent.reads).toEqual(["B"]);
    const outer = new DOMParser().parseFromString(world.frame()!.getAttribute("srcdoc")!, "text/html");
    expect(outer.querySelector("iframe")?.getAttribute("srcdoc")).toBe(pageOf("B"));

    await world.keys("{Escape}");
    expect(world.frame()).toBeNull();
    expect(world.selected()).toContain("Title B");

    await world.keys("o");
    expect(sent.opened).toEqual(["https://claude.ai/code/artifact/B"]);
  });

  it("Leaving the preview with the mouse keeps the keys", async () => {
    const world = await createArtifactsWorld({ list: two });
    await world.keys("{Enter}");
    expect(world.frame()).not.toBeNull();

    expect(await world.mouseLeaveFocusedFrame()).toBe(true);
    expect(document.activeElement).not.toBe(world.frame());
    expect(world.zone.contains(document.activeElement)).toBe(true);
    // Sent from wherever focus landed: the helper that refocuses the panel would hide a lost focus.
    await act(async () => {
      document.activeElement!.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", code: "Escape", bubbles: true }));
    });
    await settle();

    expect(world.frame()).toBeNull();
    expect(screen.queryByText("Title B")).not.toBeNull();
  });
});

describe("preview safety", () => {
  it("A page that multiplies its drawing is not previewed", async () => {
    const groups = Array.from(
      { length: 9 },
      (_, i) => `<g id="g${i + 1}">${`<use href="#g${i}"/>`.repeat(10)}</g>`,
    ).join("");
    const world = await createArtifactsWorld({
      list: () => listing("c1", artifact("A")),
      read: () => Promise.resolve(`<svg><g id="g0"><path/></g>${groups}</svg>`),
    });

    await world.keys("{Enter}");
    expect(world.frame()).toBeNull();
    expect(screen.queryByText("This page is too heavy to preview.")).not.toBeNull();

    await world.keys("{Escape}");
    expect(screen.queryByText("Title A")).not.toBeNull();
  });

  it("Active content is neutralised", async () => {
    const page = [
      "<script>alert(1)</script>",
      '<template shadowrootmode="open"><a href="https://evil.example">in shadow</a></template>',
      '"></iframe><a href="https://evil.example">&quot; &amp;</a>',
    ].join("");
    const world = await createArtifactsWorld({ list: () => listing("c1", artifact("A")), read: () => page });

    await world.keys("{Enter}");

    const frame = world.frame()!;
    expect(frame.getAttribute("sandbox")).toBe("");
    const outer = new DOMParser().parseFromString(frame.getAttribute("srcdoc")!, "text/html");
    // happy-dom leaves leading meta and style in the body, so count over the whole document.
    const content = Array.from(outer.querySelectorAll("*"), (el) => el.tagName).filter(
      (tag) => !["HTML", "HEAD", "BODY"].includes(tag),
    );
    expect(content).toEqual(["META", "STYLE", "IFRAME"]);
    const inner = outer.querySelector("iframe")!;
    expect(inner.getAttribute("sandbox")).toBe("");
    expect(inner.getAttribute("srcdoc")).toBe(page);
    const policy = outer.querySelector("meta")!;
    expect(policy.getAttribute("http-equiv")).toBe("Content-Security-Policy");
    expect(policy.getAttribute("content")).toBe(
      "default-src 'none'; style-src 'unsafe-inline'; img-src data:; frame-src 'none'",
    );

    const css = outer.querySelector("style")!.textContent;
    document.head.innerHTML = `<style>${css}</style>`;
    const sample = document.body.appendChild(document.createElement("iframe"));
    const body = getComputedStyle(document.body);
    const filled = getComputedStyle(sample);
    expect([body.marginTop, body.height, getComputedStyle(document.documentElement).height]).toEqual([
      "0px",
      "100%",
      "100%",
    ]);
    expect([filled.width, filled.height, filled.borderWidth, filled.display]).toEqual(["100%", "100%", "0px", "block"]);
    expect(filled.backgroundColor).toMatch(/^(#fff(fff)?|white|rgb\(255, 255, 255\))$/);
    sample.remove();
  });
});
