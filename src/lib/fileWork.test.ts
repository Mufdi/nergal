import { describe, expect, it } from "vitest";
import { clearFileExitMarks, flushFilesForExit, registerNoteWork } from "./fileWork";

describe("Exit work of the note stores", () => {
  it("answers null when no store has work", () => {
    registerNoteWork({ flushForExit: () => null, clearExitMarks: () => {} });

    expect(flushFilesForExit()).toBeNull();
  });

  it("runs every registered store", async () => {
    const ran: string[] = [];
    for (const name of ["first", "second"]) {
      registerNoteWork({
        flushForExit: async () => void ran.push(`flush ${name}`),
        clearExitMarks: () => void ran.push(`clear ${name}`),
      });
    }

    await flushFilesForExit();
    clearFileExitMarks();

    expect(ran).toEqual(["flush first", "flush second", "clear first", "clear second"]);
  });
});
