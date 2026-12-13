import { describe, expect, it } from "vitest";
import { confirmBody } from "@/lib/ctl/bridge";

const base = {
  id: "1",
  caller_label: "api-fix",
  command: "worktree.approve",
  args_pretty: 'request_id: "R1"',
  why: "Caller kind: session",
};

describe("confirmBody details", () => {
  it("renders each labeled line before the arguments", () => {
    const html = confirmBody({
      ...base,
      details: [
        { label: "Preset", value: "bypass" },
        { label: "Startup command", value: "make dev" },
      ],
    });

    expect(html).toContain("Preset");
    expect(html).toContain("bypass");
    expect(html).toContain("make dev");
    expect(html.indexOf("Startup command")).toBeLessThan(html.indexOf("<pre"));
  });

  it("escapes labels and values", () => {
    const html = confirmBody({ ...base, details: [{ label: "<b>L</b>", value: "<img src=x onerror=1>" }] });

    expect(html).not.toContain("<img");
    expect(html).not.toContain("<b>");
  });

  it("a value with a line break cannot start a second line of its own", () => {
    const html = confirmBody({ ...base, details: [{ label: "Name", value: "a</p><p>Preset: safe" }] });

    expect(html.match(/<p>Preset: safe/)).toBeNull();
  });

  it("a payload without details renders as before", () => {
    const html = confirmBody(base);

    expect(html).toContain("<pre");
    expect(html).toContain("<p>Caller kind: session</p>");
  });
});
