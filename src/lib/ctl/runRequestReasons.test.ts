import { describe, expect, it } from "vitest";
import { runCtlRequest } from "@/lib/ctl/runRequest";

const named = (name: string) => () => {
  const error = new Error(`refused: ${name}`);
  error.name = name;
  throw error;
};

describe("reasons of the layout and session handlers", () => {
  it.each([
    "no_room",
    "not_open",
    "last_pane",
    "shell_pane",
    "no_such_pane",
    "unknown_view",
    "tab_dirty",
    "tab_pinned",
    "nothing_to_reopen",
    "no_such_shell",
    "not_available",
    "not_active",
    "not_in_window",
    "unknown_workspace",
    "unknown_session",
  ])("%s passes through as the reason", async (reason) => {
    const reply = await runCtlRequest({ probe: named(reason) }, { id: "1", command: "probe", args: {} });

    expect(reply).toEqual({ ok: false, error: { reason, message: `refused: ${reason}` } });
  });

  it("an unnamed error is still frontend_error", async () => {
    const reply = await runCtlRequest(
      {
        probe: () => {
          throw new Error("boom");
        },
      },
      { id: "1", command: "probe", args: {} },
    );

    expect(reply).toMatchObject({ ok: false, error: { reason: "frontend_error" } });
  });
});
