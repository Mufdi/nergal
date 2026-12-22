import { describe, expect, it } from "vitest";
import { normalizeUrlInput } from "./urlInput";

describe("A bare host opens over https: public hosts that look private", () => {
  const cases: [string, string][] = [
    ["10.example.com", "https://10.example.com"],
    ["127.0.0.1.nip.io", "https://127.0.0.1.nip.io"],
    ["192.168.evil.test", "https://192.168.evil.test"],
    ["172.16.0.1", "http://172.16.0.1"],
    ["172.31.255.255:8080", "http://172.31.255.255:8080"],
    ["172.15.0.1", "https://172.15.0.1"],
    ["10.0.0.256", "https://10.0.0.256"],
    ["localhost.", "http://localhost."],
    ["localhost.:3000", "http://localhost.:3000"],
    ["0.0.0.0:8000", "http://0.0.0.0:8000"],
    ["user@localhost:3000", "http://user@localhost:3000"],
    ["[::1]", "http://[::1]"],
    ["LOCALHOST:5173", "http://LOCALHOST:5173"],
  ];
  it.each(cases)("%s -> %s", (input, output) => {
    expect(normalizeUrlInput(input)).toBe(output);
  });
});
