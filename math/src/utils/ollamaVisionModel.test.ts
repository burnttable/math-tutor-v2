import { describe, it, expect } from "vitest";
import { looksLikeVisionOllamaModel } from "./ollamaVisionModel";

describe("looksLikeVisionOllamaModel", () => {
  it("detects common vision tags", () => {
    expect(looksLikeVisionOllamaModel("llava")).toBe(true);
    expect(looksLikeVisionOllamaModel("llava:latest")).toBe(true);
    expect(looksLikeVisionOllamaModel("llama3.2-vision")).toBe(true);
    expect(looksLikeVisionOllamaModel("moondream")).toBe(true);
  });

  it("treats default text model as non-vision", () => {
    expect(looksLikeVisionOllamaModel("llama3.2")).toBe(false);
    expect(looksLikeVisionOllamaModel("mistral")).toBe(false);
  });
});
