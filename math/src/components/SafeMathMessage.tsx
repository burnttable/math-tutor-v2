import ReactMarkdown from "react-markdown";
import rehypeKatex from "rehype-katex";
import remarkMath from "remark-math";
import "katex/dist/katex.min.css";
import { normalizeAssistantMarkdown } from "../utils/normalizeAssistantMarkdown";

type Props = {
  content: string;
};

/**
 * Renders markdown + math; react-markdown escapes raw HTML by default.
 * Normalizes common LLM output (bare \\begin{align*}…, \\[…\\]) so remark-math sees $$ blocks.
 */
export function SafeMathMessage({ content }: Props) {
  const markdown = normalizeAssistantMarkdown(content);
  return (
    <div className="math-markdown">
      <ReactMarkdown remarkPlugins={[remarkMath]} rehypePlugins={[rehypeKatex]}>
        {markdown}
      </ReactMarkdown>
    </div>
  );
}
