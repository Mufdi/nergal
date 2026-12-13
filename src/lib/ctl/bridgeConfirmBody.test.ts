import { describe, expect, it } from "vitest";
import { confirmBody } from "@/lib/ctl/bridge";

const payload = {
  id: "1",
  caller_label: "api-fix",
  command: "settings.set",
  args_pretty: "key: \"claude_binary\"",
  why: "Caller kind: session\nSession id: S1\nThis call is sensitive.",
};

describe("confirmBody", () => {
  it("shows the caller kind and the session id as their own lines", () => {
    const html = confirmBody(payload);

    expect(html).toContain("<p>Caller kind: session</p>");
    expect(html).toContain("<p>Session id: S1</p>");
  });

  it("escapes every substituted value", () => {
    const html = confirmBody({ ...payload, caller_label: "<img src=x>", why: "<b>x</b>" });

    expect(html).not.toContain("<img");
    expect(html).not.toContain("<b>");
  });

  it("wraps the arguments so a long command is never clipped or scrolled out of view", () => {
    const html = confirmBody(payload);

    expect(html).toContain('<pre class="whitespace-pre-wrap break-all">');
  });
});
