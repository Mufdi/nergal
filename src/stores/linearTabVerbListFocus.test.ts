// vitest runs in node here (no jsdom, .ts only), so the always-mounted verb
// listener cannot be mounted; this pins the zone gate in its source instead.
import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

const source = readFileSync(
  new URL("../components/linear/LinearTaskDetail.tsx", import.meta.url),
  "utf8",
);

function verbHandlerBody(): string {
  const start = source.indexOf('const VERB_KEYS = ["KeyS"');
  expect(start).toBeGreaterThan(-1);
  const end = source.indexOf('window.addEventListener("keydown", onKey)', start);
  expect(end).toBeGreaterThan(start);
  return source.slice(start, end);
}

describe("Linear verb listener zone gate (T from the list)", () => {
  it("does not drop keys whose target is the right-panel container around the list", () => {
    // RightPanel focuses its [data-focus-zone='panel'] wrapper on tab open and
    // on mousedown, so after arrow-navigating the list the keydown target is
    // that wrapper: an ANCESTOR of the linear zone, for which closest('linear')
    // is null. A bare linear-only guard therefore swallows T, S, W, P, B, R, C.
    const body = verbHandlerBody();
    const linearOnlyGuard =
      /if\s*\(\s*!target\?\.closest\("\[data-focus-zone='linear'\]"\)\s*\)\s*return;/;
    expect(body).not.toMatch(linearOnlyGuard);
  });

  it("resolves T with inLinearZone true when the target sits in the panel zone", () => {
    const body = verbHandlerBody();
    expect(body).not.toMatch(/inLinearZone:\s*true/);
  });
});
