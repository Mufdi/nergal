import { describe, expect, it } from "vitest";
import { toggleCaption } from "./agentCopy";

describe("toggleCaption", () => {
  it("Toggle copy states the grant", () => {
    expect(toggleCaption()).toBe(
      "Lets this session's agent control pages here: read, click, type, run scripts and upload files, with no further prompts. Saved logins of this workspace are shared.",
    );
  });
});
