import { describe, expect, it } from "vitest";
import { confirmBody } from "@/lib/ctl/bridge";

const base = {
  id: "1",
  caller_label: "api-fix",
  command: "session.send",
  args_pretty: "",
  why: "The text starts with `!`",
};

describe("confirmBody block details", () => {
  it("renders a block line whole inside a scrollable pre", () => {
    const text = "!" + "a".repeat(15_000);

    const html = confirmBody({ ...base, details: [{ label: "Text", value: text, block: true }] });

    expect(html).toContain(text);
    expect(html).toMatch(/<pre class="[^"]*overflow-y-auto[^"]*">/);
  });

  it("escapes the text of a block line", () => {
    const html = confirmBody({ ...base, details: [{ label: "Text", value: "<img src=x onerror=1>", block: true }] });

    expect(html).not.toContain("<img");
  });

  it("a line without block stays a paragraph", () => {
    const html = confirmBody({ ...base, details: [{ label: "Preset", value: "bypass" }] });

    expect(html).toContain("<p><strong>Preset:</strong> bypass</p>");
  });
});
