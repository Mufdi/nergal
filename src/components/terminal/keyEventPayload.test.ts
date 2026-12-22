import { describe, expect, it } from "vitest";
import { keyEventPayload } from "./keyEventPayload";

const key = (over: Partial<Parameters<typeof keyEventPayload>[0]>) => ({
  code: "KeyA",
  key: "a",
  ctrlKey: false,
  shiftKey: false,
  altKey: false,
  metaKey: false,
  ...over,
});

describe("keyEventPayload", () => {
  it("Key event sent to backend", () => {
    expect(keyEventPayload(key({ code: "KeyC", key: "c", ctrlKey: true }))).toEqual({
      code: "KeyC",
      key: "c",
      text: "c",
      ctrl: true,
      shift: false,
      alt: false,
      meta: false,
    });
  });

  it("carries only the event fields, never an encoded byte string", () => {
    const payload = keyEventPayload(key({ code: "Backspace", key: "Backspace", ctrlKey: true }));
    expect(Object.keys(payload).sort()).toEqual(["alt", "code", "ctrl", "key", "meta", "shift", "text"]);
    expect(payload.text).toBeUndefined();
  });
});
