/**
 * Heuristic: Settings model name is likely a vision-capable Ollama tag.
 * Unknown custom names may return false and still show the hint.
 */
export function looksLikeVisionOllamaModel(model: string): boolean {
  const m = model.trim().toLowerCase();
  if (!m) return false;
  const markers = [
    "llava",
    "bakllava",
    "moondream",
    "-vision",
    "vision", // catches llama3.2-vision, granite3.2-vision, etc.
    "minicpm-v",
    "minicpm_v",
    "qwen2-vl",
    "qwen2.5-vl",
    "qwen3-vl",
    "internvl",
    "glm-4v",
    "pixtral",
  ];
  return markers.some((k) => m.includes(k));
}
