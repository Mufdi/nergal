import { describe, expect, it } from "vitest";
import { normalizeUrlInput } from "./urlInput";

describe("A bare host opens over https", () => {
  const cases: [string, string][] = [
    ["github.com", "https://github.com"],
    ["example.com/docs?q=1", "https://example.com/docs?q=1"],
    ["5173", "http://localhost:5173"],
    [":5173", "http://localhost:5173"],
    ["localhost:5173", "http://localhost:5173"],
    ["127.0.0.1:8765", "http://127.0.0.1:8765"],
    ["[::1]:8080", "http://[::1]:8080"],
    ["app.localhost:3000", "http://app.localhost:3000"],
    ["192.168.1.20:3000", "http://192.168.1.20:3000"],
    ["http://example.com", "http://example.com"],
    ["10.0.0.5", "http://10.0.0.5"],
    ["172.20.1.1:80", "http://172.20.1.1:80"],
    ["172.32.0.1", "https://172.32.0.1"],
    ["about:blank", "about:blank"],
    ["", ""],
  ];
  it.each(cases)("%s -> %s", (input, output) => {
    expect(normalizeUrlInput(input)).toBe(output);
  });
});
