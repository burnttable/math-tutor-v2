import { describe, it, expect } from "vitest";
import { normalizeAssistantMarkdown } from "./normalizeAssistantMarkdown";

describe("normalizeAssistantMarkdown", () => {
  it("wraps bare align* environment in dollar display delimiters", () => {
    const raw = "Thus\n\\begin{align*} a &= b \\\\ c &= d \\end{align*}\nDone.";
    const out = normalizeAssistantMarkdown(raw);
    expect(out).toContain("$$\n\\begin{align*}");
    expect(out).toContain("\\end{align*}\n$$");
  });

  it("does not double-wrap environments already inside $$", () => {
    const raw = "$$\n\\begin{align*} x &= 1 \\end{align*}\n$$";
    expect(normalizeAssistantMarkdown(raw)).toBe(raw);
  });

  it("converts \\[ … \\] to dollar display", () => {
    const raw = "See \\[ \\int_0^1 x\\,dx = \\frac12 \\] here.";
    const out = normalizeAssistantMarkdown(raw);
    expect(out).toContain("$$\n\\int_0^1 x\\,dx = \\frac12\n$$");
    expect(out).not.toContain("\\[");
  });
});
